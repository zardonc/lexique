use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{Emitter, State};

use crate::{
    translation_store::{CredentialStore, valid_translation_slot as valid_slot},
    vocabulary::{DatabasePath, open},
};

#[derive(Serialize)]
struct CredentialStates {
    deepl: &'static str,
    openai_compatible: &'static str,
}

#[derive(Serialize)]
pub(crate) struct TranslationSettings {
    preferences: lexique_storage::TranslationPreferences,
    keys: CredentialStates,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReplacementKey {
    provider: String,
    key: String,
}

#[cfg(windows)]
pub(crate) fn credentials(path: &DatabasePath) -> Result<Box<dyn CredentialStore>, String> {
    Ok(Box::new(
        crate::translation_credentials::WindowsCredentials::new(&path.0)?,
    ))
}

#[cfg(target_os = "macos")]
pub(crate) fn credentials(_: &DatabasePath) -> Result<Box<dyn CredentialStore>, String> {
    Ok(Box::new(
        crate::translation_credentials_macos::MacCredentials::new()?,
    ))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn credentials(_: &DatabasePath) -> Result<Box<dyn CredentialStore>, String> {
    Err("Credential storage is not available on this platform".into())
}

fn state(store: &dyn CredentialStore, slot: &str) -> &'static str {
    match store.read(slot) {
        Ok(Some(_)) => "configured",
        Ok(None) => "missing",
        Err(_) => "unreadable",
    }
}

fn resolve_openai_target(
    connection: &rusqlite::Connection,
    store: &dyn CredentialStore,
    maintenance: &crate::maintenance::MaintenanceCoordinator,
    openai: &lexique_storage::OpenaiCompatiblePreferences,
) -> Result<(String, String, String), String> {
    if let Some(profile_id) = openai.profile_id.as_deref().filter(|id| !id.is_empty()) {
        crate::translation_store::valid_profile_id(profile_id)?;
        let config = crate::ai_provider_commands::load_ai_providers_with_maintenance(
            connection,
            store,
            maintenance,
            false,
        )
        .map_err(|error| format!("Could not read AI provider profiles: {error}"))?;
        let profile = config
            .profiles
            .into_iter()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| "unconfigured".to_string())?;
        let model = if !openai.model_override.trim().is_empty() {
            openai.model_override.clone()
        } else {
            profile.default_model
        };
        let key = crate::translation_store::read_ai_provider_key(store, &profile.id)
            .map_err(|error| format!("credential_unreadable: {error}"))?
            .unwrap_or_default();
        return Ok((profile.base_url, model, key));
    }
    let key = store
        .read("openai_compatible")
        .map_err(|error| format!("credential_unreadable: {error}"))?
        .unwrap_or_default();
    Ok((openai.base_url.clone(), openai.model.clone(), key))
}

fn read_or_update_translation_settings(
    connection: &rusqlite::Connection,
    store: &dyn CredentialStore,
    maintenance: &crate::maintenance::MaintenanceCoordinator,
    locale: &str,
    preferences: Option<lexique_storage::TranslationPreferences>,
    replacement: Option<ReplacementKey>,
    has_write_admission: bool,
) -> Result<TranslationSettings, String> {
    if let Some(replacement) = replacement {
        store.write(&replacement.provider, &replacement.key)?;
    }
    if let Some(preferences) = preferences {
        lexique_storage::set_translation_preferences(connection, &preferences)
            .map_err(|error| error.to_string())?;
    } else {
        // Ensure any legacy OpenAI-compatible translation config is migrated into `ai-providers`
        // BEFORE reading `translation_preferences`, so first-time Settings visits see the bound `profile_id`.
        match crate::ai_provider_commands::load_ai_providers_with_maintenance(
            connection,
            store,
            maintenance,
            has_write_admission,
        ) {
            Ok(_) => {}
            // TranslationSettings reports per-slot credential states (`unreadable`) directly
            // so damaged-store recovery controls remain reachable.
            Err(error) if error.starts_with("credential_unreadable:") => {}
            Err(error) => return Err(error),
        }
    }
    let preferences = lexique_storage::translation_preferences(connection, locale)
        .map_err(|error| error.to_string())?;
    let openai_key_state = match preferences.openai_compatible.profile_id.as_deref() {
        Some(id) if !id.is_empty() => crate::translation_store::ai_provider_key_state(store, id),
        _ => state(store, "openai_compatible"),
    };
    Ok(TranslationSettings {
        preferences,
        keys: CredentialStates {
            deepl: state(store, "deepl"),
            openai_compatible: openai_key_state,
        },
    })
}

fn valid_operation_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
}

#[tauri::command]
pub(crate) async fn translation_settings(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    locale: String,
    preferences: Option<lexique_storage::TranslationPreferences>,
    replacement: Option<ReplacementKey>,
) -> Result<TranslationSettings, String> {
    if !matches!(locale.as_str(), "zh" | "en" | "fr") {
        return Err("Invalid locale".into());
    }
    if let Some(preferences) = &preferences {
        let config = &preferences.openai_compatible;
        if config.model.len() > 256 || config.model.chars().any(char::is_control) {
            return Err("invalid_request".into());
        }
        if config.model_override.len() > 256 || config.model_override.chars().any(char::is_control)
        {
            return Err("invalid_request".into());
        }
        if let Some(profile_id) = config.profile_id.as_deref().filter(|id| !id.is_empty()) {
            crate::translation_store::valid_profile_id(profile_id)?;
        }
        if config.base_url.len() > 512 || config.base_url.chars().any(char::is_control) {
            return Err("invalid_request".into());
        }
        if !config.base_url.trim().is_empty() {
            let model = if config.model.trim().is_empty() {
                "placeholder"
            } else {
                &config.model
            };
            crate::translation_openai::endpoint(&config.base_url, model, "placeholder")?;
        }
    }
    if let Some(replacement) = &replacement {
        valid_slot(&replacement.provider)?;
        if replacement.key.is_empty()
            || replacement.key.len() > 4096
            || replacement.key.chars().any(char::is_control)
        {
            return Err("Invalid credential".into());
        }
    }
    let admission = if preferences.is_some() || replacement.is_some() {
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
        read_or_update_translation_settings(
            &connection,
            store.as_ref(),
            &maintenance,
            &locale,
            preferences,
            replacement,
            has_write_admission,
        )
    })
    .await
    .map_err(|error| format!("Could not access translation settings: {error}"))?
}

#[tauri::command]
pub(crate) async fn translation_clear_key(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    provider: String,
) -> Result<(), String> {
    valid_slot(&provider)?;
    let admission = maintenance.admit()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        credentials(&path)?.clear(&provider)
    })
    .await
    .map_err(|error| format!("Could not clear credential: {error}"))?
}

#[derive(Default)]
struct OperationState {
    current: Option<(u64, String, tokio::task::AbortHandle)>,
    cancelled: VecDeque<String>,
}

#[derive(Default)]
pub(crate) struct TranslationOperation(Mutex<OperationState>, AtomicU64);

#[tauri::command]
pub(crate) async fn translation_execute(
    app: tauri::AppHandle,
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    operation: State<'_, TranslationOperation>,
    id: String,
    text: String,
    locale: String,
) -> Result<crate::translation_deepl::TranslationResult, String> {
    if !valid_operation_id(&id)
        || !crate::translation_deepl::valid_text(&text)
        || !matches!(locale.as_str(), "zh" | "en" | "fr")
    {
        return Err("invalid_request".into());
    }
    let (task, generation) = {
        let mut current = operation
            .0
            .lock()
            .map_err(|_| "Translation operation unavailable")?;
        if let Some(index) = current.cancelled.iter().position(|value| value == &id) {
            current.cancelled.remove(index);
            return Err("cancelled".into());
        }
        if let Some((_, _, previous)) = current.current.take() {
            previous.abort();
        }
        let reader = maintenance.admit_reader()?;
        let maintenance = maintenance.inner().clone();
        let path = DatabasePath(path.0.clone());
        let event_id = id.clone();
        let task = tokio::spawn(async move {
            let (preferences, key, openai_base, openai_model) =
                tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
                    let _reader = reader;
                    let connection = open(&path)?;
                    let preferences =
                        lexique_storage::translation_preferences(&connection, &locale).map_err(
                            |error| format!("Could not read translation preferences: {error}"),
                        )?;

                    let (key, openai_base, openai_model) = match preferences.active_provider {
                        lexique_storage::TranslationProvider::Disabled => {
                            return Err("unconfigured".into());
                        }
                        lexique_storage::TranslationProvider::Google
                        | lexique_storage::TranslationProvider::Microsoft => {
                            (String::new(), String::new(), String::new())
                        }
                        lexique_storage::TranslationProvider::Deepl => (
                            credentials(&path)?
                                .read("deepl")
                                .map_err(|error| format!("credential_unreadable: {error}"))?
                                .ok_or("credential_missing")?,
                            String::new(),
                            String::new(),
                        ),
                        lexique_storage::TranslationProvider::OpenaiCompatible => {
                            let store = credentials(&path)?;
                            let (base, model, key) = resolve_openai_target(
                                &connection,
                                store.as_ref(),
                                &maintenance,
                                &preferences.openai_compatible,
                            )?;
                            (key, base, model)
                        }
                    };
                    Ok((preferences, key, openai_base, openai_model))
                })
                .await
                .map_err(|error| format!("Could not load translation settings: {error}"))??;
            let source = match preferences.source_language {
                lexique_storage::TranslationSource::Auto => "auto",
                lexique_storage::TranslationSource::Fr => "fr",
                lexique_storage::TranslationSource::ZhCn => "zh-CN",
                lexique_storage::TranslationSource::En => "en",
            };
            let target = match preferences.target_language {
                lexique_storage::TranslationLanguage::Fr => "fr",
                lexique_storage::TranslationLanguage::ZhCn => "zh-CN",
                lexique_storage::TranslationLanguage::En => "en",
            };
            let _ = app.emit(
                "translation-progress",
                serde_json::json!({"id": event_id, "kind": "started"}),
            );
            let result = match preferences.active_provider {
                lexique_storage::TranslationProvider::Deepl => crate::translation_deepl::translate_deepl(&preferences.deepl.tier, &key, &text, source, target).await,
                lexique_storage::TranslationProvider::OpenaiCompatible => crate::translation_openai::translate(
                    &openai_base, &openai_model, &key, &text, source, target,
                    |delta, source, target| { let _ = app.emit("translation-progress", serde_json::json!({"id": event_id, "kind": "delta", "text": delta, "source": source, "target": target})); },
                ).await,
                lexique_storage::TranslationProvider::Google => crate::translation_google::translate(&text, source, target, |delta, source, target| { let _ = app.emit("translation-progress", serde_json::json!({"id": event_id, "kind": "delta", "text": delta, "source": source, "target": target})); }).await,
            lexique_storage::TranslationProvider::Microsoft => crate::translation_microsoft::translate(&text, source, target, |delta, source, target| { let _ = app.emit("translation-progress", serde_json::json!({"id": event_id, "kind": "delta", "text": delta, "source": source, "target": target})); }).await,
            lexique_storage::TranslationProvider::Disabled => Err("unconfigured"),
            };
            let kind = if result.is_ok() {
                "completed"
            } else {
                "failed"
            };
            let _ = app.emit(
                "translation-progress",
                serde_json::json!({"id": event_id, "kind": kind}),
            );
            result.map_err(str::to_string)
        });
        let generation = operation.1.fetch_add(1, Ordering::Relaxed);
        current.current = Some((generation, id.clone(), task.abort_handle()));
        (task, generation)
    };
    let result = task.await;
    let mut current = operation
        .0
        .lock()
        .map_err(|_| "Translation operation unavailable")?;
    let active = current
        .current
        .as_ref()
        .is_some_and(|(current_id, _, _)| *current_id == generation);
    if active {
        current.current.take();
    }
    if !active {
        return Err("cancelled".into());
    }
    result.map_err(|error| {
        if error.is_cancelled() {
            "cancelled".to_string()
        } else {
            format!("Translation task failed: {error}")
        }
    })?
}

#[tauri::command]
pub(crate) fn translation_cancel(
    operation: State<'_, TranslationOperation>,
    id: String,
) -> Result<(), String> {
    let mut current = operation
        .0
        .lock()
        .map_err(|_| "Could not cancel translation")?;
    if !valid_operation_id(&id) {
        return Err("invalid_request".into());
    }
    if current
        .current
        .as_ref()
        .is_some_and(|(_, current_id, _)| current_id == &id)
    {
        if let Some((_, _, task)) = current.current.take() {
            task.abort();
        }
    } else if !current.cancelled.contains(&id) {
        // shortcut: retains 128 pending cancellations, increase if the UI permits more concurrent requests.
        if current.cancelled.len() == 128 {
            current.cancelled.pop_front();
        }
        current.cancelled.push_back(id);
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn translation_test_connection(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    preferences: lexique_storage::TranslationPreferences,
    replacement: Option<ReplacementKey>,
) -> Result<ConnectionResult, String> {
    if preferences.openai_compatible.model.len() > 256
        || preferences
            .openai_compatible
            .model
            .chars()
            .any(char::is_control)
        || preferences.openai_compatible.base_url.len() > 512
        || preferences
            .openai_compatible
            .base_url
            .chars()
            .any(char::is_control)
        || replacement.as_ref().is_some_and(|value| {
            value.key.is_empty()
                || value.key.len() > 4096
                || value.key.chars().any(char::is_control)
        })
    {
        return Err("invalid_request".into());
    }
    let slot = match preferences.active_provider {
        lexique_storage::TranslationProvider::Deepl => "deepl",
        lexique_storage::TranslationProvider::OpenaiCompatible => "openai_compatible",
        lexique_storage::TranslationProvider::Google
        | lexique_storage::TranslationProvider::Microsoft => "",
        lexique_storage::TranslationProvider::Disabled => return Err("unconfigured".into()),
    };
    if replacement
        .as_ref()
        .is_some_and(|value| slot.is_empty() || value.provider != slot)
    {
        return Err("invalid_request".into());
    }
    let reader = maintenance.admit_reader()?;
    let maintenance = maintenance.inner().clone();
    let path = DatabasePath(path.0.clone());
    let openai_prefs = lexique_storage::OpenaiCompatiblePreferences {
        base_url: preferences.openai_compatible.base_url.clone(),
        model: preferences.openai_compatible.model.clone(),
        profile_id: preferences.openai_compatible.profile_id.clone(),
        model_override: preferences.openai_compatible.model_override.clone(),
    };
    let is_openai = matches!(
        preferences.active_provider,
        lexique_storage::TranslationProvider::OpenaiCompatible
    );
    let (key, openai_base, openai_model) = tauri::async_runtime::spawn_blocking(
        move || -> Result<(String, String, String), String> {
            let _reader = reader;
            if slot.is_empty() {
                return Ok((String::new(), String::new(), String::new()));
            }
            if is_openai {
                let connection = open(&path)?;
                let store = credentials(&path)?;
                let (base, model, stored_key) = resolve_openai_target(
                    &connection,
                    store.as_ref(),
                    &maintenance,
                    &openai_prefs,
                )?;
                let key = match replacement {
                    Some(value) if value.provider == slot && !value.key.is_empty() => value.key,
                    Some(_) => return Err("invalid_request".into()),
                    None => stored_key,
                };
                return Ok((key, base, model));
            }
            let key = match replacement {
                Some(value) if value.provider == slot && !value.key.is_empty() => value.key,
                Some(_) => return Err("invalid_request".into()),
                None => credentials(&path)?
                    .read(slot)
                    .map_err(|error| format!("credential_unreadable: {error}"))?
                    .unwrap_or_default(),
            };
            Ok((key, String::new(), String::new()))
        },
    )
    .await
    .map_err(|error| format!("Could not read translation credential: {error}"))??;
    let host = match preferences.active_provider {
        lexique_storage::TranslationProvider::Deepl => {
            if matches!(preferences.deepl.tier, lexique_storage::DeeplTier::Free) {
                "api-free.deepl.com"
            } else {
                "api.deepl.com"
            }
            .to_string()
        }
        lexique_storage::TranslationProvider::OpenaiCompatible => {
            crate::translation_openai::endpoint(&openai_base, &openai_model, &key)?
                .host_str()
                .ok_or("invalid_request")?
                .to_string()
        }
        lexique_storage::TranslationProvider::Google => crate::translation_google::HOST.to_string(),
        lexique_storage::TranslationProvider::Microsoft => {
            crate::translation_microsoft::HOST.to_string()
        }
        lexique_storage::TranslationProvider::Disabled => return Err("unconfigured".into()),
    };
    let started = std::time::Instant::now();
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        match preferences.active_provider {
            lexique_storage::TranslationProvider::Deepl if key.is_empty() => {
                Err("credential_missing")
            }
            lexique_storage::TranslationProvider::Deepl => {
                crate::translation_deepl::translate_deepl(
                    &preferences.deepl.tier,
                    &key,
                    "Bonjour",
                    "fr",
                    "zh-CN",
                )
                .await
            }
            lexique_storage::TranslationProvider::OpenaiCompatible => {
                crate::translation_openai::translate(
                    &openai_base,
                    &openai_model,
                    &key,
                    "Bonjour",
                    "fr",
                    "zh-CN",
                    |_, _, _| {},
                )
                .await
            }
            lexique_storage::TranslationProvider::Microsoft => {
                crate::translation_microsoft::translate("Bonjour", "fr", "zh-CN", |_, _, _| {})
                    .await
            }
            lexique_storage::TranslationProvider::Google => {
                crate::translation_google::translate("Bonjour", "fr", "zh-CN", |_, _, _| {}).await
            }
            lexique_storage::TranslationProvider::Disabled => Err("unconfigured"),
        }
    })
    .await
    .map_err(|_| "network_or_timeout")?
    .map_err(str::to_string)?;
    Ok(ConnectionResult {
        host,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

#[derive(Serialize)]
pub(crate) struct ConnectionResult {
    pub host: String,
    pub elapsed_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_ids_reject_control_characters_and_excessive_length() {
        assert!(valid_operation_id("request-123"));
        assert!(!valid_operation_id(""));
        assert!(!valid_operation_id("request\nother"));
        assert!(!valid_operation_id(&"x".repeat(129)));
    }

    struct Fixture;
    impl CredentialStore for Fixture {
        fn read(&self, slot: &str) -> Result<Option<String>, String> {
            match slot {
                "deepl" => Ok(Some("secret-that-must-not-be-returned".into())),
                "openai_compatible" => Err("unreadable".into()),
                _ => Ok(None),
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
    fn settings_response_exposes_only_credential_states() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let result = TranslationSettings {
            preferences: lexique_storage::translation_preferences(&connection, "zh").unwrap(),
            keys: CredentialStates {
                deepl: state(&Fixture, "deepl"),
                openai_compatible: state(&Fixture, "openai_compatible"),
            },
        };
        let json = serde_json::to_value(result).unwrap();
        assert_eq!(json["keys"]["deepl"], "configured");
        assert_eq!(json["keys"]["openai_compatible"], "unreadable");
        assert!(
            !json
                .to_string()
                .contains("secret-that-must-not-be-returned")
        );
        assert_eq!(state(&Fixture, "missing"), "missing");
    }

    #[test]
    fn first_translation_settings_read_migrates_legacy_openai_and_returns_bound_profile_id() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let legacy: lexique_storage::TranslationPreferences =
            serde_json::from_value(serde_json::json!({
                "active_provider": "openai_compatible",
                "source_language": "fr",
                "target_language": "zh-CN",
                "deepl": { "tier": "free" },
                "openai_compatible": {
                    "base_url": "https://legacy.example/v1",
                    "model": "gpt-4o-mini"
                }
            }))
            .unwrap();
        lexique_storage::set_translation_preferences(&connection, &legacy).unwrap();

        let maintenance = crate::maintenance::MaintenanceCoordinator::default();
        let response = read_or_update_translation_settings(
            &connection,
            &Fixture,
            &maintenance,
            "zh",
            None,
            None,
            false,
        )
        .unwrap();

        assert_eq!(
            response.preferences.openai_compatible.profile_id.as_deref(),
            Some(lexique_storage::DEFAULT_MIGRATED_PROFILE_ID)
        );
        let migrated = lexique_storage::ai_providers(&connection).unwrap();
        assert_eq!(migrated.profiles.len(), 1);
        assert_eq!(
            migrated.profiles[0].id,
            lexique_storage::DEFAULT_MIGRATED_PROFILE_ID
        );
        assert_eq!(migrated.profiles[0].base_url, "https://legacy.example/v1");
        assert_eq!(migrated.profiles[0].default_model, "gpt-4o-mini");
    }

    #[test]
    fn translation_settings_surfaces_unreadable_legacy_key_state_without_blocking_recovery() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let maintenance = crate::maintenance::MaintenanceCoordinator::default();

        let response = read_or_update_translation_settings(
            &connection,
            &Fixture,
            &maintenance,
            "zh",
            None,
            None,
            false,
        )
        .unwrap();
        assert_eq!(response.keys.deepl, "configured");
        assert_eq!(response.keys.openai_compatible, "unreadable");
        assert!(
            lexique_storage::ai_providers(&connection)
                .unwrap()
                .profiles
                .is_empty()
        );
    }

    #[test]
    fn translation_settings_reads_the_bound_profile_credential_state() {
        struct ProfileStore;
        impl CredentialStore for ProfileStore {
            fn read(&self, slot: &str) -> Result<Option<String>, String> {
                match slot {
                    "ai_provider:configured" => Ok(Some("profile-secret".into())),
                    "ai_provider:unreadable" => Err("locked".into()),
                    "openai_compatible" => Ok(Some("legacy-secret".into())),
                    _ => Ok(None),
                }
            }
            fn write(&self, _: &str, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn clear(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
        }
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let maintenance = crate::maintenance::MaintenanceCoordinator::default();
        for id in ["configured", "missing", "unreadable"] {
            let mut preferences =
                lexique_storage::translation_preferences(&connection, "zh").unwrap();
            preferences.openai_compatible.profile_id = Some(id.into());
            let response = read_or_update_translation_settings(
                &connection,
                &ProfileStore,
                &maintenance,
                "zh",
                Some(preferences),
                None,
                false,
            )
            .unwrap();
            assert_eq!(response.keys.openai_compatible, id);
            assert!(
                !serde_json::to_string(&response)
                    .unwrap()
                    .contains("-secret")
            );
        }
    }
}
