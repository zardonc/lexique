use lexique_storage::{OcrEngineId, OcrPreferences};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::{maintenance::MaintenanceCoordinator, vocabulary::DatabasePath};

use super::{
    MAX_BYTES, MAX_SIDE, OcrImage, encode,
    manager::{OcrEngineInfo, OcrEngineStatus, OcrError, OcrErrorCode, OcrManager, OcrResult},
    model_manager::{
        self, OCR_MODEL_PROGRESS_EVENT, OcrModelDownloads, OcrOnnxItemKind, OcrOnnxStatus,
    },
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
    let db = path.0.clone();
    let db_for_probe = db.clone();
    let (preferences, onnx_disk_ready) = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&DatabasePath(db))?;
        let prefs =
            lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())?;
        let ready = model_manager::is_active_onnx_ready_on_disk(&db_for_probe, &prefs);
        Ok::<_, String>((prefs, ready))
    })
    .await
    .map_err(|error| format!("OCR capability probe failed: {error}"))??;
    let mut engines = manager.available_engines(&preferences);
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
    let _reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let token = downloads.begin("__manifest__")?;
    let fetch_result = model_manager::fetch_manifest(
        &path.0,
        &model_manager::default_manifest_urls(),
        token,
        false,
    )
    .await;
    downloads.finish("__manifest__");
    fetch_result?;

    let db = path.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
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
    let _reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let emit_app = app.clone();
    model_manager::download_and_install(
        &path.0,
        &manager,
        &downloads,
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
    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let db = path.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let selected = app
            .dialog()
            .file()
            .add_filter("OCR Model ZIP", &["zip"])
            .blocking_pick_file();
        let Some(file_path) = selected else {
            let connection = crate::vocabulary::open(&DatabasePath(db.clone()))
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
            let preferences = lexique_storage::ocr_preferences(&connection)
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?;
            return model_manager::local_status(&db, &preferences)
                .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error));
        };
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
    let reader = maintenance
        .admit_reader()
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error))?;
    let db = path.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let ocr_manager = app.state::<OcrManager>();
        let downloads = app.state::<OcrModelDownloads>();
        model_manager::delete_item(&db, &ocr_manager, &downloads, kind, &id)
    })
    .await
    .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?
}
