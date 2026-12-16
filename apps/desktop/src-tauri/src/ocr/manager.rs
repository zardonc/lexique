use std::{future::Future, pin::Pin, sync::Mutex, time::Instant};

use image::RgbaImage;
use lexique_storage::{OcrEngineId, OcrPreferences};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use super::{
    apple_vision,
    postprocess::{PostprocessOptions, postprocess},
};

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_auto_language_detection: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrPlatformCapabilities {
    pub is_macos: bool,
    pub screen_recording_permitted: bool,
    pub supports_auto_language_detection: bool,
}

impl OcrPlatformCapabilities {
    pub fn current() -> Self {
        Self {
            is_macos: cfg!(target_os = "macos"),
            screen_recording_permitted: apple_vision::has_screen_recording_permission(),
            supports_auto_language_detection: apple_vision::supports_automatic_language_detection(),
        }
    }
}

pub fn is_fallback_source_engine(engine: OcrEngineId) -> bool {
    matches!(
        engine,
        OcrEngineId::OnnxLocal | OcrEngineId::TencentCloud | OcrEngineId::AiVision
    )
}

pub fn is_recoverable_fallback_error(code: OcrErrorCode) -> bool {
    match code {
        OcrErrorCode::ModelMissing
        | OcrErrorCode::ChecksumMismatch
        | OcrErrorCode::Unconfigured
        | OcrErrorCode::AuthFailed
        | OcrErrorCode::QuotaOrRateLimited
        | OcrErrorCode::Timeout
        | OcrErrorCode::NetworkError
        | OcrErrorCode::InvalidResponse => true,
        OcrErrorCode::PermissionDenied | OcrErrorCode::Cancelled | OcrErrorCode::EmptyText => false,
    }
}

pub fn resolve_offline_fallback(
    requested: OcrEngineId,
    error_code: OcrErrorCode,
    auto_fallback_to_local: bool,
    platform_default: OcrEngineId,
) -> Option<(OcrEngineId, OcrFallbackInfo)> {
    if !auto_fallback_to_local {
        return None;
    }
    if !is_fallback_source_engine(requested) || !is_recoverable_fallback_error(error_code) {
        return None;
    }
    if !matches!(
        platform_default,
        OcrEngineId::AppleVision | OcrEngineId::WebWorker
    ) {
        return None;
    }
    if requested == platform_default {
        return None;
    }
    Some((
        platform_default,
        OcrFallbackInfo {
            engine_id: requested,
            error_code,
        },
    ))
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
        self.available_engines_for_platform_with_tencent(
            preferences,
            OcrPlatformCapabilities::current(),
            "missing",
        )
    }

    pub fn available_engines_with_tencent(
        &self,
        preferences: &OcrPreferences,
        tencent_credential_state: &str,
    ) -> Vec<OcrEngineInfo> {
        self.available_engines_for_platform_with_tencent(
            preferences,
            OcrPlatformCapabilities::current(),
            tencent_credential_state,
        )
    }

    pub fn available_engines_for_platform(
        &self,
        preferences: &OcrPreferences,
        platform: OcrPlatformCapabilities,
    ) -> Vec<OcrEngineInfo> {
        self.available_engines_for_platform_with_tencent(preferences, platform, "missing")
    }

    pub fn available_engines_for_platform_with_tencent(
        &self,
        preferences: &OcrPreferences,
        platform: OcrPlatformCapabilities,
        tencent_credential_state: &str,
    ) -> Vec<OcrEngineInfo> {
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
                supports_auto_language_detection: None,
            },
            OcrEngineInfo {
                engine_id: OcrEngineId::AppleVision,
                supported: platform.is_macos,
                status: if !platform.is_macos {
                    OcrEngineStatus::NeedConfig
                } else if platform.screen_recording_permitted {
                    OcrEngineStatus::Ready
                } else {
                    OcrEngineStatus::PermissionDenied
                },
                reason: if !platform.is_macos {
                    Some("Apple Vision is only available on macOS".into())
                } else if platform.screen_recording_permitted {
                    None
                } else {
                    Some(
                        "Screen recording permission is required in System Settings -> Privacy & Security -> Screen Recording"
                            .into(),
                    )
                },
                supports_auto_language_detection: if platform.is_macos {
                    Some(platform.supports_auto_language_detection)
                } else {
                    None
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
                supports_auto_language_detection: None,
            },
            OcrEngineInfo {
                engine_id: OcrEngineId::TencentCloud,
                supported: true,
                status: tencent_status,
                reason: tencent_reason,
                supports_auto_language_detection: None,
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
                supports_auto_language_detection: None,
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
        self.recognize_with_fallback(
            provider,
            None,
            request_id,
            image,
            preferences,
            postprocess_options,
            OcrEngineId::platform_default(),
        )
        .await
    }

    pub async fn recognize_with_token(
        &self,
        provider: &dyn OcrProvider,
        request_id: u64,
        token: CancellationToken,
        image: &RgbaImage,
        preferences: &OcrPreferences,
        postprocess_options: PostprocessOptions,
    ) -> Result<OcrResult, OcrError> {
        if token.is_cancelled() || !self.is_active(request_id) {
            return Err(OcrError::cancelled());
        }
        let started = Instant::now();
        let output = provider
            .recognize(image, preferences, token.clone())
            .await?;
        if token.is_cancelled() || !self.is_active(request_id) {
            return Err(OcrError::cancelled());
        }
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

    #[allow(clippy::too_many_arguments)]
    pub async fn recognize_with_fallback(
        &self,
        primary: &dyn OcrProvider,
        fallback: Option<&dyn OcrProvider>,
        request_id: u64,
        image: &RgbaImage,
        preferences: &OcrPreferences,
        postprocess_options: PostprocessOptions,
        platform_default: OcrEngineId,
    ) -> Result<OcrResult, OcrError> {
        let token = self.begin_recognition(request_id);
        let started = Instant::now();
        let primary_outcome = primary.recognize(image, preferences, token.clone()).await;

        if token.is_cancelled() || !self.is_active(request_id) {
            self.finish_recognition(request_id);
            return Err(OcrError::cancelled());
        }

        let (engine_id, output, fallback_from) = match primary_outcome {
            Ok(output) => (primary.engine_id(), output, None),
            Err(primary_error) => {
                let fallback_plan = resolve_offline_fallback(
                    primary.engine_id(),
                    primary_error.code,
                    preferences.auto_fallback_to_local,
                    platform_default,
                );
                if let (Some((target, fallback_info)), Some(fb)) = (fallback_plan, fallback) {
                    if fb.engine_id() == target {
                        let fb_outcome = fb.recognize(image, preferences, token.clone()).await;
                        if token.is_cancelled() || !self.is_active(request_id) {
                            self.finish_recognition(request_id);
                            return Err(OcrError::cancelled());
                        }
                        match fb_outcome {
                            Ok(output) => (fb.engine_id(), output, Some(fallback_info)),
                            Err(fb_error) => {
                                self.finish_recognition(request_id);
                                return Err(fb_error);
                            }
                        }
                    } else {
                        self.finish_recognition(request_id);
                        return Err(primary_error);
                    }
                } else {
                    self.finish_recognition(request_id);
                    return Err(primary_error);
                }
            }
        };

        self.finish_recognition(request_id);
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
            engine_id,
            elapsed_ms: started.elapsed().as_millis() as u64,
            confidence: output.confidence,
            truncated: output.truncated || processed.truncated,
            fallback_from,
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

    struct FailingProvider {
        engine: OcrEngineId,
        code: OcrErrorCode,
    }

    impl OcrProvider for FailingProvider {
        fn engine_id(&self) -> OcrEngineId {
            self.engine
        }

        fn recognize<'a>(
            &'a self,
            _image: &'a RgbaImage,
            _preferences: &'a OcrPreferences,
            _cancel: CancellationToken,
        ) -> OcrProviderFuture<'a> {
            let code = self.code;
            Box::pin(async move { Err(OcrError::new(code, "simulated provider failure")) })
        }
    }

    #[test]
    fn fallback_matrix_enforces_opt_in_one_way_offline_rules() {
        let all_engines = [
            OcrEngineId::WebWorker,
            OcrEngineId::AppleVision,
            OcrEngineId::OnnxLocal,
            OcrEngineId::TencentCloud,
            OcrEngineId::AiVision,
        ];
        let recoverable_errors = [
            OcrErrorCode::ModelMissing,
            OcrErrorCode::ChecksumMismatch,
            OcrErrorCode::Unconfigured,
            OcrErrorCode::AuthFailed,
            OcrErrorCode::QuotaOrRateLimited,
            OcrErrorCode::Timeout,
            OcrErrorCode::NetworkError,
            OcrErrorCode::InvalidResponse,
        ];
        let non_fallback_errors = [
            OcrErrorCode::PermissionDenied,
            OcrErrorCode::Cancelled,
            OcrErrorCode::EmptyText,
        ];

        // 1. Default opt-out (auto_fallback_to_local = false) NEVER falls back.
        for engine in all_engines {
            for code in recoverable_errors.iter().chain(non_fallback_errors.iter()) {
                assert_eq!(
                    resolve_offline_fallback(engine, *code, false, OcrEngineId::WebWorker),
                    None
                );
                assert_eq!(
                    resolve_offline_fallback(engine, *code, false, OcrEngineId::AppleVision),
                    None
                );
            }
        }

        // 2. When enabled, only onnx_local / tencent_cloud / ai_vision with recoverable errors
        // fall back one-way to the platform local offline default (AppleVision or WebWorker).
        for engine in [
            OcrEngineId::OnnxLocal,
            OcrEngineId::TencentCloud,
            OcrEngineId::AiVision,
        ] {
            for code in recoverable_errors {
                assert_eq!(
                    resolve_offline_fallback(engine, code, true, OcrEngineId::AppleVision),
                    Some((
                        OcrEngineId::AppleVision,
                        OcrFallbackInfo {
                            engine_id: engine,
                            error_code: code
                        }
                    ))
                );
                assert_eq!(
                    resolve_offline_fallback(engine, code, true, OcrEngineId::WebWorker),
                    Some((
                        OcrEngineId::WebWorker,
                        OcrFallbackInfo {
                            engine_id: engine,
                            error_code: code
                        }
                    ))
                );
            }
            // Never fall back on permission_denied, cancelled, or empty_text.
            for code in non_fallback_errors {
                assert_eq!(
                    resolve_offline_fallback(engine, code, true, OcrEngineId::AppleVision),
                    None
                );
                assert_eq!(
                    resolve_offline_fallback(engine, code, true, OcrEngineId::WebWorker),
                    None
                );
            }
        }

        // 3. Offline local engines NEVER fall back (strictly forbids offline -> cloud/AI).
        for offline in [OcrEngineId::WebWorker, OcrEngineId::AppleVision] {
            for target in all_engines {
                for code in recoverable_errors {
                    assert_eq!(resolve_offline_fallback(offline, code, true, target), None);
                }
            }
        }

        // 4. Target can NEVER be cloud/AI/onnx_local.
        for disallowed_target in [
            OcrEngineId::OnnxLocal,
            OcrEngineId::TencentCloud,
            OcrEngineId::AiVision,
        ] {
            assert_eq!(
                resolve_offline_fallback(
                    OcrEngineId::TencentCloud,
                    OcrErrorCode::NetworkError,
                    true,
                    disallowed_target
                ),
                None
            );
        }
    }

    #[test]
    fn available_engines_reports_macos_permission_and_os_auto_language_support() {
        let manager = OcrManager::default();
        let prefs = OcrPreferences::default();

        let macos13_ready = manager.available_engines_for_platform(
            &prefs,
            OcrPlatformCapabilities {
                is_macos: true,
                screen_recording_permitted: true,
                supports_auto_language_detection: true,
            },
        );
        assert!(macos13_ready[1].supported);
        assert_eq!(macos13_ready[1].status, OcrEngineStatus::Ready);
        assert_eq!(
            macos13_ready[1].supports_auto_language_detection,
            Some(true)
        );

        let macos12_denied = manager.available_engines_for_platform(
            &prefs,
            OcrPlatformCapabilities {
                is_macos: true,
                screen_recording_permitted: false,
                supports_auto_language_detection: false,
            },
        );
        assert!(macos12_denied[1].supported);
        assert_eq!(macos12_denied[1].status, OcrEngineStatus::PermissionDenied);
        assert_eq!(
            macos12_denied[1].supports_auto_language_detection,
            Some(false)
        );

        let windows = manager.available_engines_for_platform(
            &prefs,
            OcrPlatformCapabilities {
                is_macos: false,
                screen_recording_permitted: true,
                supports_auto_language_detection: false,
            },
        );
        assert!(!windows[1].supported);
        assert_eq!(windows[1].supports_auto_language_detection, None);
    }

    #[tokio::test]
    async fn recognize_with_fallback_populates_fallback_from_when_enabled_and_skips_when_disabled()
    {
        let manager = OcrManager::default();
        let img = RgbaImage::new(16, 16);
        let primary = FailingProvider {
            engine: OcrEngineId::TencentCloud,
            code: OcrErrorCode::NetworkError,
        };
        let fallback = StubProvider {
            engine: OcrEngineId::AppleVision,
            text: "Texte de secours".into(),
        };

        // Disabled by default -> returns original error.
        let default_prefs = OcrPreferences::default();
        assert!(!default_prefs.auto_fallback_to_local);
        let err = manager
            .recognize_with_fallback(
                &primary,
                Some(&fallback),
                10,
                &img,
                &default_prefs,
                PostprocessOptions::default(),
                OcrEngineId::AppleVision,
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::NetworkError);

        // Opt-in enabled -> runs fallback and populates fallback_from.
        let mut enabled_prefs = OcrPreferences::default();
        enabled_prefs.auto_fallback_to_local = true;
        let result = manager
            .recognize_with_fallback(
                &primary,
                Some(&fallback),
                11,
                &img,
                &enabled_prefs,
                PostprocessOptions::default(),
                OcrEngineId::AppleVision,
            )
            .await
            .unwrap();
        assert_eq!(result.engine_id, OcrEngineId::AppleVision);
        assert_eq!(result.text, "Texte de secours");
        assert_eq!(
            result.fallback_from,
            Some(OcrFallbackInfo {
                engine_id: OcrEngineId::TencentCloud,
                error_code: OcrErrorCode::NetworkError,
            })
        );

        // PermissionDenied NEVER falls back even when enabled.
        let denied_primary = FailingProvider {
            engine: OcrEngineId::AiVision,
            code: OcrErrorCode::PermissionDenied,
        };
        let err = manager
            .recognize_with_fallback(
                &denied_primary,
                Some(&fallback),
                12,
                &img,
                &enabled_prefs,
                PostprocessOptions::default(),
                OcrEngineId::AppleVision,
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::PermissionDenied);
    }
}
