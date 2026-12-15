use image::RgbaImage;
use lexique_storage::{OcrEngineId, OcrPreferences};
use tokio_util::sync::CancellationToken;

#[cfg(target_os = "macos")]
use super::manager::OcrProviderOutput;
use super::manager::{OcrError, OcrErrorCode, OcrProvider, OcrProviderFuture};

pub const DEFAULT_RECOGNITION_LANGUAGES: &[&str] = &["fr-FR", "en-US", "zh-Hans"];
pub const MACOS_SCREEN_RECORDING_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";

#[derive(Clone, Debug, PartialEq)]
pub struct VisionTextObservation {
    pub text: String,
    pub confidence: f32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VisionRecognizedText {
    pub text: String,
    pub confidence: Option<f32>,
}

pub fn effective_recognition_languages(configured: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for raw in configured {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !result.iter().any(|existing: &String| existing == trimmed) {
            result.push(trimmed.to_owned());
        }
    }
    if result.is_empty() {
        return DEFAULT_RECOGNITION_LANGUAGES
            .iter()
            .map(|lang| (*lang).to_owned())
            .collect();
    }
    result
}

struct LineGroup<'a> {
    items: Vec<&'a VisionTextObservation>,
    center_y_sum: f64,
    height_sum: f64,
    min_y: f64,
    max_y: f64,
}

impl<'a> LineGroup<'a> {
    fn new(obs: &'a VisionTextObservation) -> Self {
        let height = obs.height.max(0.0);
        let center_y = obs.y + height * 0.5;
        Self {
            items: vec![obs],
            center_y_sum: center_y,
            height_sum: height,
            min_y: obs.y,
            max_y: obs.y + height,
        }
    }

    fn avg_center_y(&self) -> f64 {
        self.center_y_sum / self.items.len() as f64
    }

    fn avg_height(&self) -> f64 {
        self.height_sum / self.items.len() as f64
    }

    fn accepts(&self, obs: &VisionTextObservation) -> bool {
        let height = obs.height.max(0.0);
        let obs_cy = obs.y + height * 0.5;
        let tolerance = 0.5 * self.avg_height().max(height).max(0.01);
        (self.avg_center_y() - obs_cy).abs() <= tolerance
    }

    fn push(&mut self, obs: &'a VisionTextObservation) {
        let height = obs.height.max(0.0);
        let obs_cy = obs.y + height * 0.5;
        self.center_y_sum += obs_cy;
        self.height_sum += height;
        self.min_y = self.min_y.min(obs.y);
        self.max_y = self.max_y.max(obs.y + height);
        self.items.push(obs);
    }
}

/// Sorts Vision text observations in visual reading order (normalized bottom-left origin:
/// Y descending grouped by line, X ascending within each line), preserves line and paragraph
/// breaks, and computes average confidence scaled to `0.0..=100.0`.
pub fn sort_and_join_observations(observations: &[VisionTextObservation]) -> VisionRecognizedText {
    let mut non_empty: Vec<&VisionTextObservation> = observations
        .iter()
        .filter(|obs| !obs.text.trim().is_empty())
        .collect();

    if non_empty.is_empty() {
        return VisionRecognizedText {
            text: String::new(),
            confidence: None,
        };
    }

    non_empty.sort_by(|a, b| {
        let ay = a.y + a.height.max(0.0) * 0.5;
        let by = b.y + b.height.max(0.0) * 0.5;
        by.total_cmp(&ay).then_with(|| a.x.total_cmp(&b.x))
    });

    let mut lines: Vec<LineGroup<'_>> = Vec::new();
    for obs in non_empty {
        if let Some(last) = lines.last_mut().filter(|line| line.accepts(obs)) {
            last.push(obs);
        } else {
            lines.push(LineGroup::new(obs));
        }
    }

    let mut output = String::new();
    let mut confidence_sum = 0.0_f64;
    let mut confidence_count = 0_usize;
    let mut prev_line: Option<(f64, f64)> = None;

    for line in &mut lines {
        line.items.sort_by(|a, b| a.x.total_cmp(&b.x));
        let avg_height = line.avg_height();
        if let Some((prev_min_y, prev_avg_height)) = prev_line {
            let gap = prev_min_y - line.max_y;
            let ref_height = prev_avg_height.max(avg_height).max(0.01);
            if gap > ref_height {
                output.push_str("\n\n");
            } else {
                output.push('\n');
            }
        }
        prev_line = Some((line.min_y, avg_height));
        for (item_idx, item) in line.items.iter().enumerate() {
            if item_idx > 0 {
                output.push(' ');
            }
            output.push_str(item.text.trim());
            if item.confidence.is_finite() {
                confidence_sum += f64::from(item.confidence.clamp(0.0, 1.0));
                confidence_count += 1;
            }
        }
    }

    let confidence = if confidence_count > 0 {
        Some(((confidence_sum / confidence_count as f64) * 100.0).clamp(0.0, 100.0) as f32)
    } else {
        None
    };

    VisionRecognizedText {
        text: output,
        confidence,
    }
}

#[cfg(target_os = "macos")]
pub fn supports_automatic_language_detection() -> bool {
    let info = objc2_foundation::NSProcessInfo::processInfo();
    info.isOperatingSystemAtLeastVersion(objc2_foundation::NSOperatingSystemVersion {
        majorVersion: 13,
        minorVersion: 0,
        patchVersion: 0,
    })
}

#[cfg(not(target_os = "macos"))]
pub fn supports_automatic_language_detection() -> bool {
    false
}

#[cfg(target_os = "macos")]
pub fn has_screen_recording_permission() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
    }
    unsafe { CGPreflightScreenCaptureAccess() }
}

#[cfg(not(target_os = "macos"))]
pub fn has_screen_recording_permission() -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn ensure_screen_recording_permission() -> Result<(), OcrError> {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
    }
    if unsafe { CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() } {
        Ok(())
    } else {
        Err(OcrError::new(
            OcrErrorCode::PermissionDenied,
            "Screen recording permission was refused. Allow Lexique in System Settings -> Privacy & Security -> Screen Recording, then retry.",
        ))
    }
}

#[cfg(target_os = "macos")]
pub fn open_screen_recording_settings() -> Result<(), String> {
    let status = std::process::Command::new("open")
        .arg(MACOS_SCREEN_RECORDING_SETTINGS_URL)
        .status()
        .map_err(|error| format!("Could not open macOS System Settings: {error}"))?;
    if !status.success() {
        return Err(format!(
            "macOS System Settings launcher exited with {status}"
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn open_screen_recording_settings() -> Result<(), String> {
    Err("Screen Recording settings are only available on macOS".into())
}

#[cfg(target_os = "macos")]
fn recognize_blocking(
    image: RgbaImage,
    prefs: lexique_storage::AppleVisionOcrPreferences,
    cancel: CancellationToken,
) -> Result<OcrProviderOutput, OcrError> {
    use std::io::Cursor;

    use image::{DynamicImage, ImageFormat};
    use lexique_storage::AppleVisionRecognitionLevel;
    use objc2::{
        AnyThread,
        rc::{Retained, autoreleasepool},
        runtime::AnyObject,
    };
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
    use objc2_vision::{
        VNImageOption, VNImageRequestHandler, VNRecognizeTextRequest, VNRequest,
        VNRequestTextRecognitionLevel,
    };

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }
    ensure_screen_recording_permission()?;

    let mut png_bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut png_bytes, ImageFormat::Png)
        .map_err(|error| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Could not encode screenshot for Apple Vision: {error}"),
            )
        })?;

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }

    let recognized = autoreleasepool(|_| -> Result<VisionRecognizedText, OcrError> {
        let data = NSData::with_bytes(png_bytes.get_ref());
        let options = NSDictionary::<VNImageOption, AnyObject>::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &data,
            &options,
        );

        let request = VNRecognizeTextRequest::new();
        let level = match prefs.recognition_level {
            AppleVisionRecognitionLevel::Accurate => VNRequestTextRecognitionLevel::Accurate,
            AppleVisionRecognitionLevel::Fast => VNRequestTextRecognitionLevel::Fast,
        };
        request.setRecognitionLevel(level);
        request.setUsesLanguageCorrection(prefs.uses_language_correction);

        let languages = effective_recognition_languages(&prefs.recognition_languages);
        let ns_languages: Vec<Retained<NSString>> = languages
            .iter()
            .map(|lang| NSString::from_str(lang))
            .collect();
        let lang_array = NSArray::from_retained_slice(&ns_languages);
        request.setRecognitionLanguages(&lang_array);

        if supports_automatic_language_detection() {
            request.setAutomaticallyDetectsLanguage(prefs.automatically_detects_language);
        }

        let request_ref: &VNRequest = &request;
        let requests = NSArray::from_slice(&[request_ref]);
        handler.performRequests_error(&requests).map_err(|error| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!(
                    "Apple Vision recognition failed: {}",
                    error.localizedDescription()
                ),
            )
        })?;

        let mut observations = Vec::new();
        if let Some(results) = request.results() {
            for observation in results.iter() {
                let candidates = observation.topCandidates(1);
                if let Some(top) = candidates.firstObject() {
                    let bbox = unsafe { observation.boundingBox() };
                    observations.push(VisionTextObservation {
                        text: top.string().to_string(),
                        confidence: top.confidence(),
                        x: f64::from(bbox.origin.x),
                        y: f64::from(bbox.origin.y),
                        width: f64::from(bbox.size.width),
                        height: f64::from(bbox.size.height),
                    });
                }
            }
        }

        Ok(sort_and_join_observations(&observations))
    })?;

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }

    Ok(OcrProviderOutput {
        text: recognized.text,
        confidence: recognized.confidence,
        truncated: false,
    })
}

#[derive(Default)]
pub struct AppleVisionProvider;

impl OcrProvider for AppleVisionProvider {
    fn engine_id(&self) -> OcrEngineId {
        OcrEngineId::AppleVision
    }

    #[cfg(target_os = "macos")]
    fn recognize<'a>(
        &'a self,
        image: &'a RgbaImage,
        preferences: &'a OcrPreferences,
        cancel: CancellationToken,
    ) -> OcrProviderFuture<'a> {
        let bitmap = image.clone();
        let apple_prefs = preferences.apple_vision.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || recognize_blocking(bitmap, apple_prefs, cancel))
                .await
                .map_err(|error| {
                    OcrError::new(
                        OcrErrorCode::InvalidResponse,
                        format!("Apple Vision task failed: {error}"),
                    )
                })?
        })
    }

    #[cfg(not(target_os = "macos"))]
    fn recognize<'a>(
        &'a self,
        _image: &'a RgbaImage,
        _preferences: &'a OcrPreferences,
        _cancel: CancellationToken,
    ) -> OcrProviderFuture<'a> {
        Box::pin(async move {
            Err(OcrError::new(
                OcrErrorCode::Unconfigured,
                "Apple Vision is only available on macOS",
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(
        text: &str,
        confidence: f32,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> VisionTextObservation {
        VisionTextObservation {
            text: text.into(),
            confidence,
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn sorts_observations_in_reading_order_preserves_lines_and_computes_average_confidence() {
        // Vision normalized coordinates: origin bottom-left (higher y is higher on screen).
        let observations = vec![
            // Bottom paragraph line (y = 0.20)
            obs("Troisième ligne", 0.80, 0.10, 0.20, 0.40, 0.06),
            // Top line right fragment with slight vertical jitter (y = 0.81 vs 0.80)
            obs("le monde", 0.90, 0.45, 0.81, 0.30, 0.06),
            // Second line of first paragraph (y = 0.70, normal line spacing below 0.80)
            obs("Deuxième ligne", 1.00, 0.10, 0.70, 0.35, 0.06),
            // Top line left fragment (y = 0.80)
            obs("Bonjour", 0.90, 0.10, 0.80, 0.25, 0.06),
            // Blank observation should be ignored
            obs("   ", 0.10, 0.50, 0.50, 0.10, 0.05),
        ];

        let result = sort_and_join_observations(&observations);
        assert_eq!(
            result.text,
            "Bonjour le monde\nDeuxième ligne\n\nTroisième ligne"
        );
        let confidence = result.confidence.expect("confidence should be computed");
        assert!(
            (confidence - 90.0).abs() < 0.01,
            "expected ~90.0%, got {confidence}"
        );
    }

    #[test]
    fn empty_or_whitespace_observations_return_empty_text_and_no_confidence() {
        assert_eq!(
            sort_and_join_observations(&[]),
            VisionRecognizedText {
                text: String::new(),
                confidence: None
            }
        );
        assert_eq!(
            sort_and_join_observations(&[obs("   \t ", 0.5, 0.1, 0.2, 0.3, 0.05)]),
            VisionRecognizedText {
                text: String::new(),
                confidence: None
            }
        );
    }

    #[test]
    fn sanitizes_recognition_languages_and_falls_back_to_default_priority_list() {
        assert_eq!(
            effective_recognition_languages(&[]),
            vec!["fr-FR", "en-US", "zh-Hans"]
        );
        assert_eq!(
            effective_recognition_languages(&[
                "  ".into(),
                "fr-FR".into(),
                "fr-FR".into(),
                " en-US ".into()
            ]),
            vec!["fr-FR", "en-US"]
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[tokio::test]
    async fn non_macos_reports_apple_vision_and_screen_recording_settings_unavailable() {
        assert_eq!(
            MACOS_SCREEN_RECORDING_SETTINGS_URL,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        );
        assert!(!supports_automatic_language_detection());
        assert!(has_screen_recording_permission());
        assert!(open_screen_recording_settings().is_err());

        let provider = AppleVisionProvider;
        let err = provider
            .recognize(
                &RgbaImage::new(8, 8),
                &OcrPreferences::default(),
                CancellationToken::new(),
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::Unconfigured);
    }
}
