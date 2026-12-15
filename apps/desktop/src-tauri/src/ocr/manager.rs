use std::{future::Future, pin::Pin, sync::Mutex, time::Instant};

use image::RgbaImage;
use lexique_storage::{OcrEngineId, OcrPreferences};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use super::postprocess::{PostprocessOptions, postprocess};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrErrorCode {
    PermissionDenied,
    ModelMissing,
    ChecksumMismatch,
    Unconfigured,
    AuthFailed,
    QuotaOrRateLimited,
    Timeout,
    NetworkError,
    EmptyText,
    InvalidResponse,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OcrError {
    pub code: OcrErrorCode,
    pub message: String,
}

impl OcrError {
    pub fn new(code: OcrErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn cancelled() -> Self {
        Self::new(OcrErrorCode::Cancelled, "OCR request cancelled")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OcrFallbackInfo {
    pub engine_id: OcrEngineId,
    pub error_code: OcrErrorCode,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OcrResult {
    pub request_id: u64,
    pub text: String,
    pub engine_id: OcrEngineId,
    pub elapsed_ms: u64,
    pub confidence: Option<f32>,
    pub truncated: bool,
    pub fallback_from: Option<OcrFallbackInfo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrEngineStatus {
    Ready,
    NeedDownload,
    NeedConfig,
    PermissionDenied,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OcrEngineInfo {
    pub engine_id: OcrEngineId,
    pub supported: bool,
    pub status: OcrEngineStatus,
    pub reason: Option<String>,
}

#[derive(Clone, Debug)]
pub struct OcrProviderOutput {
    pub text: String,
    pub confidence: Option<f32>,
    pub truncated: bool,
}

pub type OcrProviderFuture<'a> =
    Pin<Box<dyn Future<Output = Result<OcrProviderOutput, OcrError>> + Send + 'a>>;

pub trait OcrProvider: Send + Sync {
    fn engine_id(&self) -> OcrEngineId;
    fn recognize<'a>(
        &'a self,
        image: &'a RgbaImage,
        preferences: &'a OcrPreferences,
        cancel: CancellationToken,
    ) -> OcrProviderFuture<'a>;
}

struct CachedScreenshot {
    request_id: u64,
    image: RgbaImage,
}

struct ActiveRecognition {
    request_id: u64,
    cancel: CancellationToken,
}

type OnnxReleaseHook = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct OcrManager {
    cached_screenshot: Mutex<Option<CachedScreenshot>>,
    active: Mutex<Option<ActiveRecognition>>,
    onnx_release_hook: Mutex<Option<OnnxReleaseHook>>,
}

impl OcrManager {
    pub fn set_onnx_release_hook(&self, hook: impl Fn() + Send + Sync + 'static) {
        if let Ok(mut guard) = self.onnx_release_hook.lock() {
            *guard = Some(Box::new(hook));
        }
    }

    pub fn release_onnx_session(&self) {
        self.cancel(None);
        if let Ok(guard) = self.onnx_release_hook.lock()
            && let Some(hook) = guard.as_ref()
        {
            hook();
        }
    }
    pub fn cache_screenshot(&self, request_id: u64, image: RgbaImage) {
        self.cancel(None);
        if let Ok(mut guard) = self.cached_screenshot.lock() {
            *guard = Some(CachedScreenshot { request_id, image });
        }
    }

    pub fn cached_screenshot(&self) -> Option<(u64, RgbaImage)> {
        self.cached_screenshot
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|c| (c.request_id, c.image.clone())))
    }

    pub fn has_cached_screenshot(&self) -> bool {
        self.cached_screenshot
            .lock()
            .ok()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    pub fn clear_cache(&self) {
        self.cancel(None);
        if let Ok(mut guard) = self.cached_screenshot.lock() {
            guard.take();
        }
    }

    pub fn begin_recognition(&self, request_id: u64) -> CancellationToken {
        let token = CancellationToken::new();
        if let Ok(mut guard) = self.active.lock() {
            if let Some(previous) = guard.take() {
                previous.cancel.cancel();
            }
            *guard = Some(ActiveRecognition {
                request_id,
                cancel: token.clone(),
            });
        }
        token
    }

    pub fn cancel(&self, request_id: Option<u64>) -> bool {
        if let Ok(mut guard) = self.active.lock() {
            let should_cancel = match (request_id, guard.as_ref()) {
                (None, Some(_)) => true,
                (Some(id), Some(active)) => active.request_id == id,
                _ => false,
            };
            if should_cancel {
                if let Some(active) = guard.take() {
                    active.cancel.cancel();
                    return true;
                }
            }
        }
        false
    }

    pub fn is_active(&self, request_id: u64) -> bool {
        self.active
            .lock()
            .ok()
            .and_then(|guard| {
                guard
                    .as_ref()
                    .map(|active| active.request_id == request_id && !active.cancel.is_cancelled())
            })
            .unwrap_or(false)
    }

    pub fn finish_recognition(&self, request_id: u64) {
        if let Ok(mut guard) = self.active.lock() {
            if guard
                .as_ref()
                .is_some_and(|active| active.request_id == request_id)
            {
                guard.take();
            }
        }
    }

    pub fn available_engines(&self, preferences: &OcrPreferences) -> Vec<OcrEngineInfo> {
        self.available_engines_with_tencent(preferences, "missing")
    }

    pub fn available_engines_with_tencent(
        &self,
        preferences: &OcrPreferences,
        tencent_credential_state: &str,
    ) -> Vec<OcrEngineInfo> {
        let is_macos = cfg!(target_os = "macos");
        let onnx_ready = preferences.onnx_local.active_runtime_version.is_some()
            && !preferences.onnx_local.active_pack_versions.is_empty();
        let ai_ready = preferences.ai_vision.profile_id.is_some();
        let (tencent_status, tencent_reason) = match tencent_credential_state {
            "configured" => (OcrEngineStatus::Ready, None),
            "unreadable" => (
                OcrEngineStatus::NeedConfig,
                Some("Tencent Cloud OCR credentials are unreadable".into()),
            ),
            _ => (
                OcrEngineStatus::NeedConfig,
                Some("Tencent Cloud OCR credentials are not configured".into()),
            ),
        };

        vec![
            OcrEngineInfo {
                engine_id: OcrEngineId::WebWorker,
                supported: true,
                status: OcrEngineStatus::Ready,
                reason: None,
            },
            OcrEngineInfo {
                engine_id: OcrEngineId::AppleVision,
                supported: is_macos,
                status: if is_macos {
                    OcrEngineStatus::Ready
                } else {
                    OcrEngineStatus::NeedConfig
                },
                reason: if is_macos {
                    None
                } else {
                    Some("Apple Vision is only available on macOS".into())
                },
            },
            OcrEngineInfo {
                engine_id: OcrEngineId::OnnxLocal,
                supported: true,
                status: if onnx_ready {
                    OcrEngineStatus::Ready
                } else {
                    OcrEngineStatus::NeedDownload
                },
                reason: if onnx_ready {
                    None
                } else {
                    Some("ONNX runtime or language pack is not installed".into())
                },
            },
            OcrEngineInfo {
                engine_id: OcrEngineId::TencentCloud,
                supported: true,
                status: tencent_status,
                reason: tencent_reason,
            },
            OcrEngineInfo {
                engine_id: OcrEngineId::AiVision,
                supported: true,
                status: if ai_ready {
                    OcrEngineStatus::Ready
                } else {
                    OcrEngineStatus::NeedConfig
                },
                reason: if ai_ready {
                    None
                } else {
                    Some("No AI provider profile is bound".into())
                },
            },
        ]
    }

    pub async fn recognize_with_provider(
        &self,
        provider: &dyn OcrProvider,
        request_id: u64,
        image: &RgbaImage,
        preferences: &OcrPreferences,
        postprocess_options: PostprocessOptions,
    ) -> Result<OcrResult, OcrError> {
        let token = self.begin_recognition(request_id);
        let started = Instant::now();
        let output = provider.recognize(image, preferences, token.clone()).await;

        let is_still_current = !token.is_cancelled() && self.is_active(request_id);
        self.finish_recognition(request_id);

        if !is_still_current {
            return Err(OcrError::cancelled());
        }

        let output = output?;
        let processed = postprocess(&output.text, postprocess_options);
        if processed.text.is_empty() {
            return Err(OcrError::new(
                OcrErrorCode::EmptyText,
                "No text detected in screenshot",
            ));
        }

        Ok(OcrResult {
            request_id,
            text: processed.text,
            engine_id: provider.engine_id(),
            elapsed_ms: started.elapsed().as_millis() as u64,
            confidence: output.confidence,
            truncated: output.truncated || processed.truncated,
            fallback_from: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubProvider {
        engine: OcrEngineId,
        text: String,
    }

    impl OcrProvider for StubProvider {
        fn engine_id(&self) -> OcrEngineId {
            self.engine
        }

        fn recognize<'a>(
            &'a self,
            _image: &'a RgbaImage,
            _preferences: &'a OcrPreferences,
            cancel: CancellationToken,
        ) -> OcrProviderFuture<'a> {
            let text = self.text.clone();
            Box::pin(async move {
                if cancel.is_cancelled() {
                    return Err(OcrError::cancelled());
                }
                Ok(OcrProviderOutput {
                    text,
                    confidence: Some(0.95),
                    truncated: false,
                })
            })
        }
    }

    #[test]
    fn caches_at_most_one_screenshot_and_clears_immediately() {
        let manager = OcrManager::default();
        assert!(!manager.has_cached_screenshot());

        manager.cache_screenshot(1, RgbaImage::new(10, 10));
        assert_eq!(manager.cached_screenshot().unwrap().0, 1);

        manager.cache_screenshot(2, RgbaImage::new(20, 20));
        let (id, img) = manager.cached_screenshot().unwrap();
        assert_eq!(id, 2);
        assert_eq!(img.dimensions(), (20, 20));

        manager.clear_cache();
        assert!(!manager.has_cached_screenshot());
    }

    #[test]
    fn superseding_request_cancels_previous_token() {
        let manager = OcrManager::default();
        let token1 = manager.begin_recognition(1);
        assert!(manager.is_active(1));
        assert!(!token1.is_cancelled());

        let token2 = manager.begin_recognition(2);
        assert!(token1.is_cancelled());
        assert!(!manager.is_active(1));
        assert!(manager.is_active(2));
        assert!(!token2.is_cancelled());

        assert!(manager.cancel(Some(2)));
        assert!(token2.is_cancelled());
        assert!(!manager.is_active(2));
    }

    #[test]
    fn available_engines_reports_platform_and_readiness() {
        let manager = OcrManager::default();
        let prefs = OcrPreferences::default();
        let engines = manager.available_engines(&prefs);
        assert_eq!(engines.len(), 5);
        assert_eq!(engines[0].engine_id, OcrEngineId::WebWorker);
        assert_eq!(engines[0].status, OcrEngineStatus::Ready);
        assert_eq!(engines[1].engine_id, OcrEngineId::AppleVision);
        assert_eq!(engines[1].supported, cfg!(target_os = "macos"));
        assert_eq!(engines[2].engine_id, OcrEngineId::OnnxLocal);
        assert_eq!(engines[2].status, OcrEngineStatus::NeedDownload);
        assert_eq!(engines[3].engine_id, OcrEngineId::TencentCloud);
        assert_eq!(engines[3].status, OcrEngineStatus::NeedConfig);

        let configured = manager.available_engines_with_tencent(&prefs, "configured");
        assert_eq!(configured[3].engine_id, OcrEngineId::TencentCloud);
        assert_eq!(configured[3].status, OcrEngineStatus::Ready);
        assert!(configured[3].reason.is_none());

        let unreadable = manager.available_engines_with_tencent(&prefs, "unreadable");
        assert_eq!(unreadable[3].status, OcrEngineStatus::NeedConfig);
        assert!(
            unreadable[3]
                .reason
                .as_deref()
                .is_some_and(|r| r.contains("unreadable"))
        );
    }

    #[tokio::test]
    async fn recognize_with_provider_postprocesses_and_reports_empty_text() {
        let manager = OcrManager::default();
        let prefs = OcrPreferences::default();
        let img = RgbaImage::new(16, 16);

        let provider = StubProvider {
            engine: OcrEngineId::WebWorker,
            text: "  Bonjour\r\nmonde  ".into(),
        };
        let result = manager
            .recognize_with_provider(&provider, 42, &img, &prefs, PostprocessOptions::default())
            .await
            .unwrap();
        assert_eq!(result.request_id, 42);
        assert_eq!(result.text, "Bonjour\nmonde");
        assert_eq!(result.engine_id, OcrEngineId::WebWorker);
        assert_eq!(result.confidence, Some(0.95));
        assert!(!result.truncated);

        let empty_provider = StubProvider {
            engine: OcrEngineId::WebWorker,
            text: "   \r\n  ".into(),
        };
        let err = manager
            .recognize_with_provider(
                &empty_provider,
                43,
                &img,
                &prefs,
                PostprocessOptions::default(),
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::EmptyText);
    }
}
