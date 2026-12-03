pub(crate) trait CredentialStore {
    fn read(&self, slot: &str) -> Result<Option<String>, String>;
    fn write(&self, slot: &str, secret: &str) -> Result<(), String>;
    fn clear(&self, slot: &str) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oauth_has_a_separate_native_credential_slot() {
        assert!(valid_slot("google_drive_oauth").is_ok());
        assert!(valid_translation_slot("google_drive_oauth").is_err());
        assert!(valid_slot("google_drive_client").is_ok());
        assert!(valid_translation_slot("google_drive_client").is_err());
        assert!(valid_slot("google_drive").is_err());
    }
}

pub(crate) fn valid_slot(slot: &str) -> Result<(), String> {
    if matches!(
        slot,
        "deepl" | "openai_compatible" | "google_drive_oauth" | "google_drive_client"
    ) {
        Ok(())
    } else {
        Err("Invalid credential slot".into())
    }
}

pub(crate) fn valid_translation_slot(slot: &str) -> Result<(), String> {
    if matches!(slot, "deepl" | "openai_compatible") {
        Ok(())
    } else {
        Err("Invalid translation credential slot".into())
    }
}
