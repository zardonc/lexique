use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
};

fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub(crate) fn matches_marker(root: &Path, id: &str, directory: &Path) -> Result<bool, String> {
    if !valid_id(id) {
        return Err("Invalid installation identity".into());
    }
    match fs::read_to_string(root.join(id)) {
        Ok(saved) => Ok(saved == directory.to_string_lossy()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Could not read sync installation marker: {error}")),
    }
}

pub(crate) fn retain_marker(root: &Path, id: &str, directory: &Path) -> Result<(), String> {
    if !valid_id(id) {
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
