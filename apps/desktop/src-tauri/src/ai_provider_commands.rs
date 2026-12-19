use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{
    llm::{
        CancellationToken, LlmMessage, LlmProvider, LlmRequest, LlmResponseFormat,
        openai_compatible::OpenAiCompatibleProvider,
    },
    maintenance::MaintenanceCoordinator,
    translation_commands::{ConnectionResult, credentials},
    translation_store::{
        CredentialStore, ai_provider_key_state, ai_provider_slot, read_ai_provider_key,
        valid_profile_id,
    },
    vocabulary::{DatabasePath, open},
};

/// Loads `ai-providers`, acquiring a `MaintenanceCoordinator` write admission before running
/// the one-time legacy OpenAI migration so read-only callers never mutate SQLite under `admit_reader()`.
pub(crate) fn load_ai_providers_with_maintenance(
    connection: &rusqlite::Connection,
    store: &dyn CredentialStore,
    maintenance: &MaintenanceCoordinator,
    already_admitted_writer: bool,
) -> Result<lexique_storage::AiProviderConfig, String> {
    match lexique_storage::ai_providers_migration_check(connection)
        .map_err(|error| error.to_string())?
    {
        lexique_storage::AiProviderMigrationCheck::AlreadyMigrated => {
            lexique_storage::ai_providers(connection).map_err(|error| error.to_string())
        }
        lexique_storage::AiProviderMigrationCheck::NeedsMigration => {
            let _write = if already_admitted_writer {
                None
            } else {
                Some(maintenance.admit()?)
            };
            lexique_storage::ai_providers_with_migration(connection, false)
                .map_err(|error| error.to_string())
        }
        lexique_storage::AiProviderMigrationCheck::CheckLegacyCredential => {
            let has_legacy_key = store
                .read("openai_compatible")
                .map_err(|error| format!("credential_unreadable: {error}"))?
                .is_some();
            if !has_legacy_key {
                return Ok(lexique_storage::AiProviderConfig::default());
            }
            let _write = if already_admitted_writer {
                None
            } else {
                Some(maintenance.admit()?)
            };
            lexique_storage::ai_providers_with_migration(connection, true)
                .map_err(|error| error.to_string())
        }
    }
}

pub(crate) struct ResolvedAiProviderTarget {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

pub(crate) enum AiProviderResolveError {
    InvalidProfileId(String),
    LoadFailed(String),
    ProfileNotFound,
    CredentialUnreadable(String),
}

pub(crate) fn resolve_ai_provider_target(
    connection: &rusqlite::Connection,
    store: &dyn CredentialStore,
    maintenance: &MaintenanceCoordinator,
    profile_id: &str,
    model_override: &str,
) -> Result<ResolvedAiProviderTarget, AiProviderResolveError> {
    valid_profile_id(profile_id).map_err(AiProviderResolveError::InvalidProfileId)?;
    let config = load_ai_providers_with_maintenance(connection, store, maintenance, false)
        .map_err(AiProviderResolveError::LoadFailed)?;
    let profile = config
        .profiles
        .into_iter()
        .find(|item| item.id == profile_id)
        .ok_or(AiProviderResolveError::ProfileNotFound)?;
    let model = if !model_override.trim().is_empty() {
        model_override.trim().to_string()
    } else {
        profile.default_model.trim().to_string()
    };
    let api_key = read_ai_provider_key(store, &profile.id)
        .map_err(AiProviderResolveError::CredentialUnreadable)?
        .unwrap_or_default();
    Ok(ResolvedAiProviderTarget {
        base_url: profile.base_url,
        model,
        api_key,
    })
}

#[derive(Debug, Serialize)]
pub(crate) struct AiProviderProfileView {
    pub id: String,
    pub name: String,
    pub protocol: lexique_storage::AiProviderProtocol,
    pub base_url: String,
    pub default_model: String,
    pub api_key_state: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct AiProviderSettingsResponse {
    pub profiles: Vec<AiProviderProfileView>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AiProviderKeyReplacement {
    pub profile_id: String,
    pub key: String,
}

fn validate_profile(profile: &lexique_storage::AiProviderProfile) -> Result<(), String> {
    valid_profile_id(&profile.id)?;
    let name = profile.name.trim();
    if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
        return Err("invalid_request".into());
    }
    if profile.base_url.len() > 512 || profile.base_url.chars().any(char::is_control) {
        return Err("invalid_request".into());
    }
    if profile.default_model.len() > 256 || profile.default_model.chars().any(char::is_control) {
        return Err("invalid_request".into());
    }
    if !profile.base_url.trim().is_empty() {
        let model = if profile.default_model.trim().is_empty() {
            "placeholder"
        } else {
            &profile.default_model
        };
        crate::llm::openai_compatible::endpoint(&profile.base_url, model, "placeholder")
            .map_err(|error| error.code().to_string())?;
    }
    Ok(())
}

fn validate_key(key: &str) -> Result<(), String> {
    if key.is_empty() || key.len() > 4096 || key.chars().any(char::is_control) {
        return Err("Invalid credential".into());
    }
    Ok(())
}

fn build_profile_views(
    store: &dyn CredentialStore,
    config: lexique_storage::AiProviderConfig,
) -> AiProviderSettingsResponse {
    let profiles = config
        .profiles
        .into_iter()
        .map(|profile| {
            let api_key_state = ai_provider_key_state(store, &profile.id);
            AiProviderProfileView {
                id: profile.id,
                name: profile.name,
                protocol: profile.protocol,
                base_url: profile.base_url,
                default_model: profile.default_model,
                api_key_state,
            }
        })
        .collect();
    AiProviderSettingsResponse { profiles }
}

fn restore_slot(store: &dyn CredentialStore, slot: &str, previous: Option<&str>) -> Option<String> {
    previous.and_then(|secret| store.write(slot, secret).err())
}

fn clear_ai_provider_slots(store: &dyn CredentialStore, profile_id: &str) -> Result<(), String> {
    let slot = ai_provider_slot(profile_id)?;
    store.clear(&slot)?;
    if profile_id == lexique_storage::DEFAULT_MIGRATED_PROFILE_ID {
        store.clear("openai_compatible")?;
    }
    Ok(())
}

fn delete_ai_provider_profile_impl(
    connection: &rusqlite::Connection,
    store: &dyn CredentialStore,
    maintenance: &MaintenanceCoordinator,
    profile_id: &str,
) -> Result<AiProviderSettingsResponse, String> {
    let slot = ai_provider_slot(profile_id)?;
    let _admission = maintenance.admit()?;
    let tx = connection
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let current = load_ai_providers_with_maintenance(&tx, store, maintenance, true)?;
    let existed = current.profiles.iter().any(|item| item.id == profile_id);
    if !existed {
        clear_ai_provider_slots(store, profile_id)?;
        tx.commit().map_err(|error| error.to_string())?;
        return Ok(build_profile_views(store, current));
    }

    let updated = lexique_storage::AiProviderConfig {
        profiles: current
            .profiles
            .into_iter()
            .filter(|item| item.id != profile_id)
            .collect(),
    };
    lexique_storage::set_ai_providers(&tx, &updated).map_err(|error| error.to_string())?;

    let is_default_migrated = profile_id == lexique_storage::DEFAULT_MIGRATED_PROFILE_ID;
    let primary_backup = store.read(&slot)?.map(zeroize::Zeroizing::new);
    let legacy_backup = if is_default_migrated {
        store
            .read("openai_compatible")?
            .map(zeroize::Zeroizing::new)
    } else {
        None
    };

    store.clear(&slot)?;
    if is_default_migrated && let Err(error) = store.clear("openai_compatible") {
        let restore_err = restore_slot(store, &slot, primary_backup.as_deref().map(String::as_str));
        return match restore_err {
            Some(restore_err) => Err(format!("{error}; restore failed: {restore_err}")),
            None => Err(error),
        };
    }

    if let Err(error) = tx.commit() {
        let mut restore_errors = Vec::new();
        if let Some(err) = restore_slot(store, &slot, primary_backup.as_deref().map(String::as_str))
        {
            restore_errors.push(err);
        }
        if is_default_migrated
            && let Some(err) = restore_slot(
                store,
                "openai_compatible",
                legacy_backup.as_deref().map(String::as_str),
            )
        {
            restore_errors.push(err);
        }
        return if restore_errors.is_empty() {
            Err(error.to_string())
        } else {
            Err(format!(
                "{error}; restore failed: {}",
                restore_errors.join(", ")
            ))
        };
    }

    Ok(build_profile_views(store, updated))
}

fn update_ai_provider_settings_impl(
    connection: &rusqlite::Connection,
    store: &dyn CredentialStore,
    config: Option<&lexique_storage::AiProviderConfig>,
    replacement: Option<&AiProviderKeyReplacement>,
) -> Result<(), String> {
    if config.is_none() && replacement.is_none() {
        return Ok(());
    }
    let transaction = if config.is_some() {
        Some(
            rusqlite::Transaction::new_unchecked(
                connection,
                rusqlite::TransactionBehavior::Immediate,
            )
            .map_err(|error| error.to_string())?,
        )
    } else {
        None
    };
    let migration_check = lexique_storage::ai_providers_migration_check(connection)
        .map_err(|error| error.to_string())?;
    let current = match migration_check {
        lexique_storage::AiProviderMigrationCheck::AlreadyMigrated => {
            lexique_storage::ai_providers(connection).map_err(|error| error.to_string())?
        }
        lexique_storage::AiProviderMigrationCheck::NeedsMigration
        | lexique_storage::AiProviderMigrationCheck::CheckLegacyCredential => {
            lexique_storage::AiProviderConfig::default()
        }
    };
    if let Some(config) = config {
        let missing_migrated = migration_check
            == lexique_storage::AiProviderMigrationCheck::NeedsMigration
            && !config
                .profiles
                .iter()
                .any(|item| item.id == lexique_storage::DEFAULT_MIGRATED_PROFILE_ID);
        if missing_migrated
            || current
                .profiles
                .iter()
                .any(|profile| !config.profiles.iter().any(|item| item.id == profile.id))
        {
            return Err("AI provider profiles changed; reload settings before saving".into());
        }
        if let Some(replacement) = replacement
            && !config
                .profiles
                .iter()
                .any(|item| item.id == replacement.profile_id)
        {
            return Err("AI provider profile not found".into());
        }
        lexique_storage::set_ai_providers(connection, config).map_err(|error| error.to_string())?;
    } else if let Some(replacement) = replacement {
        let target_exists = current
            .profiles
            .iter()
            .any(|item| item.id == replacement.profile_id)
            || (migration_check == lexique_storage::AiProviderMigrationCheck::NeedsMigration
                && replacement.profile_id == lexique_storage::DEFAULT_MIGRATED_PROFILE_ID);
        if !target_exists {
            return Err("AI provider profile not found".into());
        }
    }
    if let Some(replacement) = replacement {
        let slot = ai_provider_slot(&replacement.profile_id)?;
        store.write(&slot, &replacement.key)?;
    }
    if let Some(transaction) = transaction {
        transaction.commit().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn ai_provider_settings(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    config: Option<lexique_storage::AiProviderConfig>,
    replacement: Option<AiProviderKeyReplacement>,
) -> Result<AiProviderSettingsResponse, String> {
    if let Some(config) = &config {
        if config.profiles.len() > 32 {
            return Err("invalid_request".into());
        }
        let mut seen = HashSet::new();
        for profile in &config.profiles {
            validate_profile(profile)?;
            if !seen.insert(profile.id.as_str()) {
                return Err("invalid_request".into());
            }
        }
    }
    if let Some(replacement) = &replacement {
        valid_profile_id(&replacement.profile_id)?;
        validate_key(&replacement.key)?;
    }
    let admission = if config.is_some() || replacement.is_some() {
        Some(maintenance.admit()?)
    } else {
        None
    };
    let reader = if admission.is_none() {
        Some(maintenance.admit_reader()?)
    } else {
        None
    };
    let has_write_admission = admission.is_some();
    let maintenance = maintenance.inner().clone();
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let (_admission, _reader) = (admission, reader);
        let connection = open(&path)?;
        let store = credentials(&path)?;
        update_ai_provider_settings_impl(
            &connection,
            store.as_ref(),
            config.as_ref(),
            replacement.as_ref(),
        )?;
        let loaded = if let Some(config) = config {
            config
        } else {
            load_ai_providers_with_maintenance(
                &connection,
                store.as_ref(),
                &maintenance,
                has_write_admission,
            )?
        };
        Ok(build_profile_views(store.as_ref(), loaded))
    })
    .await
    .map_err(|error| format!("Could not access AI provider settings: {error}"))?
}

#[tauri::command]
pub(crate) async fn ai_provider_delete_profile(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    profile_id: String,
) -> Result<AiProviderSettingsResponse, String> {
    valid_profile_id(&profile_id)?;
    let maintenance = maintenance.inner().clone();
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let connection = open(&path)?;
        let store = credentials(&path)?;
        delete_ai_provider_profile_impl(&connection, store.as_ref(), &maintenance, &profile_id)
    })
    .await
    .map_err(|error| format!("Could not delete AI provider profile: {error}"))?
}

#[tauri::command]
pub(crate) async fn ai_provider_clear_key(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    profile_id: String,
) -> Result<(), String> {
    valid_profile_id(&profile_id)?;
    let admission = maintenance.admit()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        let store = credentials(&path)?;
        clear_ai_provider_slots(store.as_ref(), &profile_id)
    })
    .await
    .map_err(|error| format!("Could not clear AI provider credential: {error}"))?
}

#[tauri::command]
pub(crate) async fn ai_provider_test_text(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    profile: lexique_storage::AiProviderProfile,
    replacement_key: Option<String>,
) -> Result<ConnectionResult, String> {
    validate_profile(&profile)?;
    if let Some(key) = &replacement_key {
        validate_key(key)?;
    }
    let reader = maintenance.admit_reader()?;
    let path = DatabasePath(path.0.clone());
    let profile_id = profile.id.clone();
    let key = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let _reader = reader;
        if let Some(key) = replacement_key {
            return Ok(key);
        }
        let store = credentials(&path)?;
        read_ai_provider_key(store.as_ref(), &profile_id)
            .map_err(|error| format!("credential_unreadable: {error}"))
            .map(Option::unwrap_or_default)
    })
    .await
    .map_err(|error| format!("Could not read AI provider credential: {error}"))??;

    let url =
        crate::llm::openai_compatible::endpoint(&profile.base_url, &profile.default_model, &key)
            .map_err(|error| error.code().to_string())?;
    let host = url.host_str().ok_or("invalid_request")?.to_string();

    let started = std::time::Instant::now();
    let provider = OpenAiCompatibleProvider::new(&profile.base_url, &key);
    let request = LlmRequest {
        model: profile.default_model.trim().to_string(),
        messages: vec![LlmMessage::user_text("Reply with OK.")],
        temperature: Some(0.0),
        max_tokens: Some(16),
        stream: false,
        response_format: LlmResponseFormat::Text,
    };

    tokio::time::timeout(
        std::time::Duration::from_secs(15),
        provider.complete(request, CancellationToken::new(), &mut |_| {}),
    )
    .await
    .map_err(|_| "network_or_timeout".to_string())?
    .map_err(|error| error.code().to_string())?;

    Ok(ConnectionResult {
        host,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    struct EmptyStore;
    impl CredentialStore for EmptyStore {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn migration_requires_write_admission_while_already_migrated_reads_stay_read_only() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let legacy: lexique_storage::TranslationPreferences =
            serde_json::from_value(serde_json::json!({
                "active_provider": "openai_compatible",
                "source_language": "auto",
                "target_language": "zh-CN",
                "deepl": { "tier": "free" },
                "openai_compatible": {
                    "base_url": "https://legacy.example/v1",
                    "model": "gpt-4o-mini"
                }
            }))
            .unwrap();
        lexique_storage::set_translation_preferences(&connection, &legacy).unwrap();

        let maintenance = MaintenanceCoordinator::default();
        let cancelled = AtomicBool::new(false);
        let guard = maintenance.begin(&cancelled).unwrap();

        // While maintenance is active, migration must refuse with maintenance_busy instead of writing under admit_reader.
        let err = load_ai_providers_with_maintenance(&connection, &EmptyStore, &maintenance, false)
            .unwrap_err();
        assert!(err.contains("maintenance_busy"), "unexpected error: {err}");
        drop(guard);

        // Once maintenance finishes, migration acquires write admission and succeeds.
        let migrated =
            load_ai_providers_with_maintenance(&connection, &EmptyStore, &maintenance, false)
                .unwrap();
        assert_eq!(migrated.profiles.len(), 1);
        assert_eq!(
            migrated.profiles[0].id,
            lexique_storage::DEFAULT_MIGRATED_PROFILE_ID
        );

        // Subsequent reads no longer need write admission and succeed even while maintenance writers are paused.
        let guard = maintenance.begin(&cancelled).unwrap();
        let loaded =
            load_ai_providers_with_maintenance(&connection, &EmptyStore, &maintenance, false)
                .unwrap();
        assert_eq!(loaded, migrated);
        drop(guard);
    }

    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingUnreadableLegacyStore(AtomicUsize);
    impl CredentialStore for CountingUnreadableLegacyStore {
        fn read(&self, slot: &str) -> Result<Option<String>, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            if slot == "openai_compatible" {
                Err("Unreadable credential".into())
            } else {
                Ok(None)
            }
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    struct LegacyKeyOnlyStore;
    impl CredentialStore for LegacyKeyOnlyStore {
        fn read(&self, slot: &str) -> Result<Option<String>, String> {
            if slot == "openai_compatible" {
                Ok(Some("legacy-only-secret".into()))
            } else {
                Ok(None)
            }
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn legacy_key_only_unreadable_credential_surfaces_error() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let maintenance = MaintenanceCoordinator::default();
        let store = CountingUnreadableLegacyStore(AtomicUsize::new(0));

        let err = load_ai_providers_with_maintenance(&connection, &store, &maintenance, false)
            .unwrap_err();
        assert!(
            err.starts_with("credential_unreadable:") && err.contains("Unreadable credential"),
            "expected visible credential_unreadable error, got: {err}"
        );
        assert_eq!(store.0.load(Ordering::SeqCst), 1);
        assert!(
            lexique_storage::ai_providers(&connection)
                .unwrap()
                .profiles
                .is_empty()
        );
    }

    #[test]
    fn migrated_and_url_configured_profiles_skip_legacy_credential_probe() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let legacy: lexique_storage::TranslationPreferences =
            serde_json::from_value(serde_json::json!({
                "active_provider": "openai_compatible",
                "source_language": "auto",
                "target_language": "zh-CN",
                "deepl": { "tier": "free" },
                "openai_compatible": {
                    "base_url": "https://legacy.example/v1",
                    "model": "gpt-4o-mini"
                }
            }))
            .unwrap();
        lexique_storage::set_translation_preferences(&connection, &legacy).unwrap();

        let maintenance = MaintenanceCoordinator::default();
        let store = CountingUnreadableLegacyStore(AtomicUsize::new(0));

        // URL/model migration does not read the legacy credential slot.
        let migrated =
            load_ai_providers_with_maintenance(&connection, &store, &maintenance, false).unwrap();
        assert_eq!(migrated.profiles.len(), 1);
        assert_eq!(store.0.load(Ordering::SeqCst), 0);

        // Already-migrated reads also skip the legacy credential slot.
        let loaded =
            load_ai_providers_with_maintenance(&connection, &store, &maintenance, false).unwrap();
        assert_eq!(loaded, migrated);
        assert_eq!(store.0.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn legacy_key_only_readable_migrates_while_missing_key_stays_read_only() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let maintenance = MaintenanceCoordinator::default();
        let cancelled = AtomicBool::new(false);

        // Missing legacy key needs no write admission even during maintenance.
        let guard = maintenance.begin(&cancelled).unwrap();
        let empty =
            load_ai_providers_with_maintenance(&connection, &EmptyStore, &maintenance, false)
                .unwrap();
        assert!(empty.profiles.is_empty());

        // Present legacy key requires write admission and fails with maintenance_busy while paused.
        let err = load_ai_providers_with_maintenance(
            &connection,
            &LegacyKeyOnlyStore,
            &maintenance,
            false,
        )
        .unwrap_err();
        assert!(err.contains("maintenance_busy"), "unexpected error: {err}");
        drop(guard);

        let migrated = load_ai_providers_with_maintenance(
            &connection,
            &LegacyKeyOnlyStore,
            &maintenance,
            false,
        )
        .unwrap();
        assert_eq!(migrated.profiles.len(), 1);
        assert_eq!(
            migrated.profiles[0].id,
            lexique_storage::DEFAULT_MIGRATED_PROFILE_ID
        );
    }

    struct MapStore {
        entries: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
        fail_clear_slot: Option<&'static str>,
        clear_calls: AtomicUsize,
    }

    impl MapStore {
        fn with_entries(entries: &[(&str, &str)], fail_clear_slot: Option<&'static str>) -> Self {
            Self {
                entries: std::sync::Mutex::new(
                    entries
                        .iter()
                        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                        .collect(),
                ),
                fail_clear_slot,
                clear_calls: AtomicUsize::new(0),
            }
        }

        fn get(&self, slot: &str) -> Option<String> {
            self.entries.lock().unwrap().get(slot).cloned()
        }
    }

    impl CredentialStore for MapStore {
        fn read(&self, slot: &str) -> Result<Option<String>, String> {
            Ok(self.entries.lock().unwrap().get(slot).cloned())
        }
        fn write(&self, slot: &str, secret: &str) -> Result<(), String> {
            self.entries
                .lock()
                .unwrap()
                .insert(slot.to_string(), secret.to_string());
            Ok(())
        }
        fn clear(&self, slot: &str) -> Result<(), String> {
            self.clear_calls.fetch_add(1, Ordering::SeqCst);
            if self.fail_clear_slot == Some(slot) {
                return Err("Keychain locked".into());
            }
            self.entries.lock().unwrap().remove(slot);
            Ok(())
        }
    }

    fn seed_two_profiles(connection: &rusqlite::Connection) {
        lexique_storage::initialize(connection).unwrap();
        lexique_storage::set_ai_providers(
            connection,
            &lexique_storage::AiProviderConfig {
                profiles: vec![
                    lexique_storage::AiProviderProfile {
                        id: "default-openai".into(),
                        name: "Default".into(),
                        protocol: lexique_storage::AiProviderProtocol::OpenaiCompatible,
                        base_url: "https://a.example/v1".into(),
                        default_model: "model-a".into(),
                    },
                    lexique_storage::AiProviderProfile {
                        id: "second".into(),
                        name: "Second".into(),
                        protocol: lexique_storage::AiProviderProtocol::OpenaiCompatible,
                        base_url: "https://b.example/v1".into(),
                        default_model: "model-b".into(),
                    },
                ],
            },
        )
        .unwrap();
    }

    #[test]
    fn saving_profiles_cannot_remove_existing_profiles_or_replace_their_keys() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        seed_two_profiles(&connection);
        let previous = lexique_storage::ai_providers(&connection).unwrap();
        let store = MapStore::with_entries(&[("ai_provider:second", "saved-key")], None);
        let replacement = AiProviderKeyReplacement {
            profile_id: "second".into(),
            key: "replacement-key".into(),
        };
        for profiles in [vec![previous.profiles[0].clone()], vec![]] {
            let result = update_ai_provider_settings_impl(
                &connection,
                &store,
                Some(&lexique_storage::AiProviderConfig { profiles }),
                Some(&replacement),
            );
            assert!(
                result.is_err(),
                "saving must reject implicit profile removal"
            );
            assert_eq!(
                lexique_storage::ai_providers(&connection).unwrap(),
                previous
            );
            assert_eq!(
                store.get("ai_provider:second").as_deref(),
                Some("saved-key")
            );
        }
    }

    #[test]
    fn saving_profiles_locks_the_config_check_through_the_update() {
        struct ConcurrentStore {
            connection: rusqlite::Connection,
            added: lexique_storage::AiProviderConfig,
            blocked: std::cell::Cell<bool>,
        }
        impl CredentialStore for ConcurrentStore {
            fn read(&self, _: &str) -> Result<Option<String>, String> {
                Ok(None)
            }
            fn write(&self, _: &str, _: &str) -> Result<(), String> {
                self.blocked
                    .set(lexique_storage::set_ai_providers(&self.connection, &self.added).is_err());
                Ok(())
            }
            fn clear(&self, _: &str) -> Result<(), String> {
                unreachable!()
            }
        }
        struct TempSqlite(std::path::PathBuf);
        impl Drop for TempSqlite {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
                let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
                let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
            }
        }
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp = TempSqlite(std::env::temp_dir().join(format!(
            "lexique-ai-save-{}-{unique}.sqlite",
            std::process::id()
        )));
        assert!(!temp.0.exists());
        let connection = rusqlite::Connection::open(&temp.0).unwrap();
        seed_two_profiles(&connection);
        let previous = lexique_storage::ai_providers(&connection).unwrap();
        let mut added = previous.clone();
        let mut third = added.profiles[1].clone();
        third.id = "third".into();
        added.profiles.push(third);
        let other = rusqlite::Connection::open(&temp.0).unwrap();
        other.busy_timeout(std::time::Duration::ZERO).unwrap();
        let store = ConcurrentStore {
            connection: other,
            added,
            blocked: std::cell::Cell::new(false),
        };
        update_ai_provider_settings_impl(
            &connection,
            &store,
            Some(&previous),
            Some(&AiProviderKeyReplacement {
                profile_id: "second".into(),
                key: "replacement-key".into(),
            }),
        )
        .unwrap();
        let blocked = store.blocked.get();
        let saved = lexique_storage::ai_providers(&connection).unwrap();
        lexique_storage::set_ai_providers(&store.connection, &store.added).unwrap();
        let after = lexique_storage::ai_providers(&connection).unwrap();
        let added = store.added.clone();
        drop(store);
        connection.close().unwrap();
        drop(temp);
        assert!(
            blocked,
            "a concurrent profile addition must not be silently overwritten"
        );
        assert_eq!(saved, previous);
        assert_eq!(after, added);
    }

    #[test]
    fn saving_profiles_rejects_unknown_replacement_unmigrated_removal_and_db_write_failure() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        seed_two_profiles(&connection);
        let previous = lexique_storage::ai_providers(&connection).unwrap();
        let store = MapStore::with_entries(&[("ai_provider:second", "saved-key")], None);

        let missing_with_config = update_ai_provider_settings_impl(
            &connection,
            &store,
            Some(&previous),
            Some(&AiProviderKeyReplacement {
                profile_id: "ghost".into(),
                key: "orphan-key".into(),
            }),
        );
        assert!(missing_with_config.is_err());
        assert!(store.get("ai_provider:ghost").is_none());

        let missing_without_config = update_ai_provider_settings_impl(
            &connection,
            &store,
            None,
            Some(&AiProviderKeyReplacement {
                profile_id: "ghost".into(),
                key: "orphan-key".into(),
            }),
        );
        assert!(missing_without_config.is_err());
        assert!(store.get("ai_provider:ghost").is_none());

        connection
            .execute(
                "CREATE TRIGGER fail_ai_write BEFORE UPDATE ON app_metadata
                 WHEN NEW.key = 'ai-providers'
                 BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
                [],
            )
            .unwrap();
        let db_failure = update_ai_provider_settings_impl(
            &connection,
            &store,
            Some(&previous),
            Some(&AiProviderKeyReplacement {
                profile_id: "second".into(),
                key: "should-not-write".into(),
            }),
        );
        assert!(db_failure.is_err());
        assert_eq!(
            store.get("ai_provider:second").as_deref(),
            Some("saved-key")
        );

        let legacy_conn = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&legacy_conn).unwrap();
        let mut prefs = lexique_storage::translation_preferences(&legacy_conn, "en").unwrap();
        prefs.openai_compatible.base_url = "https://api.example.com/v1".into();
        prefs.openai_compatible.model = "gpt-4o-mini".into();
        lexique_storage::set_translation_preferences(&legacy_conn, &prefs).unwrap();
        let legacy_store = MapStore::with_entries(&[], None);
        let err = update_ai_provider_settings_impl(
            &legacy_conn,
            &legacy_store,
            Some(&lexique_storage::AiProviderConfig::default()),
            None,
        );
        assert!(
            err.is_err(),
            "saving must not silently drop an unmigrated legacy profile"
        );
    }

    #[test]
    fn saving_profiles_allows_edits_additions_and_key_replacement() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        seed_two_profiles(&connection);
        let store = MapStore::with_entries(&[("ai_provider:second", "saved-key")], None);
        let mut updated = lexique_storage::ai_providers(&connection).unwrap();
        updated.profiles[0].name = "Renamed".into();
        let mut added = updated.profiles[1].clone();
        added.id = "third".into();
        updated.profiles.push(added);
        update_ai_provider_settings_impl(
            &connection,
            &store,
            Some(&updated),
            Some(&AiProviderKeyReplacement {
                profile_id: "third".into(),
                key: "new-key".into(),
            }),
        )
        .unwrap();
        assert_eq!(lexique_storage::ai_providers(&connection).unwrap(), updated);
        assert_eq!(
            store.get("ai_provider:second").as_deref(),
            Some("saved-key")
        );
        assert_eq!(store.get("ai_provider:third").as_deref(), Some("new-key"));
        update_ai_provider_settings_impl(
            &connection,
            &store,
            None,
            Some(&AiProviderKeyReplacement {
                profile_id: "second".into(),
                key: "updated-key".into(),
            }),
        )
        .unwrap();
        assert_eq!(
            store.get("ai_provider:second").as_deref(),
            Some("updated-key")
        );
    }

    #[test]
    fn deleting_missing_profile_clears_orphaned_keys_and_can_retry() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        lexique_storage::set_ai_providers(
            &connection,
            &lexique_storage::AiProviderConfig::default(),
        )
        .unwrap();
        let maintenance = MaintenanceCoordinator::default();
        let mut store = MapStore::with_entries(
            &[
                ("ai_provider:default-openai", "orphaned-primary"),
                ("openai_compatible", "orphaned-legacy"),
            ],
            Some("ai_provider:default-openai"),
        );
        assert!(
            delete_ai_provider_profile_impl(&connection, &store, &maintenance, "default-openai")
                .is_err()
        );
        assert_eq!(
            store.get("ai_provider:default-openai").as_deref(),
            Some("orphaned-primary")
        );
        store.fail_clear_slot = Some("openai_compatible");
        assert!(
            delete_ai_provider_profile_impl(&connection, &store, &maintenance, "default-openai")
                .is_err()
        );
        assert!(store.get("ai_provider:default-openai").is_none());
        assert_eq!(
            store.get("openai_compatible").as_deref(),
            Some("orphaned-legacy")
        );
        store.fail_clear_slot = None;
        for _ in 0..2 {
            let result = delete_ai_provider_profile_impl(
                &connection,
                &store,
                &maintenance,
                "default-openai",
            )
            .unwrap();
            assert!(result.profiles.is_empty());
            assert!(store.get("ai_provider:default-openai").is_none());
            assert!(store.get("openai_compatible").is_none());
        }
    }

    #[test]
    fn delete_profile_preserves_key_when_maintenance_or_sqlite_fails() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        seed_two_profiles(&connection);
        let store = MapStore::with_entries(&[("ai_provider:second", "secret-b")], None);
        let maintenance = MaintenanceCoordinator::default();
        let cancelled = AtomicBool::new(false);

        let guard = maintenance.begin(&cancelled).unwrap();
        let err = delete_ai_provider_profile_impl(&connection, &store, &maintenance, "second")
            .unwrap_err();
        assert!(err.contains("maintenance_busy"));
        assert_eq!(store.get("ai_provider:second").as_deref(), Some("secret-b"));
        assert_eq!(store.clear_calls.load(Ordering::SeqCst), 0);
        drop(guard);

        connection
            .execute_batch(
                "CREATE TRIGGER fail_ai_provider_update
                 BEFORE UPDATE ON app_metadata
                 WHEN NEW.key = 'ai-providers'
                 BEGIN
                     SELECT RAISE(ABORT, 'simulated db write failure');
                 END;",
            )
            .unwrap();
        let err = delete_ai_provider_profile_impl(&connection, &store, &maintenance, "second")
            .unwrap_err();
        assert!(err.contains("simulated db write failure"));
        assert_eq!(store.get("ai_provider:second").as_deref(), Some("secret-b"));
        assert_eq!(store.clear_calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            lexique_storage::ai_providers(&connection)
                .unwrap()
                .profiles
                .len(),
            2
        );
    }

    #[test]
    fn delete_profile_rolls_back_sqlite_and_restores_primary_key_when_clear_fails() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        seed_two_profiles(&connection);
        let maintenance = MaintenanceCoordinator::default();

        // Failing primary slot clear rolls back SQLite transaction.
        let primary_fail = MapStore::with_entries(
            &[("ai_provider:second", "secret-b")],
            Some("ai_provider:second"),
        );
        let err =
            delete_ai_provider_profile_impl(&connection, &primary_fail, &maintenance, "second")
                .unwrap_err();
        assert!(err.contains("Keychain locked"));
        assert_eq!(
            primary_fail.get("ai_provider:second").as_deref(),
            Some("secret-b")
        );
        assert_eq!(
            lexique_storage::ai_providers(&connection)
                .unwrap()
                .profiles
                .len(),
            2
        );

        // Failing legacy slot clear restores primary slot and rolls back SQLite transaction.
        let legacy_fail = MapStore::with_entries(
            &[
                ("ai_provider:default-openai", "primary-secret"),
                ("openai_compatible", "legacy-secret"),
            ],
            Some("openai_compatible"),
        );
        let err = delete_ai_provider_profile_impl(
            &connection,
            &legacy_fail,
            &maintenance,
            "default-openai",
        )
        .unwrap_err();
        assert!(err.contains("Keychain locked"));
        assert_eq!(
            legacy_fail.get("ai_provider:default-openai").as_deref(),
            Some("primary-secret")
        );
        assert_eq!(
            legacy_fail.get("openai_compatible").as_deref(),
            Some("legacy-secret")
        );
        assert_eq!(
            lexique_storage::ai_providers(&connection)
                .unwrap()
                .profiles
                .len(),
            2
        );

        // Successful delete clears both slots and removes only the targeted profile.
        let ok_store = MapStore::with_entries(
            &[
                ("ai_provider:default-openai", "primary-secret"),
                ("openai_compatible", "legacy-secret"),
                ("ai_provider:second", "secret-b"),
            ],
            None,
        );
        let res =
            delete_ai_provider_profile_impl(&connection, &ok_store, &maintenance, "default-openai")
                .unwrap();
        assert_eq!(res.profiles.len(), 1);
        assert_eq!(res.profiles[0].id, "second");
        assert!(ok_store.get("ai_provider:default-openai").is_none());
        assert!(ok_store.get("openai_compatible").is_none());
        assert_eq!(
            ok_store.get("ai_provider:second").as_deref(),
            Some("secret-b")
        );
    }
}
