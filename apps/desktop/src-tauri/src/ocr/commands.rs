use lexique_storage::{OcrEngineId, OcrPreferences};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{maintenance::MaintenanceCoordinator, vocabulary::DatabasePath};

use super::{
    MAX_BYTES, MAX_SIDE, OcrImage, encode,
    manager::{OcrEngineInfo, OcrError, OcrErrorCode, OcrManager, OcrResult},
    preprocess::{PreprocessOptions, preprocess_for_web_worker},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrRecognizeRequest {
    pub request_id: u64,
    pub engine_id: Option<OcrEngineId>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OcrRecognizeResponse {
    Result(OcrResult),
    WebWorkerPayload { request_id: u64, image: OcrImage },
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

    let engine_id = request.engine_id.unwrap_or(preferences.active_engine);
    let token = manager.begin_recognition(request.request_id);

    match engine_id {
        OcrEngineId::WebWorker => {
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

            if token.is_cancelled() || !manager.is_active(request.request_id) {
                return Err(OcrError::cancelled());
            }
            Ok(OcrRecognizeResponse::WebWorkerPayload {
                request_id: request.request_id,
                image: preprocessed,
            })
        }
        OcrEngineId::AppleVision => {
            manager.finish_recognition(request.request_id);
            Err(OcrError::new(
                OcrErrorCode::Unconfigured,
                "Apple Vision engine is not yet enabled in this build",
            ))
        }
        OcrEngineId::OnnxLocal => {
            manager.finish_recognition(request.request_id);
            Err(OcrError::new(
                OcrErrorCode::ModelMissing,
                "Local ONNX OCR engine is not installed",
            ))
        }
        OcrEngineId::TencentCloud => {
            manager.finish_recognition(request.request_id);
            Err(OcrError::new(
                OcrErrorCode::Unconfigured,
                "Tencent Cloud OCR is not configured",
            ))
        }
        OcrEngineId::AiVision => {
            manager.finish_recognition(request.request_id);
            Err(OcrError::new(
                OcrErrorCode::Unconfigured,
                "AI Vision OCR is not configured",
            ))
        }
    }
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
