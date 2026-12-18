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

#[derive(Serialize)]
pub(crate) struct AiProviderProfileView {
    pub id: String,
    pub name: String,
    pub protocol: lexique_storage::AiProviderProtocol,
    pub base_url: String,
    pub default_model: String,
    pub api_key_state: &'static str,
}

#[derive(Serialize)]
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
        if let Some(replacement) = replacement {
            let slot = ai_provider_slot(&replacement.profile_id)?;
            store.write(&slot, &replacement.key)?;
        }
        let loaded = if let Some(config) = config {
            lexique_storage::set_ai_providers(&connection, &config)
                .map_err(|error| error.to_string())?;
            config
        } else {
            load_ai_providers_with_maintenance(
                &connection,
                store.as_ref(),
                &maintenance,
                has_write_admission,
            )?
        };
        let profiles = loaded
            .profiles
            .into_iter()
            .map(|profile| {
                let api_key_state = ai_provider_key_state(store.as_ref(), &profile.id);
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
        Ok(AiProviderSettingsResponse { profiles })
    })
    .await
    .map_err(|error| format!("Could not access AI provider settings: {error}"))?
}

#[tauri::command]
pub(crate) async fn ai_provider_clear_key(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    profile_id: String,
) -> Result<(), String> {
    let slot = ai_provider_slot(&profile_id)?;
    let admission = maintenance.admit()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        let store = credentials(&path)?;
        store.clear(&slot)?;
        if profile_id == lexique_storage::DEFAULT_MIGRATED_PROFILE_ID {
            store.clear("openai_compatible")?;
        }
        Ok(())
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
}
