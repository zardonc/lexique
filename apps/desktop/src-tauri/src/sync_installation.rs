use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
};

pub(crate) fn matches_marker(root: &Path, id: &str, directory: &Path) -> Result<bool, String> {
    if lexique_sync::validate_identity(id).is_err() {
        return Err("Invalid installation identity".into());
    }
    match fs::read_to_string(root.join(id)) {
        Ok(saved) => Ok(saved == directory.to_string_lossy()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Could not read sync installation marker: {error}")),
    }
}

pub(crate) fn retain_marker(root: &Path, id: &str, directory: &Path) -> Result<(), String> {
    if lexique_sync::validate_identity(id).is_err() {
        return Err("Invalid installation identity".into());
    }
    fs::create_dir_all(root)
        .map_err(|e| format!("Could not create sync installation registry: {e}"))?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join(id))
        .map_err(|e| format!("Could not create sync installation marker: {e}"))?;
    file.write_all(directory.to_string_lossy().as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("Could not retain sync installation marker: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_installation_ids_are_rejected_before_file_access() {
        let root = std::env::temp_dir().join(format!(
            "lexique-invalid-installation-{}",
            std::process::id()
        ));
        assert!(!root.exists());
        for id in [
            "",
            "../invalid",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaag",
        ] {
            assert!(matches_marker(&root, id, &root).is_err());
            assert!(retain_marker(&root, id, &root).is_err());
        }
        assert!(!root.exists());
    }

    #[test]
    fn external_marker_distinguishes_two_portable_directories_on_the_same_machine() {
        let root =
            std::env::temp_dir().join(format!("lexique-installation-{}", std::process::id()));
        fs::create_dir_all(root.join("first")).unwrap();
        fs::create_dir_all(root.join("second")).unwrap();
        fs::create_dir_all(root.join("markers")).unwrap();
        let first = fs::canonicalize(root.join("first")).unwrap();
        let second = fs::canonicalize(root.join("second")).unwrap();
        let markers = root.join("markers");
        retain_marker(&markers, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &first).unwrap();
        assert!(matches_marker(&markers, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &first).unwrap());
        assert!(!matches_marker(&markers, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &second).unwrap());
        assert!(!matches_marker(&markers, "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", &first).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
}
