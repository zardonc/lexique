pub(crate) const GOOGLE_DRIVE_CLIENT_SLOT: &str = "google_drive_client";
pub(crate) const GOOGLE_DRIVE_OAUTH_SLOT: &str = "google_drive_oauth";
pub(crate) const AI_PROVIDER_SLOT_PREFIX: &str = "ai_provider:";

pub(crate) trait CredentialStore {
    fn read(&self, slot: &str) -> Result<Option<String>, String>;
    fn write(&self, slot: &str, secret: &str) -> Result<(), String>;
    fn clear(&self, slot: &str) -> Result<(), String>;
}

pub(crate) fn valid_profile_id(id: &str) -> Result<(), String> {
    if !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        Ok(())
    } else {
        Err("Invalid AI provider profile id".into())
    }
}

pub(crate) fn ai_provider_slot(id: &str) -> Result<String, String> {
    valid_profile_id(id)?;
    Ok(format!("{AI_PROVIDER_SLOT_PREFIX}{id}"))
}

pub(crate) fn read_ai_provider_key(
    store: &dyn CredentialStore,
    id: &str,
) -> Result<Option<String>, String> {
    let slot = ai_provider_slot(id)?;
    match store.read(&slot)? {
        Some(secret) => Ok(Some(secret)),
        None if id == lexique_storage::DEFAULT_MIGRATED_PROFILE_ID => {
            store.read("openai_compatible")
        }
        None => Ok(None),
    }
}

pub(crate) fn ai_provider_key_state(store: &dyn CredentialStore, id: &str) -> &'static str {
    match read_ai_provider_key(store, id) {
        Ok(Some(_)) => "configured",
        Ok(None) => "missing",
        Err(_) => "unreadable",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    struct MemoryStore(Mutex<BTreeMap<String, String>>);

    impl CredentialStore for MemoryStore {
        fn read(&self, slot: &str) -> Result<Option<String>, String> {
            valid_slot(slot)?;
            Ok(self.0.lock().unwrap().get(slot).cloned())
        }
        fn write(&self, slot: &str, secret: &str) -> Result<(), String> {
            valid_slot(slot)?;
            self.0
                .lock()
                .unwrap()
                .insert(slot.to_string(), secret.to_string());
            Ok(())
        }
        fn clear(&self, slot: &str) -> Result<(), String> {
            valid_slot(slot)?;
            self.0.lock().unwrap().remove(slot);
            Ok(())
        }
    }

    #[test]
    fn oauth_has_a_separate_native_credential_slot() {
        assert!(valid_slot("google_drive_oauth").is_ok());
        assert!(valid_translation_slot("google_drive_oauth").is_err());
        assert!(valid_slot("google_drive_client").is_ok());
        assert!(valid_translation_slot("google_drive_client").is_err());
        assert!(valid_slot("google_drive").is_err());
    }

    #[test]
    fn ai_provider_slots_enforce_sanitized_ids_and_legacy_fallback() {
        assert!(valid_slot("ai_provider:default-openai").is_ok());
        assert!(valid_slot("ai_provider:local_ollama_1").is_ok());
        assert!(valid_slot("ai_provider:").is_err());
        assert!(valid_slot("ai_provider:bad/id").is_err());
        assert!(valid_slot("ai_provider:bad id").is_err());
        assert!(valid_slot(&format!("ai_provider:{}", "a".repeat(65))).is_err());

        let store = MemoryStore(Mutex::new(BTreeMap::new()));
        store.write("openai_compatible", "legacy-secret").unwrap();
        assert_eq!(
            read_ai_provider_key(&store, lexique_storage::DEFAULT_MIGRATED_PROFILE_ID)
                .unwrap()
                .as_deref(),
            Some("legacy-secret")
        );
        assert_eq!(
            ai_provider_key_state(&store, lexique_storage::DEFAULT_MIGRATED_PROFILE_ID),
            "configured"
        );
        assert_eq!(ai_provider_key_state(&store, "other-profile"), "missing");

        store
            .write("ai_provider:default-openai", "new-secret")
            .unwrap();
        assert_eq!(
            read_ai_provider_key(&store, lexique_storage::DEFAULT_MIGRATED_PROFILE_ID)
                .unwrap()
                .as_deref(),
            Some("new-secret")
        );
    }
}

pub(crate) fn valid_slot(slot: &str) -> Result<(), String> {
    if matches!(
        slot,
        "deepl" | "openai_compatible" | GOOGLE_DRIVE_OAUTH_SLOT | GOOGLE_DRIVE_CLIENT_SLOT
    ) {
        return Ok(());
    }
    if let Some(id) = slot.strip_prefix(AI_PROVIDER_SLOT_PREFIX) {
        return valid_profile_id(id);
    }
    Err("Invalid credential slot".into())
}

pub(crate) fn valid_translation_slot(slot: &str) -> Result<(), String> {
    if matches!(slot, "deepl" | "openai_compatible") {
        Ok(())
    } else {
        Err("Invalid translation credential slot".into())
    }
}
