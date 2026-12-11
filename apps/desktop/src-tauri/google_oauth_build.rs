use std::path::Path;
use zeroize::Zeroizing;
#[path = "google_oauth_config.rs"]
mod config;

pub fn stage(source: Option<&Path>, output: &Path) -> Result<(), &'static str> {
    let bytes = if let Some(source) = source {
        let installed = config::read(source).map_err(|error| match error {
            config::ConfigError::Unreadable => "Desktop OAuth build configuration is unreadable",
            config::ConfigError::TooLarge => {
                "Desktop OAuth build configuration exceeds its size limit"
            }
            config::ConfigError::Invalid => "Invalid Desktop OAuth build configuration",
        })?;
        #[derive(serde::Serialize)]
        struct DesktopConfig {
            installed: config::InstalledConfig,
        }
        Zeroizing::new(
            serde_json::to_vec(&DesktopConfig { installed })
                .map_err(|_| "Could not encode Desktop OAuth build configuration")?,
        )
    } else {
        Zeroizing::new(Vec::new())
    };
    std::fs::write(output, &*bytes).map_err(|_| "Could not stage Desktop OAuth build configuration")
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
            br#"{"installed":{"client_id":"first.apps.googleusercontent.com","client_id":"second.apps.googleusercontent.com"}}"#,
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
