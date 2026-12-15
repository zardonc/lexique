use image::RgbaImage;
use lexique_storage::{OcrEngineId, OcrPreferences};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{maintenance::MaintenanceCoordinator, vocabulary::DatabasePath};

use super::{
    MAX_BYTES, MAX_SIDE, OcrImage, apple_vision, encode,
    manager::{
        OcrEngineInfo, OcrError, OcrErrorCode, OcrFallbackInfo, OcrManager, OcrResult,
        resolve_offline_fallback,
    },
    postprocess::PostprocessOptions,
    preprocess::{PreprocessOptions, preprocess_for_web_worker},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrRecognizeRequest {
    pub request_id: u64,
    pub engine_id: Option<OcrEngineId>,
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

async fn prepare_web_worker_payload(
    manager: &OcrManager,
    preferences: &OcrPreferences,
    request_id: u64,
    image: RgbaImage,
    fallback_from: Option<OcrFallbackInfo>,
) -> Result<OcrRecognizeResponse, OcrError> {
    let token = manager.begin_recognition(request_id);
    let options = PreprocessOptions {
        upscale_small_images: preferences.web_worker.upscale_small_images,
        auto_invert_dark: preferences.web_worker.auto_invert_dark,
        adaptive_threshold: preferences.web_worker.adaptive_threshold,
        ..PreprocessOptions::default()
    };
    let preprocessed = tauri::async_runtime::spawn_blocking(move || {
        let processed = preprocess_for_web_worker(&image, &options);
        encode(processed, MAX_SIDE, MAX_BYTES)
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.message))?;

    if token.is_cancelled() || !manager.is_active(request_id) {
        return Err(OcrError::cancelled());
    }
    Ok(OcrRecognizeResponse::WebWorkerPayload {
        request_id,
        image: preprocessed,
        fallback_from,
    })
}

async fn recognize_with_manager(
    manager: &OcrManager,
    preferences: &OcrPreferences,
    request_id: u64,
    engine_override: Option<OcrEngineId>,
    image: RgbaImage,
    platform_default: OcrEngineId,
) -> Result<OcrRecognizeResponse, OcrError> {
    let engine_id = engine_override.unwrap_or(preferences.active_engine);
    let postprocess_options = PostprocessOptions {
        merge_line_breaks: preferences.merge_line_breaks,
        ..PostprocessOptions::default()
    };

    let primary_error = match engine_id {
        OcrEngineId::WebWorker => {
            return prepare_web_worker_payload(manager, preferences, request_id, image, None).await;
        }
        OcrEngineId::AppleVision => {
            let provider = apple_vision::AppleVisionProvider;
            let result = manager
                .recognize_with_provider(
                    &provider,
                    request_id,
                    &image,
                    preferences,
                    postprocess_options,
                )
                .await?;
            return Ok(OcrRecognizeResponse::Result(result));
        }
        OcrEngineId::OnnxLocal => OcrError::new(
            OcrErrorCode::ModelMissing,
            "Local ONNX OCR engine is not installed",
        ),
        OcrEngineId::TencentCloud => OcrError::new(
            OcrErrorCode::Unconfigured,
            "Tencent Cloud OCR is not configured",
        ),
        OcrEngineId::AiVision => OcrError::new(
            OcrErrorCode::Unconfigured,
            "AI Vision OCR is not configured",
        ),
    };

    if let Some((target, fallback_info)) = resolve_offline_fallback(
        engine_id,
        primary_error.code,
        preferences.auto_fallback_to_local,
        platform_default,
    ) {
        match target {
            OcrEngineId::WebWorker => {
                return prepare_web_worker_payload(
                    manager,
                    preferences,
                    request_id,
                    image,
                    Some(fallback_info),
                )
                .await;
            }
            OcrEngineId::AppleVision => {
                let provider = apple_vision::AppleVisionProvider;
                let mut result = manager
                    .recognize_with_provider(
                        &provider,
                        request_id,
                        &image,
                        preferences,
                        postprocess_options,
                    )
                    .await?;
                result.fallback_from = Some(fallback_info);
                return Ok(OcrRecognizeResponse::Result(result));
            }
            _ => {}
        }
    }

    manager.finish_recognition(request_id);
    Err(primary_error)
}

#[tauri::command]
pub async fn ocr_settings(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    update: Option<OcrPreferences>,
) -> Result<OcrPreferences, String> {
    let reader = maintenance.admit_reader()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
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
    let path = DatabasePath(path.0.clone());
    let preferences = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&path)?;
        lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("OCR capability probe failed: {error}"))??;
    Ok(manager.available_engines(&preferences))
}

#[tauri::command]
pub async fn ocr_recognize(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    manager: State<'_, OcrManager>,
    request: OcrRecognizeRequest,
) -> Result<OcrRecognizeResponse, OcrError> {
    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let path = DatabasePath(path.0.clone());
    let preferences = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&path)?;
        lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;

    let (_, image) = manager.cached_screenshot().ok_or_else(|| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            "No cached screenshot available for recognition",
        )
    })?;

    recognize_with_manager(
        &manager,
        &preferences,
        request.request_id,
        request.engine_id,
        image,
        OcrEngineId::platform_default(),
    )
    .await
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn recognize_with_manager_falls_back_to_web_worker_only_when_opt_in_enabled() {
        let manager = OcrManager::default();
        let image = RgbaImage::new(24, 12);

        // Disabled by default: returns ModelMissing directly.
        let default_prefs = OcrPreferences::default();
        let err = recognize_with_manager(
            &manager,
            &default_prefs,
            1,
            Some(OcrEngineId::OnnxLocal),
            image.clone(),
            OcrEngineId::WebWorker,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::ModelMissing);

        // Opt-in enabled: falls back one-way to WebWorker with fallback_from metadata.
        let mut opt_in_prefs = OcrPreferences::default();
        opt_in_prefs.auto_fallback_to_local = true;
        let response = recognize_with_manager(
            &manager,
            &opt_in_prefs,
            2,
            Some(OcrEngineId::OnnxLocal),
            image.clone(),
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
            let err = recognize_with_manager(
                &manager,
                &opt_in_prefs,
                3,
                Some(OcrEngineId::AppleVision),
                image,
                OcrEngineId::WebWorker,
            )
            .await
            .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::Unconfigured);
        }
    }
}
