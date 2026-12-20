use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

pub(crate) const GOOGLE_DRIVE_CLIENT_SLOT: &str = "sync_client:google_drive";
pub(crate) const GOOGLE_DRIVE_OAUTH_SLOT: &str = "sync_oauth:google_drive";
pub(crate) const ONEDRIVE_CLIENT_SLOT: &str = "sync_client:onedrive";
pub(crate) const ONEDRIVE_OAUTH_SLOT: &str = "sync_oauth:onedrive";
pub(crate) const LEGACY_GOOGLE_CLIENT_SLOT: &str = "google_drive_client";
pub(crate) const LEGACY_GOOGLE_OAUTH_SLOT: &str = "google_drive_oauth";
pub(crate) const TENCENT_OCR_SLOT: &str = "tencent_ocr";
pub(crate) const AI_PROVIDER_SLOT_PREFIX: &str = "ai_provider:";

#[derive(Clone, Deserialize, Serialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub(crate) struct TencentOcrCredentials {
    pub secret_id: String,
    pub secret_key: String,
}

pub(crate) fn validate_tencent_ocr_credentials(
    credentials: &TencentOcrCredentials,
) -> Result<TencentOcrCredentials, String> {
    let secret_id = credentials.secret_id.trim();
    let secret_key = credentials.secret_key.trim();
    let valid_part = |value: &str| {
        !value.is_empty()
            && value.len() <= 256
            && !value
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace())
    };
    if !valid_part(secret_id) || !valid_part(secret_key) {
        return Err("Invalid Tencent Cloud OCR credentials".into());
    }
    Ok(TencentOcrCredentials {
        secret_id: secret_id.to_owned(),
        secret_key: secret_key.to_owned(),
    })
}

pub(crate) fn read_tencent_ocr_credentials(
    store: &dyn CredentialStore,
) -> Result<Option<TencentOcrCredentials>, String> {
    match store.read(TENCENT_OCR_SLOT)? {
        Some(raw) => {
            let raw = Zeroizing::new(raw);
            let parsed: TencentOcrCredentials =
                serde_json::from_str(&raw).map_err(|_| "Unreadable credential".to_string())?;
            validate_tencent_ocr_credentials(&parsed)
                .map(Some)
                .map_err(|_| "Unreadable credential".to_string())
        }
        None => Ok(None),
    }
}

pub(crate) fn write_tencent_ocr_credentials(
    store: &dyn CredentialStore,
    credentials: &TencentOcrCredentials,
) -> Result<(), String> {
    let clean = validate_tencent_ocr_credentials(credentials)?;
    let encoded = Zeroizing::new(
        serde_json::to_string(&clean).map_err(|_| "Could not encode credential".to_string())?,
    );
    store.write(TENCENT_OCR_SLOT, &encoded)
}

pub(crate) fn clear_tencent_ocr_credentials(store: &dyn CredentialStore) -> Result<(), String> {
    store.clear(TENCENT_OCR_SLOT)
}

pub(crate) fn tencent_ocr_credential_state(store: &dyn CredentialStore) -> &'static str {
    match read_tencent_ocr_credentials(store) {
        Ok(Some(_)) => "configured",
        Ok(None) => "missing",
        Err(_) => "unreadable",
    }
}

pub(crate) trait CredentialStore {
    fn read(&self, slot: &str) -> Result<Option<String>, String>;
    fn write(&self, slot: &str, secret: &str) -> Result<(), String>;
    fn clear(&self, slot: &str) -> Result<(), String>;
}

pub(crate) fn read_sync_credential(
    store: &dyn CredentialStore,
    slot: &str,
    legacy: &str,
) -> Result<Option<Zeroizing<String>>, String> {
    if let Some(saved) = store.read(slot)? {
        return Ok(Some(Zeroizing::new(saved)));
    }
    let Some(saved) = store.read(legacy)?.map(Zeroizing::new) else {
        return Ok(None);
    };
    // The old slot remains usable if writing its new namespace fails.
    store.write(slot, &saved)?;
    store.clear(legacy)?;
    Ok(Some(saved))
}

pub(crate) fn clear_google_oauth(store: &dyn CredentialStore) -> Result<(), String> {
    // A retained legacy token must never become a fallback after disconnecting.
    store.clear(LEGACY_GOOGLE_OAUTH_SLOT)?;
    store.clear(GOOGLE_DRIVE_OAUTH_SLOT)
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
        for slot in [
            "sync_oauth:google_drive",
            "sync_client:google_drive",
            "sync_oauth:onedrive",
            "sync_client:onedrive",
        ] {
            assert!(valid_slot(slot).is_ok());
            assert!(valid_translation_slot(slot).is_err());
        }
        assert!(valid_slot("sync_oauth:unknown").is_err());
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

    #[test]
    fn tencent_ocr_slot_stores_json_credentials_separately_from_translation_slots() {
        assert!(valid_slot(TENCENT_OCR_SLOT).is_ok());
        assert!(valid_translation_slot(TENCENT_OCR_SLOT).is_err());

        let store = MemoryStore(Mutex::new(BTreeMap::new()));
        assert_eq!(tencent_ocr_credential_state(&store), "missing");
        assert!(read_tencent_ocr_credentials(&store).unwrap().is_none());

        let invalid = TencentOcrCredentials {
            secret_id: "   ".into(),
            secret_key: "key".into(),
        };
        assert!(write_tencent_ocr_credentials(&store, &invalid).is_err());

        let valid = TencentOcrCredentials {
            secret_id: "AKIDtest123".into(),
            secret_key: "SecretKey456".into(),
        };
        write_tencent_ocr_credentials(&store, &valid).unwrap();
        assert_eq!(tencent_ocr_credential_state(&store), "configured");
        let loaded = read_tencent_ocr_credentials(&store).unwrap().unwrap();
        assert_eq!(loaded.secret_id, "AKIDtest123");
        assert_eq!(loaded.secret_key, "SecretKey456");

        // Malformed JSON in the slot must surface as unreadable.
        store.write(TENCENT_OCR_SLOT, "{bad-json").unwrap();
        assert_eq!(tencent_ocr_credential_state(&store), "unreadable");
        assert!(read_tencent_ocr_credentials(&store).is_err());

        clear_tencent_ocr_credentials(&store).unwrap();
        assert_eq!(tencent_ocr_credential_state(&store), "missing");
    }
}

pub(crate) fn valid_slot(slot: &str) -> Result<(), String> {
    if matches!(
        slot,
        "deepl"
            | "openai_compatible"
            | GOOGLE_DRIVE_OAUTH_SLOT
            | GOOGLE_DRIVE_CLIENT_SLOT
            | LEGACY_GOOGLE_OAUTH_SLOT
            | LEGACY_GOOGLE_CLIENT_SLOT
            | "sync_oauth:onedrive"
            | "sync_client:onedrive"
            | TENCENT_OCR_SLOT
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
