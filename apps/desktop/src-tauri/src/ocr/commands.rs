use lexique_storage::{OcrEngineId, OcrPreferences, TencentCloudOcrPreferences};
use serde::{Deserialize, Serialize};
use tauri::State;
use tokio_util::sync::CancellationToken;

use crate::{
    maintenance::MaintenanceCoordinator,
    translation_commands::credentials as open_credentials,
    translation_store::{
        TencentOcrCredentials, clear_tencent_ocr_credentials, read_tencent_ocr_credentials,
        tencent_ocr_credential_state, validate_tencent_ocr_credentials,
        write_tencent_ocr_credentials,
    },
    vocabulary::DatabasePath,
};

use super::{
    MAX_BYTES, MAX_SIDE, OcrImage, encode,
    manager::{OcrEngineInfo, OcrError, OcrErrorCode, OcrManager, OcrResult},
    postprocess::PostprocessOptions,
    preprocess::{PreprocessOptions, preprocess_for_web_worker},
    tencent_cloud::{TencentCloudProvider, TencentTestResult, validate_tencent_preferences},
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

#[derive(Serialize)]
pub struct TencentCredentialStatus {
    pub state: &'static str,
}

#[tauri::command]
pub async fn ocr_settings(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    update: Option<OcrPreferences>,
) -> Result<OcrPreferences, String> {
    if let Some(preferences) = &update {
        validate_tencent_preferences(&preferences.tencent_cloud).map_err(|error| error.message)?;
    }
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
    let (preferences, tencent_state) = tauri::async_runtime::spawn_blocking(move || {
        let _reader = reader;
        let connection = crate::vocabulary::open(&path)?;
        let preferences =
            lexique_storage::ocr_preferences(&connection).map_err(|error| error.to_string())?;
        let tencent_state = match open_credentials(&path) {
            Ok(store) => tencent_ocr_credential_state(store.as_ref()),
            Err(_) => "missing",
        };
        Ok::<_, String>((preferences, tencent_state))
    })
    .await
    .map_err(|error| format!("OCR capability probe failed: {error}"))??;
    Ok(manager.available_engines_with_tencent(&preferences, tencent_state))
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
    path: State<'_, DatabasePath>,
    maintenance: State<'_, MaintenanceCoordinator>,
    manager: State<'_, OcrManager>,
    request: OcrRecognizeRequest,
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

    let (_, image) = manager.cached_screenshot().ok_or_else(|| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            "No cached screenshot available for recognition",
        )
    })?;

    let engine_id = request.engine_id.unwrap_or(preferences.active_engine);

    match engine_id {
        OcrEngineId::WebWorker => {
            let token = manager.begin_recognition(request.request_id);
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
        OcrEngineId::AppleVision => Err(OcrError::new(
            OcrErrorCode::Unconfigured,
            "Apple Vision engine is not yet enabled in this build",
        )),
        OcrEngineId::OnnxLocal => Err(OcrError::new(
            OcrErrorCode::ModelMissing,
            "Local ONNX OCR engine is not installed",
        )),
        OcrEngineId::TencentCloud => {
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

            let provider = TencentCloudProvider::new(creds);
            let result = manager
                .recognize_with_provider(
                    &provider,
                    request.request_id,
                    &image,
                    &preferences,
                    PostprocessOptions {
                        merge_line_breaks: preferences.merge_line_breaks,
                        ..PostprocessOptions::default()
                    },
                )
                .await?;
            Ok(OcrRecognizeResponse::Result(result))
        }
        OcrEngineId::AiVision => Err(OcrError::new(
            OcrErrorCode::Unconfigured,
            "AI Vision OCR is not configured",
        )),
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
}
