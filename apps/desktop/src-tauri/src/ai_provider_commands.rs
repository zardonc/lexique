use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{
    llm::{
        CancellationToken, LlmMessage, LlmProvider, LlmRequest, LlmResponseFormat,
        openai_compatible::OpenAiCompatibleProvider,
    },
    translation_commands::{ConnectionResult, credentials},
    translation_store::{
        ai_provider_key_state, ai_provider_slot, read_ai_provider_key, valid_profile_id,
    },
    vocabulary::{DatabasePath, open},
};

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
            let has_legacy_key = matches!(store.read("openai_compatible"), Ok(Some(_)));
            lexique_storage::ai_providers_with_migration(&connection, has_legacy_key)
                .map_err(|error| error.to_string())?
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
            let _ = store.clear("openai_compatible");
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
