use std::{sync::Arc, time::Duration};

use image::RgbaImage;
use lexique_storage::{
    AiVisionOcrPreset, OcrEngineId, OcrPreferences, OnnxLanguagePack, OnnxModelTier,
    TencentCloudOcrPreferences,
};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tokio_util::sync::CancellationToken;

use crate::{
    llm::openai_compatible::{OpenAiCompatibleProvider, endpoint},
    maintenance::MaintenanceCoordinator,
    translation_commands::credentials as open_credentials,
    translation_store::{
        CredentialStore, TencentOcrCredentials, clear_tencent_ocr_credentials,
        read_ai_provider_key, read_tencent_ocr_credentials, tencent_ocr_credential_state,
        valid_profile_id, validate_tencent_ocr_credentials, write_tencent_ocr_credentials,
    },
    vocabulary::DatabasePath,
};

use super::{
    MAX_BYTES, MAX_SIDE, OcrImage,
    ai_vision::{
        self, AiVisionOcrProvider, AiVisionTestResult, MAX_IMAGE_SIDE, MAX_JPEG_QUALITY,
        MIN_IMAGE_SIDE, MIN_JPEG_QUALITY, preserves_markdown_layout, test_vision_capability,
    },
    apple_vision, encode,
    manager::{
        OcrEngineInfo, OcrEngineStatus, OcrError, OcrErrorCode, OcrFallbackInfo, OcrManager,
        OcrResult, resolve_offline_fallback,
    },
    model_manager::{
        self, OCR_MODEL_PROGRESS_EVENT, OcrModelDownloads, OcrOnnxItemKind, OcrOnnxStatus,
    },
    onnx_local::{OnnxLocalProvider, OnnxLocalRuntime, SWITCH_UNLOAD_DELAY},
    postprocess::PostprocessOptions,
    preprocess::{PreprocessOptions, preprocess_for_web_worker},
    tencent_cloud::{TencentCloudProvider, TencentTestResult, validate_tencent_preferences},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrRecognizeRequest {
    pub request_id: u64,
    pub engine_id: Option<OcrEngineId>,
    #[serde(default)]
    pub ai_vision_preset: Option<AiVisionOcrPreset>,
    #[serde(default)]
    pub onnx_tier: Option<OnnxModelTier>,
    #[serde(default)]
    pub onnx_language_pack: Option<OnnxLanguagePack>,
}

fn apply_onnx_overrides(
    preferences: &OcrPreferences,
    tier: Option<OnnxModelTier>,
    language_pack: Option<OnnxLanguagePack>,
) -> OcrPreferences {
    let mut effective = preferences.clone();
    if let Some(t) = tier {
        effective.onnx_local.tier = t;
    }
    if let Some(lang) = language_pack {
        effective.onnx_local.language_pack = lang;
    }
    effective
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OcrRecognizeResponse {
    Result(OcrResult),
    WebWorkerPayload {
        request_id: u64,
        image: OcrImage,
        #[serde(skip_serializing_if = "Option::is_none")]
        fallback_from: Option<OcrFallbackInfo>,
    },
}

#[derive(Serialize)]
pub struct TencentCredentialStatus {
    pub state: &'static str,
}

#[derive(Clone, Serialize)]
pub struct OcrStreamEvent {
    pub request_id: u64,
    pub engine_id: OcrEngineId,
    pub delta: String,
    pub truncated: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrTestAiVisionRequest {
    pub profile_id: String,
    #[serde(default)]
    pub model_override: String,
    #[serde(default)]
    pub timeout_seconds: Option<u32>,
}

struct ResolvedAiVisionTarget {
    base_url: String,
    model: String,
    api_key: String,
    host: String,
}

struct RecognitionContext<'a> {
    manager: &'a OcrManager,
    preferences: &'a OcrPreferences,
    request: &'a OcrRecognizeRequest,
    token: &'a CancellationToken,
    image: &'a RgbaImage,
}

impl RecognitionContext<'_> {
    fn ensure_active(&self) -> Result<(), OcrError> {
        if self.token.is_cancelled() || !self.manager.is_active(self.request.request_id) {
            return Err(OcrError::cancelled());
        }
        Ok(())
    }
}

async fn prepare_web_worker_payload(
    context: &RecognitionContext<'_>,
    fallback_from: Option<OcrFallbackInfo>,
) -> Result<OcrRecognizeResponse, OcrError> {
    context.ensure_active()?;
    let options = PreprocessOptions {
        upscale_small_images: context.preferences.web_worker.upscale_small_images,
        auto_invert_dark: context.preferences.web_worker.auto_invert_dark,
        adaptive_threshold: context.preferences.web_worker.adaptive_threshold,
        ..PreprocessOptions::default()
    };
    let image = context.image.clone();
    let preprocessed = tauri::async_runtime::spawn_blocking(move || {
        let processed = preprocess_for_web_worker(&image, &options);
        encode(processed, MAX_SIDE, MAX_BYTES)
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.message))?;

    context.ensure_active()?;
    Ok(OcrRecognizeResponse::WebWorkerPayload {
        request_id: context.request.request_id,
        image: preprocessed,
        fallback_from,
    })
}

async fn try_offline_fallback(
    context: &RecognitionContext<'_>,
    failed_engine: OcrEngineId,
    primary_error: OcrError,
    platform_default: OcrEngineId,
) -> Result<OcrRecognizeResponse, OcrError> {
    context.ensure_active()?;
    if let Some((target, fallback_info)) = resolve_offline_fallback(
        failed_engine,
        primary_error.code,
        context.preferences.auto_fallback_to_local,
        platform_default,
    ) {
        match target {
            OcrEngineId::WebWorker => {
                return prepare_web_worker_payload(context, Some(fallback_info)).await;
            }
            OcrEngineId::AppleVision => {
                let provider = apple_vision::AppleVisionProvider;
                let postprocess_options = PostprocessOptions {
                    merge_line_breaks: context.preferences.merge_line_breaks,
                    ..PostprocessOptions::default()
                };
                let mut result = context
                    .manager
                    .recognize_with_token(
                        &provider,
                        context.request.request_id,
                        context.token.clone(),
                        context.image,
                        context.preferences,
                        postprocess_options,
                    )
                    .await?;
                result.fallback_from = Some(fallback_info);
                return Ok(OcrRecognizeResponse::Result(result));
            }
            _ => {}
        }
    }
    Err(primary_error)
}

fn is_valid_bcp47_tag(tag: &str) -> bool {
    if tag.is_empty() || tag.len() > 64 {
        return false;
    }
    let bytes = tag.as_bytes();
    if !bytes[0].is_ascii_alphabetic() || bytes[bytes.len() - 1] == b'-' {
        return false;
    }
    !tag.contains("--")
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

fn validate_ocr_preferences(preferences: &OcrPreferences) -> Result<(), String> {
    if !matches!(
        preferences.web_worker.languages.as_str(),
        "fra" | "eng" | "fra+eng"
    ) {
        return Err("Invalid Web Worker OCR languages".into());
    }
    if !(1..=120).contains(&preferences.web_worker.idle_timeout_minutes) {
        return Err("Web Worker idle timeout must be between 1 and 120 minutes".into());
    }
    if preferences.apple_vision.recognition_languages.len() > 32 {
        return Err("Apple Vision recognition languages cannot exceed 32 entries".into());
    }
    for tag in &preferences.apple_vision.recognition_languages {
        if !is_valid_bcp47_tag(tag) {
            return Err(format!("Invalid Apple Vision language tag: {tag}"));
        }
    }
    validate_tencent_preferences(&preferences.tencent_cloud).map_err(|error| error.message)?;
    let ai = &preferences.ai_vision;
    if let Some(profile_id) = ai.profile_id.as_deref().filter(|id| !id.is_empty()) {
        valid_profile_id(profile_id)?;
    }
    if ai.model_override.len() > 256 || ai.model_override.chars().any(char::is_control) {
        return Err("Invalid AI vision model override".into());
    }
    if ai.custom_prompt.chars().count() > 4000 {
        return Err("Custom prompt exceeds 4000 characters".into());
    }
    if !(MIN_IMAGE_SIDE..=MAX_IMAGE_SIDE).contains(&ai.max_image_side) {
        return Err("Max image side must be between 256 and 4096".into());
    }
    if !(MIN_JPEG_QUALITY..=MAX_JPEG_QUALITY).contains(&ai.jpeg_quality) {
        return Err("JPEG quality must be between 10 and 100".into());
    }
    if !(1..=180).contains(&ai.timeout_seconds) {
        return Err("AI vision timeout must be between 1 and 180 seconds".into());
    }
    if preferences.onnx_local.threads > 64 {
        return Err("ONNX inference threads must be between 0 and 64".into());
    }
    if !(1..=120).contains(&preferences.onnx_local.idle_timeout_minutes) {
        return Err("ONNX idle timeout must be between 1 and 120 minutes".into());
    }
    if let Some(ver) = preferences.onnx_local.active_runtime_version.as_deref() {
        model_manager::validate_safe_segment(ver, "ONNX runtime version")
            .map_err(|error| error.message)?;
    }
    if preferences.onnx_local.active_pack_versions.len() > 16 {
        return Err("Too many ONNX pack versions".into());
    }
    for (pack_id, ver) in &preferences.onnx_local.active_pack_versions {
        if !model_manager::canonical_packs()
            .iter()
            .any(|(id, _, _)| id == pack_id)
        {
            return Err(format!("Unknown ONNX model pack ID: {pack_id}"));
        }
        model_manager::validate_safe_segment(ver, "ONNX pack version")
            .map_err(|error| error.message)?;
    }
    Ok(())
}

fn resolve_ai_vision_target(
    connection: &rusqlite::Connection,
    store: &dyn CredentialStore,
    maintenance: &MaintenanceCoordinator,
    profile_id: Option<&str>,
    model_override: &str,
) -> Result<ResolvedAiVisionTarget, OcrError> {
    let profile_id = profile_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| {
            OcrError::new(
                OcrErrorCode::Unconfigured,
                "No AI provider profile is bound to AI Vision OCR",
            )
        })?;
    valid_profile_id(profile_id)
        .map_err(|error| OcrError::new(OcrErrorCode::Unconfigured, error))?;
    if model_override.len() > 256 || model_override.chars().any(char::is_control) {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Invalid AI vision model override",
        ));
    }

    let config = crate::ai_provider_commands::load_ai_providers_with_maintenance(
        connection,
        store,
        maintenance,
        false,
    )
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let profile = config
        .profiles
        .into_iter()
        .find(|item| item.id == profile_id)
        .ok_or_else(|| {
            OcrError::new(
                OcrErrorCode::Unconfigured,
                "Selected AI provider profile no longer exists",
            )
        })?;

    let model = if !model_override.trim().is_empty() {
        model_override.trim().to_string()
    } else {
        profile.default_model.trim().to_string()
    };
    let api_key = read_ai_provider_key(store, &profile.id)
        .map_err(|error| OcrError::new(OcrErrorCode::AuthFailed, error))?
        .unwrap_or_default();
    let url = endpoint(&profile.base_url, &model, &api_key).map_err(ai_vision::map_llm_error)?;
    let host = url
        .host_str()
        .ok_or_else(|| OcrError::new(OcrErrorCode::InvalidResponse, "Invalid AI provider URL"))?
        .to_string();

    Ok(ResolvedAiVisionTarget {
        base_url: profile.base_url,
        model,
        api_key,
        host,
    })
}

async fn run_ai_vision(
    app: &tauri::AppHandle,
    path: &DatabasePath,
    maintenance: &MaintenanceCoordinator,
    context: &RecognitionContext<'_>,
) -> Result<OcrResult, OcrError> {
    context.ensure_active()?;
    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let maintenance = maintenance.clone();
    let db_path = DatabasePath(path.0.clone());
    let profile_id = context.preferences.ai_vision.profile_id.clone();
    let model_override = context.preferences.ai_vision.model_override.clone();
    let target = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&db_path)
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
        let store = open_credentials(&db_path)
            .map_err(|error| OcrError::new(OcrErrorCode::AuthFailed, error))?;
        resolve_ai_vision_target(
            &connection,
            store.as_ref(),
            &maintenance,
            profile_id.as_deref(),
            &model_override,
        )
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))??;

    context.ensure_active()?;

    let timeout = Duration::from_secs(u64::from(
        context.preferences.ai_vision.timeout_seconds.clamp(1, 180),
    ));
    let llm = Arc::new(
        OpenAiCompatibleProvider::new(target.base_url, target.api_key).with_timeout(timeout),
    );
    let req_id = context.request.request_id;
    let app_for_stream = app.clone();
    let on_stream = Arc::new(move |delta: &str, truncated: bool| {
        if app_for_stream.state::<OcrManager>().is_active(req_id) {
            let _ = app_for_stream.emit(
                "ocr-stream",
                OcrStreamEvent {
                    request_id: req_id,
                    engine_id: OcrEngineId::AiVision,
                    delta: delta.to_string(),
                    truncated,
                },
            );
        }
    });

    let effective_preset = context
        .request
        .ai_vision_preset
        .unwrap_or(context.preferences.ai_vision.preset);
    let postprocess_options = PostprocessOptions {
        merge_line_breaks: context.preferences.merge_line_breaks
            && !preserves_markdown_layout(effective_preset),
        ..PostprocessOptions::default()
    };
    let provider = AiVisionOcrProvider::new(
        llm,
        target.model,
        context.request.ai_vision_preset,
        Some(on_stream),
    );

    context
        .manager
        .recognize_with_token(
            &provider,
            context.request.request_id,
            context.token.clone(),
            context.image,
            context.preferences,
            postprocess_options,
        )
        .await
}

async fn run_tencent_cloud(
    path: &DatabasePath,
    maintenance: &MaintenanceCoordinator,
    context: &RecognitionContext<'_>,
) -> Result<OcrResult, OcrError> {
    context.ensure_active()?;
    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let cred_path = DatabasePath(path.0.clone());
    let creds = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let store = open_credentials(&cred_path)
            .map_err(|error| OcrError::new(OcrErrorCode::AuthFailed, error))?;
        read_tencent_ocr_credentials(store.as_ref())
            .map_err(|error| {
                OcrError::new(
                    OcrErrorCode::AuthFailed,
                    format!("Tencent Cloud OCR credentials are unreadable: {error}"),
                )
            })?
            .ok_or_else(|| {
                OcrError::new(
                    OcrErrorCode::Unconfigured,
                    "Tencent Cloud OCR credentials are not configured",
                )
            })
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))??;

    context.ensure_active()?;

    let provider = TencentCloudProvider::new(creds);
    context
        .manager
        .recognize_with_token(
            &provider,
            context.request.request_id,
            context.token.clone(),
            context.image,
            context.preferences,
            PostprocessOptions {
                merge_line_breaks: context.preferences.merge_line_breaks,
                ..PostprocessOptions::default()
            },
        )
        .await
}

async fn run_onnx_local(
    path: &DatabasePath,
    onnx_runtime: &Arc<OnnxLocalRuntime>,
    context: &RecognitionContext<'_>,
) -> Result<OcrResult, OcrError> {
    context.ensure_active()?;
    let effective_preferences = apply_onnx_overrides(
        context.preferences,
        context.request.onnx_tier,
        context.request.onnx_language_pack,
    );
    let provider = OnnxLocalProvider::new(path.0.clone(), Arc::clone(onnx_runtime));
    context
        .manager
        .recognize_with_token(
            &provider,
            context.request.request_id,
            context.token.clone(),
            context.image,
            &effective_preferences,
            PostprocessOptions {
                merge_line_breaks: effective_preferences.merge_line_breaks,
                ..PostprocessOptions::default()
            },
        )
        .await
}

fn probe_credential_dependent_engines(
    connection: &rusqlite::Connection,
    credentials_result: Result<Box<dyn CredentialStore>, String>,
    maintenance: &MaintenanceCoordinator,
    preferences: &OcrPreferences,
) -> (&'static str, Option<String>, Result<(), String>) {
    match credentials_result {
        Ok(store) => (
            tencent_ocr_credential_state(store.as_ref()),
            None,
            resolve_ai_vision_target(
                connection,
                store.as_ref(),
                maintenance,
                preferences.ai_vision.profile_id.as_deref(),
                &preferences.ai_vision.model_override,
            )
            .map(|_| ())
            .map_err(|err| err.message),
        ),
        Err(error) => ("unreadable", Some(error.clone()), Err(error)),
    }
}

#[tauri::command]
pub async fn ocr_settings(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    onnx_runtime: State<'_, Arc<OnnxLocalRuntime>>,
    update: Option<OcrPreferences>,
) -> Result<OcrPreferences, String> {
    if let Some(preferences) = &update {
        validate_ocr_preferences(preferences)?;
        if preferences.active_engine != OcrEngineId::OnnxLocal {
            onnx_runtime.schedule_switch_unload(SWITCH_UNLOAD_DELAY);
        }
    }
    let admission = if update.is_some() {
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
        let connection = crate::vocabulary::open(&path)?;
        if let Some(preferences) = update {
            lexique_storage::set_ocr_preferences(&connection, &preferences)
                .map_err(|error| error.to_string())?;
        }
        lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("OCR settings task failed: {error}"))?
}

#[tauri::command]
pub async fn ocr_available_engines(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    manager: State<'_, OcrManager>,
) -> Result<Vec<OcrEngineInfo>, String> {
    let reader = maintenance.admit_reader()?;
    let maintenance = maintenance.inner().clone();
    let db_path = DatabasePath(path.0.clone());
    let (preferences, tencent_state, tencent_error_detail, ai_vision_probe, onnx_disk_ready) =
        tauri::async_runtime::spawn_blocking(move || {
            let _reader = reader;
            let connection = crate::vocabulary::open(&db_path)?;
            let preferences =
                lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())?;
            let (tencent_state, tencent_detail, ai_probe) = probe_credential_dependent_engines(
                &connection,
                open_credentials(&db_path),
                &maintenance,
                &preferences,
            );
            let onnx_ready = model_manager::is_active_onnx_ready_on_disk(&db_path.0, &preferences);
            Ok::<_, String>((
                preferences,
                tencent_state,
                tencent_detail,
                ai_probe,
                onnx_ready,
            ))
        })
        .await
        .map_err(|error| format!("OCR capability probe failed: {error}"))??;

    let mut engines = manager.available_engines_with_tencent(&preferences, tencent_state);
    if let Some(detail) = tencent_error_detail
        && let Some(tencent) = engines
            .iter_mut()
            .find(|item| item.engine_id == OcrEngineId::TencentCloud)
    {
        tencent.reason = Some(format!(
            "Tencent Cloud OCR credentials are unreadable: {detail}"
        ));
    }
    if let Some(ai_engine) = engines
        .iter_mut()
        .find(|item| item.engine_id == OcrEngineId::AiVision)
    {
        match ai_vision_probe {
            Ok(()) => {
                ai_engine.status = OcrEngineStatus::Ready;
                ai_engine.reason = None;
            }
            Err(reason) => {
                ai_engine.status = OcrEngineStatus::NeedConfig;
                ai_engine.reason = Some(reason);
            }
        }
    }
    if let Some(onnx) = engines
        .iter_mut()
        .find(|info| info.engine_id == OcrEngineId::OnnxLocal)
    {
        if onnx_disk_ready {
            onnx.status = OcrEngineStatus::Ready;
            onnx.reason = None;
        } else {
            onnx.status = OcrEngineStatus::NeedDownload;
            onnx.reason = Some("ONNX runtime or selected language pack is not installed".into());
        }
    }
    Ok(engines)
}

#[tauri::command]
pub async fn ocr_tencent_credentials(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    update: Option<TencentOcrCredentials>,
) -> Result<TencentCredentialStatus, String> {
    let validated = match update {
        Some(creds) => Some(validate_tencent_ocr_credentials(&creds)?),
        None => None,
    };
    let admission = if validated.is_some() {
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
        let store = open_credentials(&path)?;
        if let Some(creds) = validated {
            write_tencent_ocr_credentials(store.as_ref(), &creds)?;
        }
        Ok(TencentCredentialStatus {
            state: tencent_ocr_credential_state(store.as_ref()),
        })
    })
    .await
    .map_err(|error| format!("Tencent OCR credential task failed: {error}"))?
}

#[tauri::command]
pub async fn ocr_tencent_clear_credentials(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
) -> Result<TencentCredentialStatus, String> {
    let admission = maintenance.admit()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        let store = open_credentials(&path)?;
        clear_tencent_ocr_credentials(store.as_ref())?;
        Ok(TencentCredentialStatus {
            state: tencent_ocr_credential_state(store.as_ref()),
        })
    })
    .await
    .map_err(|error| format!("Could not clear Tencent OCR credentials: {error}"))?
}

#[tauri::command]
pub async fn ocr_test_tencent_cloud(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    preferences: TencentCloudOcrPreferences,
    credentials: Option<TencentOcrCredentials>,
) -> Result<TencentTestResult, OcrError> {
    validate_tencent_preferences(&preferences)?;
    let validated_override = match credentials {
        Some(creds) => Some(
            validate_tencent_ocr_credentials(&creds)
                .map_err(|error| OcrError::new(OcrErrorCode::AuthFailed, error))?,
        ),
        None => None,
    };

    let resolved = match validated_override {
        Some(creds) => creds,
        None => {
            let reader = maintenance
                .admit_reader()
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
            let path = DatabasePath(path.0.clone());
            tauri::async_runtime::spawn_blocking(move || {
                let _reader = reader;
                let store = open_credentials(&path)
                    .map_err(|error| OcrError::new(OcrErrorCode::AuthFailed, error))?;
                read_tencent_ocr_credentials(store.as_ref())
                    .map_err(|error| {
                        OcrError::new(
                            OcrErrorCode::AuthFailed,
                            format!("Tencent Cloud OCR credentials are unreadable: {error}"),
                        )
                    })?
                    .ok_or_else(|| {
                        OcrError::new(
                            OcrErrorCode::Unconfigured,
                            "Tencent Cloud OCR credentials are not configured",
                        )
                    })
            })
            .await
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))??
        }
    };

    let provider = TencentCloudProvider::new(resolved);
    provider
        .test_connection(&preferences, CancellationToken::new())
        .await
}

#[tauri::command]
pub async fn ocr_recognize(
    app: tauri::AppHandle,
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    manager: State<'_, OcrManager>,
    onnx_runtime: State<'_, Arc<OnnxLocalRuntime>>,
    request: OcrRecognizeRequest,
) -> Result<OcrRecognizeResponse, OcrError> {
    let request_id = request.request_id;
    let token = manager.begin_recognition(request_id);
    let result = ocr_recognize_inner(
        &app,
        path.inner(),
        maintenance.inner(),
        manager.inner(),
        onnx_runtime.inner(),
        request,
        &token,
    )
    .await;
    if !matches!(result, Ok(OcrRecognizeResponse::WebWorkerPayload { .. })) {
        manager.finish_recognition(request_id);
    }
    result
}

async fn ocr_recognize_inner(
    app: &tauri::AppHandle,
    path: &DatabasePath,
    maintenance: &MaintenanceCoordinator,
    manager: &OcrManager,
    onnx_runtime: &Arc<OnnxLocalRuntime>,
    request: OcrRecognizeRequest,
    token: &CancellationToken,
) -> Result<OcrRecognizeResponse, OcrError> {
    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let db_path = DatabasePath(path.0.clone());
    let preferences = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&db_path)?;
        lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;

    if token.is_cancelled() || !manager.is_active(request.request_id) {
        return Err(OcrError::cancelled());
    }

    let (_, image) = manager.cached_screenshot().ok_or_else(|| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            "No cached screenshot available for recognition",
        )
    })?;

    let context = RecognitionContext {
        manager,
        preferences: &preferences,
        request: &request,
        token,
        image: &image,
    };
    let engine_id = request.engine_id.unwrap_or(preferences.active_engine);
    if engine_id != OcrEngineId::OnnxLocal {
        onnx_runtime.schedule_switch_unload(SWITCH_UNLOAD_DELAY);
    }

    let primary_result = match engine_id {
        OcrEngineId::WebWorker => {
            return prepare_web_worker_payload(&context, None).await;
        }
        OcrEngineId::AppleVision => {
            let provider = apple_vision::AppleVisionProvider;
            let postprocess_options = PostprocessOptions {
                merge_line_breaks: preferences.merge_line_breaks,
                ..PostprocessOptions::default()
            };
            return manager
                .recognize_with_token(
                    &provider,
                    request.request_id,
                    token.clone(),
                    &image,
                    &preferences,
                    postprocess_options,
                )
                .await
                .map(OcrRecognizeResponse::Result);
        }
        OcrEngineId::OnnxLocal => run_onnx_local(path, onnx_runtime, &context)
            .await
            .map(OcrRecognizeResponse::Result),
        OcrEngineId::AiVision => run_ai_vision(app, path, maintenance, &context)
            .await
            .map(OcrRecognizeResponse::Result),
        OcrEngineId::TencentCloud => run_tencent_cloud(path, maintenance, &context)
            .await
            .map(OcrRecognizeResponse::Result),
    };

    match primary_result {
        Ok(response) => Ok(response),
        Err(primary_error) => {
            try_offline_fallback(
                &context,
                engine_id,
                primary_error,
                OcrEngineId::platform_default(),
            )
            .await
        }
    }
}

#[tauri::command]
pub async fn ocr_test_ai_vision(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    request: OcrTestAiVisionRequest,
) -> Result<AiVisionTestResult, OcrError> {
    let timeout_seconds = request.timeout_seconds.unwrap_or(30);
    if !(1..=180).contains(&timeout_seconds) {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "AI vision timeout must be between 1 and 180 seconds",
        ));
    }
    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let maintenance = maintenance.inner().clone();
    let db_path = DatabasePath(path.0.clone());
    let target = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&db_path)
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
        let store = open_credentials(&db_path)
            .map_err(|error| OcrError::new(OcrErrorCode::AuthFailed, error))?;
        resolve_ai_vision_target(
            &connection,
            store.as_ref(),
            &maintenance,
            Some(&request.profile_id),
            &request.model_override,
        )
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))??;

    let provider = OpenAiCompatibleProvider::new(target.base_url, target.api_key)
        .with_timeout(Duration::from_secs(u64::from(timeout_seconds)));
    test_vision_capability(&provider, &target.model, target.host).await
}

#[tauri::command]
pub fn ocr_cancel(manager: State<'_, OcrManager>, request_id: Option<u64>) -> Result<(), String> {
    manager.cancel(request_id);
    Ok(())
}

#[tauri::command]
pub fn ocr_clear_cache(manager: State<'_, OcrManager>) -> Result<(), String> {
    manager.clear_cache();
    Ok(())
}

#[tauri::command]
pub async fn ocr_open_screen_recording_settings() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(apple_vision::open_screen_recording_settings)
        .await
        .map_err(|error| format!("Screen Recording settings task failed: {error}"))?
}

#[tauri::command]
pub async fn ocr_onnx_status(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
) -> Result<OcrOnnxStatus, String> {
    let reader = maintenance.admit_reader()?;
    let db = path.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&DatabasePath(db.clone()))?;
        let preferences =
            lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())?;
        model_manager::local_status(&db, &preferences)
    })
    .await
    .map_err(|error| format!("OCR ONNX status task failed: {error}"))?
}

#[tauri::command]
pub async fn ocr_onnx_check_updates(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    downloads: State<'_, OcrModelDownloads>,
) -> Result<OcrOnnxStatus, OcrError> {
    let token = downloads.begin("__manifest__")?;
    let fetch_result = model_manager::fetch_manifest_with_maintenance(
        &path.0,
        &model_manager::default_manifest_urls(),
        Some(maintenance.inner()),
        token,
        false,
    )
    .await;
    downloads.finish("__manifest__");
    fetch_result?;

    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let db = path.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&DatabasePath(db.clone()))
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
        let preferences = lexique_storage::ocr_preferences(&connection)
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?;
        model_manager::local_status(&db, &preferences)
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
}

#[tauri::command]
pub async fn ocr_onnx_download(
    app: tauri::AppHandle,
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    manager: State<'_, OcrManager>,
    downloads: State<'_, OcrModelDownloads>,
    kind: OcrOnnxItemKind,
    id: String,
) -> Result<OcrOnnxStatus, OcrError> {
    let emit_app = app.clone();
    model_manager::download_and_install_with_maintenance(
        &path.0,
        &manager,
        &downloads,
        Some(maintenance.inner()),
        kind,
        &id,
        false,
        &mut |event| {
            let _ = emit_app.emit(OCR_MODEL_PROGRESS_EVENT, &event);
        },
    )
    .await
}

#[tauri::command]
pub fn ocr_onnx_cancel_download(
    downloads: State<'_, OcrModelDownloads>,
    id: Option<String>,
) -> Result<(), String> {
    downloads.cancel(id.as_deref());
    Ok(())
}

#[tauri::command]
pub async fn ocr_onnx_import_zip(
    app: tauri::AppHandle,
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    kind: OcrOnnxItemKind,
    id: String,
) -> Result<OcrOnnxStatus, OcrError> {
    let maintenance = maintenance.inner().clone();
    let db = path.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let selected = app
            .dialog()
            .file()
            .add_filter("OCR Model ZIP", &["zip"])
            .blocking_pick_file();
        let Some(file_path) = selected else {
            let _reader = maintenance
                .admit_reader()
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
            let connection = crate::vocabulary::open(&DatabasePath(db.clone()))
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
            let preferences = lexique_storage::ocr_preferences(&connection)
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?;
            return model_manager::local_status(&db, &preferences)
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error));
        };
        let _admission = maintenance
            .admit()
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
        let zip_path = file_path
            .into_path()
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?;
        let ocr_manager = app.state::<OcrManager>();
        let emit_app = app.clone();
        model_manager::import_local_zip(
            &db,
            &ocr_manager,
            kind,
            &id,
            &zip_path,
            None,
            &mut |event| {
                let _ = emit_app.emit(OCR_MODEL_PROGRESS_EVENT, &event);
            },
        )
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
}

#[tauri::command]
pub async fn ocr_onnx_delete(
    app: tauri::AppHandle,
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    kind: OcrOnnxItemKind,
    id: String,
) -> Result<OcrOnnxStatus, OcrError> {
    let admission = maintenance
        .admit()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let db = path.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        let ocr_manager = app.state::<OcrManager>();
        let downloads = app.state::<OcrModelDownloads>();
        model_manager::delete_item(&db, &ocr_manager, &downloads, kind, &id)
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tencent_credential_status_never_exposes_secret_fields() {
        let payload = serde_json::to_value(TencentCredentialStatus {
            state: "configured",
        })
        .unwrap();
        assert_eq!(payload, serde_json::json!({ "state": "configured" }));
        assert!(payload.get("secret_id").is_none());
        assert!(payload.get("secret_key").is_none());
    }

    #[test]
    fn ocr_recognize_request_accepts_optional_onnx_tier_and_language_overrides() {
        let req: OcrRecognizeRequest = serde_json::from_value(serde_json::json!({
            "request_id": 7,
            "engine_id": "onnx_local",
            "onnx_tier": "server",
            "onnx_language_pack": "ch"
        }))
        .unwrap();
        assert_eq!(req.request_id, 7);
        assert_eq!(req.engine_id, Some(OcrEngineId::OnnxLocal));
        assert_eq!(req.onnx_tier, Some(OnnxModelTier::Server));
        assert_eq!(req.onnx_language_pack, Some(OnnxLanguagePack::Ch));

        let base = OcrPreferences::default();
        let effective = apply_onnx_overrides(&base, req.onnx_tier, req.onnx_language_pack);
        assert_eq!(effective.onnx_local.tier, OnnxModelTier::Server);
        assert_eq!(effective.onnx_local.language_pack, OnnxLanguagePack::Ch);
        // Saved defaults remain unchanged
        assert_eq!(base.onnx_local.tier, OnnxModelTier::Mobile);
        assert_eq!(base.onnx_local.language_pack, OnnxLanguagePack::Latin);
    }

    #[test]
    fn validate_ocr_preferences_rejects_unvalidated_web_worker_apple_vision_and_onnx_fields() {
        let mut prefs = OcrPreferences::default();
        assert!(validate_ocr_preferences(&prefs).is_ok());

        // Web Worker languages & idle timeout
        prefs.web_worker.languages = "fra+deu".into();
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.web_worker.languages = "fra+eng".into();

        prefs.web_worker.idle_timeout_minutes = 0;
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.web_worker.idle_timeout_minutes = 121;
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.web_worker.idle_timeout_minutes = 10;

        // Apple Vision recognition_languages count and BCP-47 tags
        prefs.apple_vision.recognition_languages = vec!["fr-FR".into(), "../bad".into()];
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.apple_vision.recognition_languages = vec!["fr--FR".into()];
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.apple_vision.recognition_languages = vec!["-fr".into()];
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.apple_vision.recognition_languages = (0..33).map(|i| format!("fr-{i}")).collect();
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.apple_vision.recognition_languages = vec!["fr-FR".into(), "zh-Hans".into()];
        assert!(validate_ocr_preferences(&prefs).is_ok());

        // ONNX threads, idle timeout, active_runtime_version, active_pack_versions
        prefs.onnx_local.threads = 65;
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.onnx_local.threads = 4;

        prefs.onnx_local.idle_timeout_minutes = 0;
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.onnx_local.idle_timeout_minutes = 121;
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.onnx_local.idle_timeout_minutes = 10;

        prefs.onnx_local.active_runtime_version = Some("../1.23.2".into());
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.onnx_local.active_runtime_version = Some("1.23.2".into());
        assert!(validate_ocr_preferences(&prefs).is_ok());

        prefs
            .onnx_local
            .active_pack_versions
            .insert("unknown-pack".into(), "1.0.0".into());
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs.onnx_local.active_pack_versions.clear();
        prefs
            .onnx_local
            .active_pack_versions
            .insert("rapidocr-latin-mobile".into(), "../../evil".into());
        assert!(validate_ocr_preferences(&prefs).is_err());
        prefs
            .onnx_local
            .active_pack_versions
            .insert("rapidocr-latin-mobile".into(), "1.0.0".into());
        assert!(validate_ocr_preferences(&prefs).is_ok());
    }

    #[test]
    fn credential_store_open_failure_surfaces_unreadable_instead_of_missing() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let maintenance = MaintenanceCoordinator::default();
        let prefs = OcrPreferences::default();

        let (tencent_state, tencent_detail, ai_probe) = probe_credential_dependent_engines(
            &connection,
            Err("DPAPI credential store locked".into()),
            &maintenance,
            &prefs,
        );
        assert_eq!(tencent_state, "unreadable");
        assert_eq!(
            tencent_detail.as_deref(),
            Some("DPAPI credential store locked")
        );
        assert_eq!(ai_probe.unwrap_err(), "DPAPI credential store locked");
    }

    #[tokio::test]
    async fn offline_fallback_falls_back_to_web_worker_only_when_opt_in_enabled() {
        let manager = OcrManager::default();
        let image = RgbaImage::new(24, 12);

        // Disabled by default: returns ModelMissing directly.
        let default_prefs = OcrPreferences::default();
        let token_1 = manager.begin_recognition(1);
        let err = try_offline_fallback(
            &RecognitionContext {
                manager: &manager,
                preferences: &default_prefs,
                request: &test_request(1),
                token: &token_1,
                image: &image,
            },
            OcrEngineId::OnnxLocal,
            OcrError::new(
                OcrErrorCode::ModelMissing,
                "Local ONNX OCR engine is not installed",
            ),
            OcrEngineId::WebWorker,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::ModelMissing);
        manager.finish_recognition(1);

        // Opt-in enabled: falls back one-way to WebWorker with fallback_from metadata.
        let mut opt_in_prefs = OcrPreferences::default();
        opt_in_prefs.auto_fallback_to_local = true;
        let token_2 = manager.begin_recognition(2);
        let response = try_offline_fallback(
            &RecognitionContext {
                manager: &manager,
                preferences: &opt_in_prefs,
                request: &test_request(2),
                token: &token_2,
                image: &image,
            },
            OcrEngineId::OnnxLocal,
            OcrError::new(
                OcrErrorCode::ModelMissing,
                "Local ONNX OCR engine is not installed",
            ),
            OcrEngineId::WebWorker,
        )
        .await
        .unwrap();
        match response {
            OcrRecognizeResponse::WebWorkerPayload {
                request_id,
                fallback_from,
                ..
            } => {
                assert_eq!(request_id, 2);
                assert_eq!(
                    fallback_from,
                    Some(OcrFallbackInfo {
                        engine_id: OcrEngineId::OnnxLocal,
                        error_code: OcrErrorCode::ModelMissing,
                    })
                );
            }
            OcrRecognizeResponse::Result(_) => panic!("expected WebWorkerPayload fallback"),
        }

        // AppleVision on non-macOS fails with Unconfigured and NEVER falls back.
        #[cfg(not(target_os = "macos"))]
        {
            let provider = apple_vision::AppleVisionProvider;
            let err = manager
                .recognize_with_provider(
                    &provider,
                    3,
                    &image,
                    &opt_in_prefs,
                    PostprocessOptions::default(),
                )
                .await
                .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::Unconfigured);
        }
    }

    #[tokio::test]
    async fn early_cancellation_and_superseding_during_preparation_are_honored() {
        let manager = OcrManager::default();
        let prefs = OcrPreferences::default();
        let image = RgbaImage::new(24, 12);

        // Request 10 registers its token before async preparation, then is cancelled.
        let token_10 = manager.begin_recognition(10);
        assert!(manager.cancel(Some(10)));
        assert!(token_10.is_cancelled());

        let err = prepare_web_worker_payload(
            &RecognitionContext {
                manager: &manager,
                preferences: &prefs,
                request: &test_request(10),
                token: &token_10,
                image: &image,
            },
            None,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::Cancelled);

        // Request 11 registers its token, then request 12 supersedes it during async prep.
        let token_11 = manager.begin_recognition(11);
        let token_12 = manager.begin_recognition(12);
        assert!(token_11.is_cancelled());
        assert!(!token_12.is_cancelled());
        assert!(manager.is_active(12));

        // Request 11 must abort cleanly without interrupting or overwriting request 12.
        let err = prepare_web_worker_payload(
            &RecognitionContext {
                manager: &manager,
                preferences: &prefs,
                request: &test_request(11),
                token: &token_11,
                image: &image,
            },
            None,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::Cancelled);
        manager.finish_recognition(11);
        assert!(manager.is_active(12));
        assert!(!token_12.is_cancelled());

        // Fallback must also honor cancellation and not resurrect a cancelled request.
        let mut opt_in_prefs = OcrPreferences::default();
        opt_in_prefs.auto_fallback_to_local = true;
        let err = try_offline_fallback(
            &RecognitionContext {
                manager: &manager,
                preferences: &opt_in_prefs,
                request: &test_request(11),
                token: &token_11,
                image: &image,
            },
            OcrEngineId::AiVision,
            OcrError::new(OcrErrorCode::NetworkError, "offline"),
            OcrEngineId::WebWorker,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::Cancelled);
        assert!(manager.is_active(12));
    }

    fn test_request(request_id: u64) -> OcrRecognizeRequest {
        OcrRecognizeRequest {
            request_id,
            engine_id: None,
            ai_vision_preset: None,
            onnx_tier: None,
            onnx_language_pack: None,
        }
    }
}
