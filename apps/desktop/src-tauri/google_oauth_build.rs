use std::{io::Read, path::Path};

pub fn stage(source: Option<&Path>, output: &Path) -> Result<(), &'static str> {
    let bytes = if let Some(source) = source {
        let mut bytes = Vec::new();
        std::fs::File::open(source)
            .map_err(|_| "Desktop OAuth build configuration is unreadable")?
            .take(16_385)
            .read_to_end(&mut bytes)
            .map_err(|_| "Desktop OAuth build configuration is unreadable")?;
        if bytes.len() > 16_384 {
            return Err("Desktop OAuth build configuration exceeds its size limit");
        }
        let config: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| "Invalid Desktop OAuth build configuration")?;
        let installed = &config["installed"];
        let id = installed["client_id"]
            .as_str()
            .filter(|id| {
                id.ends_with(".apps.googleusercontent.com")
                    && id.len() > ".apps.googleusercontent.com".len()
                    && id.len() <= 512
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            })
            .ok_or("Invalid Desktop OAuth build configuration")?;
        let secret = match &installed["client_secret"] {
            serde_json::Value::Null => None,
            serde_json::Value::String(secret)
                if !secret.is_empty()
                    && secret.len() <= 4096
                    && secret.is_ascii()
                    && !secret.chars().any(|c| c.is_control() || c.is_whitespace()) =>
            {
                Some(secret)
            }
            _ => return Err("Invalid Desktop OAuth build configuration"),
        };
        serde_json::to_vec(&serde_json::json!({"installed": {
            "client_id": id, "client_secret": secret
        }}))
        .map_err(|_| "Could not encode Desktop OAuth build configuration")?
    } else {
        Vec::new()
    };
    std::fs::write(output, bytes).map_err(|_| "Could not stage Desktop OAuth build configuration")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_configuration_is_bounded_redacted_and_cleared_when_unset() {
        let root = std::env::temp_dir().join(format!("lexique-oauth-build-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source.json");
        let output = root.join("native.json");
        std::fs::write(&source, br#"{"installed":{"client_id":"fixture.apps.googleusercontent.com","client_secret":"fixture-secret"},"refresh_token":"must-not-embed"}"#).unwrap();
        stage(Some(&source), &output).unwrap();
        assert!(
            !std::fs::read_to_string(&output)
                .unwrap()
                .contains("must-not-embed")
        );
        for bytes in [
            b"not-json fixture-secret".as_slice(),
            br#"{"web":{"client_id":"fixture.apps.googleusercontent.com"}}"#,
            br#"{"installed":{"client_id":"wrong","client_secret":"fixture-secret"}}"#,
        ] {
            std::fs::write(&source, bytes).unwrap();
            assert_eq!(
                stage(Some(&source), &output),
                Err("Invalid Desktop OAuth build configuration")
            );
        }
        std::fs::write(&source, vec![b' '; 16_385]).unwrap();
        assert_eq!(
            stage(Some(&source), &output),
            Err("Desktop OAuth build configuration exceeds its size limit")
        );
        stage(None, &output).unwrap();
        assert!(std::fs::read(&output).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
