use std::io::Cursor;
use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::DateTime;
use hmac::{Hmac, Mac};
use image::{
    DynamicImage, ImageEncoder, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage,
    codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use lexique_storage::{
    OcrEngineId, OcrPreferences, TencentCloudOcrAction, TencentCloudOcrPreferences,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::translation_store::TencentOcrCredentials;

use super::manager::{OcrError, OcrErrorCode, OcrProvider, OcrProviderFuture, OcrProviderOutput};

pub(crate) const TENCENT_OCR_ENDPOINT: &str = "https://ocr.tencentcloudapi.com";
pub(crate) const TENCENT_OCR_HOST: &str = "ocr.tencentcloudapi.com";
pub(crate) const TENCENT_OCR_SERVICE: &str = "ocr";
pub(crate) const TENCENT_OCR_VERSION: &str = "2018-11-19";

const CONTENT_TYPE: &str = "application/json; charset=utf-8";
const MAX_IMAGE_SIDE: u32 = 2048;
const DEFAULT_JPEG_QUALITY: u8 = 88;
const MAX_BASE64_BYTES: usize = 2 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tc3Signature {
    pub authorization: String,
    pub signature_hex: String,
    pub credential_scope: String,
    pub date: String,
    pub hashed_payload: String,
    pub hashed_canonical_request: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TencentTestResult {
    pub host: String,
    pub elapsed_ms: u64,
    pub detected_text: String,
}

pub fn sign_tc3(
    secret_id: &str,
    secret_key: &str,
    service: &str,
    host: &str,
    action: &str,
    timestamp: i64,
    payload: &[u8],
    sign_action_header: bool,
) -> Result<Tc3Signature, OcrError> {
    let dt = DateTime::from_timestamp(timestamp, 0)
        .ok_or_else(|| OcrError::new(OcrErrorCode::InvalidResponse, "Invalid timestamp"))?;
    let date = dt.format("%Y-%m-%d").to_string();

    let host_lower = host.trim().to_ascii_lowercase();
    let action_lower = action.trim().to_ascii_lowercase();

    let (canonical_headers, signed_headers) = if sign_action_header {
        (
            format!("content-type:{CONTENT_TYPE}\nhost:{host_lower}\nx-tc-action:{action_lower}\n"),
            "content-type;host;x-tc-action",
        )
    } else {
        (
            format!("content-type:{CONTENT_TYPE}\nhost:{host_lower}\n"),
            "content-type;host",
        )
    };

    let hashed_payload = hex::encode(Sha256::digest(payload));
    let canonical_request =
        format!("POST\n/\n\n{canonical_headers}\n{signed_headers}\n{hashed_payload}");
    let hashed_canonical_request = hex::encode(Sha256::digest(canonical_request.as_bytes()));

    let credential_scope = format!("{date}/{service}/tc3_request");
    let string_to_sign =
        format!("TC3-HMAC-SHA256\n{timestamp}\n{credential_scope}\n{hashed_canonical_request}");

    let mut tc3_key = Vec::with_capacity(3 + secret_key.len());
    tc3_key.extend_from_slice(b"TC3");
    tc3_key.extend_from_slice(secret_key.as_bytes());

    let secret_date = hmac_sha256(&tc3_key, date.as_bytes())?;
    let secret_service = hmac_sha256(&secret_date, service.as_bytes())?;
    let secret_signing = hmac_sha256(&secret_service, b"tc3_request")?;
    let signature_bytes = hmac_sha256(&secret_signing, string_to_sign.as_bytes())?;
    let signature_hex = hex::encode(signature_bytes);

    let authorization = format!(
        "TC3-HMAC-SHA256 Credential={secret_id}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature_hex}"
    );

    Ok(Tc3Signature {
        authorization,
        signature_hex,
        credential_scope,
        date,
        hashed_payload,
        hashed_canonical_request,
    })
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Result<Vec<u8>, OcrError> {
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|_| OcrError::new(OcrErrorCode::InvalidResponse, "HMAC initialization failed"))?;
    mac.update(data);
    Ok(mac.finalize().into_bytes().to_vec())
}

pub fn validate_tencent_preferences(
    prefs: &TencentCloudOcrPreferences,
) -> Result<(String, String, Duration), OcrError> {
    let region = prefs.region.trim();
    if region.is_empty()
        || region.len() > 64
        || !region
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Invalid Tencent Cloud region",
        ));
    }
    let language = prefs.language.trim();
    if language.is_empty()
        || language.len() > 32
        || !language
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Invalid Tencent Cloud language",
        ));
    }
    let timeout_secs = prefs.timeout_seconds.clamp(1, 120);
    Ok((
        region.to_owned(),
        language.to_owned(),
        Duration::from_secs(u64::from(timeout_secs)),
    ))
}

fn rgba_to_rgb_white_bg(image: &RgbaImage) -> RgbImage {
    let (width, height) = image.dimensions();
    let mut rgb = RgbImage::new(width, height);
    for (x, y, pixel) in image.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        let alpha = u16::from(a);
        let inv = 255 - alpha;
        let out_r = ((u16::from(r) * alpha + 255 * inv) / 255) as u8;
        let out_g = ((u16::from(g) * alpha + 255 * inv) / 255) as u8;
        let out_b = ((u16::from(b) * alpha + 255 * inv) / 255) as u8;
        rgb.put_pixel(x, y, Rgb([out_r, out_g, out_b]));
    }
    rgb
}

fn resize_to_max_side(rgb: &RgbImage, max_side: u32) -> RgbImage {
    let (w, h) = rgb.dimensions();
    if w <= max_side && h <= max_side {
        return rgb.clone();
    }
    let scale = f64::from(max_side) / f64::from(w.max(h));
    let new_w = ((f64::from(w) * scale).round() as u32).clamp(1, max_side);
    let new_h = ((f64::from(h) * scale).round() as u32).clamp(1, max_side);
    image::imageops::resize(rgb, new_w, new_h, FilterType::CatmullRom)
}

fn jpeg_encode_rgb(rgb: &RgbImage, quality: u8) -> Result<Vec<u8>, OcrError> {
    let mut buf = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut buf, quality);
    encoder
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("JPEG encoding failed: {error}"),
            )
        })?;
    Ok(buf)
}

pub fn encode_jpeg_base64(image: &RgbaImage) -> Result<String, OcrError> {
    if image.width() == 0 || image.height() == 0 {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Cannot encode empty screenshot",
        ));
    }

    let base_rgb = rgba_to_rgb_white_bg(image);
    let max_sides = [MAX_IMAGE_SIDE, 1536, 1024, 768];
    let qualities = [DEFAULT_JPEG_QUALITY, 75, 62, 50];

    for (side_idx, &max_side) in max_sides.iter().enumerate() {
        let resized = resize_to_max_side(&base_rgb, max_side);
        let quality_slice = if side_idx == 0 {
            &qualities[..]
        } else {
            &qualities[1..]
        };
        for &quality in quality_slice {
            let jpeg = jpeg_encode_rgb(&resized, quality)?;
            let encoded_len = jpeg.len().div_ceil(3) * 4;
            if encoded_len < MAX_BASE64_BYTES {
                return Ok(STANDARD.encode(&jpeg));
            }
        }
    }

    Err(OcrError::new(
        OcrErrorCode::InvalidResponse,
        "Compressed screenshot still exceeds 2 MiB Base64 limit",
    ))
}

/// Generates a deterministic 64x32 high-contrast white-background PNG containing bold "OK".
pub fn built_in_ok_png() -> Result<Vec<u8>, OcrError> {
    let mut img = RgbaImage::from_pixel(64, 32, Rgba([255, 255, 255, 255]));
    let black = Rgba([0, 0, 0, 255]);

    // Draw bold 'O': outer [10..28) x [6..26), inner hole [14..24) x [10..22)
    for y in 6..26 {
        for x in 10..28 {
            let in_hole = (14..24).contains(&x) && (10..22).contains(&y);
            if !in_hole {
                img.put_pixel(x, y, black);
            }
        }
    }

    // Draw bold 'K': vertical stem [36..40) x [6..26) + upper and lower diagonals
    for y in 6..26 {
        for x in 36..40 {
            img.put_pixel(x, y, black);
        }
    }
    for step in 0..10u32 {
        let x_base = 40 + step;
        let y_upper = 15 - step;
        let y_lower = 16 + step;
        for dx in 0..4u32 {
            let x = x_base + dx;
            if x < 54 {
                img.put_pixel(x, y_upper, black);
                if y_upper + 1 < 26 {
                    img.put_pixel(x, y_upper + 1, black);
                }
                if y_lower < 26 {
                    img.put_pixel(x, y_lower, black);
                }
                if y_lower > 6 {
                    img.put_pixel(x, y_lower - 1, black);
                }
            }
        }
    }

    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|error| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to build test PNG: {error}"),
            )
        })?;
    Ok(out.into_inner())
}

#[derive(Deserialize)]
struct TencentApiEnvelope {
    #[serde(rename = "Response")]
    response: Option<TencentApiResponse>,
}

#[derive(Deserialize)]
struct TencentApiResponse {
    #[serde(rename = "TextDetections")]
    text_detections: Option<Vec<TencentTextDetection>>,
    #[serde(rename = "Error")]
    error: Option<TencentApiError>,
}

#[derive(Deserialize)]
struct TencentTextDetection {
    #[serde(rename = "DetectedText")]
    detected_text: Option<String>,
    #[serde(rename = "Confidence")]
    confidence: Option<f64>,
}

#[derive(Deserialize)]
struct TencentApiError {
    #[serde(rename = "Code")]
    code: String,
    #[serde(rename = "Message")]
    message: String,
}

fn map_tencent_error(code: &str, message: &str) -> OcrError {
    let mapped = if code.starts_with("AuthFailure")
        || code.contains("Signature")
        || code.contains("SecretId")
    {
        OcrErrorCode::AuthFailed
    } else if code.starts_with("RequestLimitExceeded")
        || code.starts_with("LimitExceeded")
        || code.starts_with("ResourceInsufficient")
        || code == "ResourceUnavailable.InArrears"
        || code == "ResourceUnavailable.NotExist"
        || code == "FailedOperation.ArrearsError"
    {
        OcrErrorCode::QuotaOrRateLimited
    } else if code == "FailedOperation.ImageNoText" || code == "FailedOperation.OcrFailed" {
        OcrErrorCode::EmptyText
    } else if code == "FailedOperation.DownLoadError"
        || code == "FailedOperation.DownLoadTimeoutError"
    {
        OcrErrorCode::Timeout
    } else {
        OcrErrorCode::InvalidResponse
    };
    OcrError::new(mapped, format!("{code}: {message}"))
}

fn parse_tencent_response(bytes: &[u8]) -> Result<OcrProviderOutput, OcrError> {
    let envelope: TencentApiEnvelope = serde_json::from_slice(bytes).map_err(|_| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Malformed Tencent Cloud OCR JSON response",
        )
    })?;
    let response = envelope.response.ok_or_else(|| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Missing Response object in Tencent Cloud OCR reply",
        )
    })?;
    if let Some(err) = response.error {
        return Err(map_tencent_error(&err.code, &err.message));
    }
    let detections = response.text_detections.ok_or_else(|| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Missing TextDetections in Tencent Cloud OCR reply",
        )
    })?;

    let mut lines = Vec::new();
    let mut conf_sum = 0.0f64;
    let mut conf_count = 0usize;
    for item in detections {
        if let Some(text) = item.detected_text {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                lines.push(trimmed.to_owned());
            }
        }
        if let Some(conf) = item.confidence {
            if conf.is_finite() {
                conf_sum += conf.clamp(0.0, 100.0);
                conf_count += 1;
            }
        }
    }

    let joined = lines.join("\n");
    if joined.trim().is_empty() {
        return Err(OcrError::new(
            OcrErrorCode::EmptyText,
            "No text detected in screenshot",
        ));
    }
    let confidence = if conf_count > 0 {
        Some((conf_sum / conf_count as f64).clamp(0.0, 100.0) as f32)
    } else {
        None
    };

    Ok(OcrProviderOutput {
        text: joined,
        confidence,
        truncated: false,
    })
}

pub(crate) struct TencentCloudProvider {
    credentials: TencentOcrCredentials,
    endpoint: String,
    host: String,
    https_only: bool,
    disable_proxy: bool,
    max_response_bytes: usize,
}

impl TencentCloudProvider {
    pub(crate) fn new(credentials: TencentOcrCredentials) -> Self {
        Self {
            credentials,
            endpoint: TENCENT_OCR_ENDPOINT.to_owned(),
            host: TENCENT_OCR_HOST.to_owned(),
            https_only: true,
            disable_proxy: false,
            max_response_bytes: MAX_RESPONSE_BYTES,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_endpoint(
        credentials: TencentOcrCredentials,
        endpoint: impl Into<String>,
        max_response_bytes: usize,
    ) -> Self {
        let endpoint = endpoint.into();
        let host = reqwest::Url::parse(&endpoint)
            .ok()
            .and_then(|url| {
                let host = url.host_str()?.to_owned();
                Some(match url.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host,
                })
            })
            .unwrap_or_else(|| TENCENT_OCR_HOST.to_owned());
        Self {
            credentials,
            endpoint,
            host,
            https_only: false,
            disable_proxy: true,
            max_response_bytes,
        }
    }

    fn build_client(&self) -> Result<reqwest::Client, OcrError> {
        let mut builder = reqwest::Client::builder()
            .user_agent(concat!("Lexique/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none());
        if self.https_only {
            builder = builder.https_only(true);
        }
        if self.disable_proxy {
            builder = builder.no_proxy();
        }
        builder.build().map_err(|error| {
            OcrError::new(
                OcrErrorCode::NetworkError,
                format!("HTTP client initialization failed: {error}"),
            )
        })
    }

    async fn call_api(
        &self,
        image_base64: String,
        prefs: &TencentCloudOcrPreferences,
        cancel: CancellationToken,
    ) -> Result<OcrProviderOutput, OcrError> {
        if cancel.is_cancelled() {
            return Err(OcrError::cancelled());
        }

        let (region, language, timeout) = validate_tencent_preferences(prefs)?;
        let action = match prefs.action {
            TencentCloudOcrAction::GeneralBasic => "GeneralBasicOCR",
            TencentCloudOcrAction::GeneralAccurate => "GeneralAccurateOCR",
        };

        let body_json = match prefs.action {
            TencentCloudOcrAction::GeneralBasic => serde_json::json!({
                "ImageBase64": image_base64,
                "LanguageType": language,
            }),
            TencentCloudOcrAction::GeneralAccurate => serde_json::json!({
                "ImageBase64": image_base64,
            }),
        };
        let payload = serde_json::to_vec(&body_json).map_err(|error| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to serialize OCR request: {error}"),
            )
        })?;

        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| OcrError::new(OcrErrorCode::InvalidResponse, "System clock error"))?
            .as_secs() as i64;

        let signature = sign_tc3(
            &self.credentials.secret_id,
            &self.credentials.secret_key,
            TENCENT_OCR_SERVICE,
            &self.host,
            action,
            timestamp,
            &payload,
            true,
        )?;

        let client = self.build_client()?;
        let deadline = tokio::time::Instant::now() + timeout;

        let request = client
            .post(&self.endpoint)
            .header(reqwest::header::CONTENT_TYPE, CONTENT_TYPE)
            .header(reqwest::header::HOST, &self.host)
            .header(reqwest::header::AUTHORIZATION, &signature.authorization)
            .header("X-TC-Action", action)
            .header("X-TC-Version", TENCENT_OCR_VERSION)
            .header("X-TC-Region", &region)
            .header("X-TC-Timestamp", timestamp.to_string())
            .body(payload);

        let mut response = tokio::select! {
            _ = cancel.cancelled() => return Err(OcrError::cancelled()),
            result = tokio::time::timeout_at(deadline, request.send()) => {
                match result {
                    Ok(Ok(response)) => response,
                    Ok(Err(error)) if error.is_timeout() => {
                        return Err(OcrError::new(OcrErrorCode::Timeout, "Tencent Cloud OCR request timed out"));
                    }
                    Ok(Err(error)) => {
                        return Err(OcrError::new(OcrErrorCode::NetworkError, format!("Tencent Cloud OCR network error: {error}")));
                    }
                    Err(_) => {
                        return Err(OcrError::new(OcrErrorCode::Timeout, "Tencent Cloud OCR request timed out"));
                    }
                }
            }
        };

        let status = response.status();
        if status.is_redirection() {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Unexpected redirect from Tencent Cloud OCR ({status})"),
            ));
        }

        let mut raw = Vec::new();
        loop {
            let chunk = tokio::select! {
                _ = cancel.cancelled() => return Err(OcrError::cancelled()),
                result = tokio::time::timeout_at(deadline, response.chunk()) => {
                    match result {
                        Ok(Ok(chunk)) => chunk,
                        Ok(Err(error)) if error.is_timeout() => {
                            return Err(OcrError::new(OcrErrorCode::Timeout, "Tencent Cloud OCR response timed out"));
                        }
                        Ok(Err(error)) => {
                            return Err(OcrError::new(OcrErrorCode::NetworkError, format!("Tencent Cloud OCR read error: {error}")));
                        }
                        Err(_) => {
                            return Err(OcrError::new(OcrErrorCode::Timeout, "Tencent Cloud OCR response timed out"));
                        }
                    }
                }
            };
            let Some(chunk) = chunk else {
                break;
            };
            if raw.len().saturating_add(chunk.len()) > self.max_response_bytes {
                return Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    "Tencent Cloud OCR response exceeded size limit",
                ));
            }
            raw.extend_from_slice(&chunk);
        }

        match status.as_u16() {
            200 => parse_tencent_response(&raw),
            401 | 403 => Err(OcrError::new(
                OcrErrorCode::AuthFailed,
                format!("Tencent Cloud OCR authentication failed (HTTP {status})"),
            )),
            429 => Err(OcrError::new(
                OcrErrorCode::QuotaOrRateLimited,
                "Tencent Cloud OCR rate limited (HTTP 429)",
            )),
            408 | 504 => Err(OcrError::new(
                OcrErrorCode::Timeout,
                format!("Tencent Cloud OCR gateway timeout (HTTP {status})"),
            )),
            _ => {
                // If Tencent returned a JSON Error envelope with a non-200 status, map its error code.
                if let Ok(envelope) = serde_json::from_slice::<TencentApiEnvelope>(&raw) {
                    if let Some(err) = envelope.response.and_then(|r| r.error) {
                        return Err(map_tencent_error(&err.code, &err.message));
                    }
                }
                Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("Unexpected HTTP status from Tencent Cloud OCR: {status}"),
                ))
            }
        }
    }

    pub(crate) async fn test_connection(
        &self,
        prefs: &TencentCloudOcrPreferences,
        cancel: CancellationToken,
    ) -> Result<TencentTestResult, OcrError> {
        let png = built_in_ok_png()?;
        let image_base64 = STANDARD.encode(&png);
        let started = Instant::now();
        let output = self.call_api(image_base64, prefs, cancel).await?;
        Ok(TencentTestResult {
            host: self.host.clone(),
            elapsed_ms: started.elapsed().as_millis() as u64,
            detected_text: output.text,
        })
    }
}

impl OcrProvider for TencentCloudProvider {
    fn engine_id(&self) -> OcrEngineId {
        OcrEngineId::TencentCloud
    }

    fn recognize<'a>(
        &'a self,
        image: &'a RgbaImage,
        preferences: &'a OcrPreferences,
        cancel: CancellationToken,
    ) -> OcrProviderFuture<'a> {
        Box::pin(async move {
            let image_base64 = encode_jpeg_base64(image)?;
            self.call_api(image_base64, &preferences.tencent_cloud, cancel)
                .await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translation_keyless::test_http::{Reply, Server};

    fn test_credentials() -> TencentOcrCredentials {
        TencentOcrCredentials {
            secret_id: concat!("AK", "ID", "z8krbsJ5yKBZQ", "pn74WFkmLPx3gnPhESA").into(),
            secret_key: concat!("Gu5t9xGARNpq86cd", "98joQYCN3CozkLsZ").into(),
        }
    }

    #[test]
    fn tc3_v3_signing_matches_official_tencent_cloud_vectors() {
        let payload = br#"{"Limit": 1, "Filters": [{"Values": ["\u672a\u547d\u540d"], "Name": "instance-name"}]}"#;
        let timestamp = 1_551_113_065;

        // Official vector with SignedHeaders = content-type;host
        let classic = sign_tc3(
            concat!("AK", "ID", "z8krbsJ5yKBZQ", "pn74WFkmLPx3gnPhESA"),
            concat!("Gu5t9xGARNpq86cd", "98joQYCN3CozkLsZ"),
            "cvm",
            "cvm.tencentcloudapi.com",
            "DescribeInstances",
            timestamp,
            payload,
            false,
        )
        .unwrap();
        assert_eq!(classic.date, "2019-02-25");
        assert_eq!(classic.credential_scope, "2019-02-25/cvm/tc3_request");
        assert_eq!(
            classic.hashed_payload,
            "35e9c5b0e3ae67532d3c9f17ead6c90222632e5b1ff7f6e89887f1398934f064"
        );
        assert_eq!(
            classic.hashed_canonical_request,
            "5ffe6a04c0664d6b969fab9a13bdab201d63ee709638e2749d62a09ca18d7031"
        );
        assert_eq!(
            classic.signature_hex,
            "af2d1cefa4fd6022b792739e247aada48c420588d650cee2e8f10285db19419c"
        );
        assert_eq!(
            classic.authorization,
            concat!(
                "TC3-HMAC-SHA256 Credential=",
                "AK",
                "ID",
                "z8krbsJ5yKBZQ",
                "pn74WFkmLPx3gnPhESA",
                "/2019-02-25/cvm/tc3_request, SignedHeaders=content-type;host, Signature=af2d1cefa4fd6022b792739e247aada48c420588d650cee2e8f10285db19419c"
            )
        );

        // Official vector with SignedHeaders = content-type;host;x-tc-action
        let with_action = sign_tc3(
            concat!("AK", "ID", "z8krbsJ5yKBZQ", "pn74WFkmLPx3gnPhESA"),
            concat!("Gu5t9xGARNpq86cd", "98joQYCN3CozkLsZ"),
            "cvm",
            "cvm.tencentcloudapi.com",
            "DescribeInstances",
            timestamp,
            payload,
            true,
        )
        .unwrap();
        assert_eq!(
            with_action.hashed_canonical_request,
            "7019a55be8395899b900fb5564e4200d984910f34794a27cb3fb7d10ff6a1e84"
        );
        assert_eq!(
            with_action.signature_hex,
            "8093f56adb598d6d6889711710ea08bebcd654c2f34422454842e0ce3517b2be"
        );
        assert_eq!(
            with_action.authorization,
            concat!(
                "TC3-HMAC-SHA256 Credential=",
                "AK",
                "ID",
                "z8krbsJ5yKBZQ",
                "pn74WFkmLPx3gnPhESA",
                "/2019-02-25/cvm/tc3_request, SignedHeaders=content-type;host;x-tc-action, Signature=8093f56adb598d6d6889711710ea08bebcd654c2f34422454842e0ce3517b2be"
            )
        );
    }

    #[test]
    fn jpeg_compression_scales_large_images_and_stays_under_two_mib_base64() {
        let mut big = RgbaImage::new(2400, 120);
        for (x, y, px) in big.enumerate_pixels_mut() {
            let v = ((x.wrapping_mul(31) ^ y.wrapping_mul(17)) & 0xff) as u8;
            *px = Rgba([v, v.wrapping_add(64), v.wrapping_add(128), 255]);
        }
        let b64 = encode_jpeg_base64(&big).unwrap();
        assert!(b64.len() < MAX_BASE64_BYTES);
        let decoded_bytes = STANDARD.decode(&b64).unwrap();
        assert_eq!(
            image::guess_format(&decoded_bytes).unwrap(),
            ImageFormat::Jpeg
        );
        let decoded = image::load_from_memory(&decoded_bytes).unwrap();
        assert_eq!(decoded.width(), 2048);
        assert_eq!(decoded.height(), 102);
    }

    #[test]
    fn built_in_ok_png_is_valid_64x32_high_contrast_png() {
        let png = built_in_ok_png().unwrap();
        assert_eq!(image::guess_format(&png).unwrap(), ImageFormat::Png);
        let decoded = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (64, 32));
        let black_pixels = decoded
            .pixels()
            .filter(|p| p.0[0] == 0 && p.0[1] == 0 && p.0[2] == 0)
            .count();
        let white_pixels = decoded
            .pixels()
            .filter(|p| p.0[0] == 255 && p.0[1] == 255 && p.0[2] == 255)
            .count();
        assert!(black_pixels > 100);
        assert!(white_pixels > 1000);
    }

    #[tokio::test]
    async fn loopback_recognize_supports_basic_and_accurate_tiers_with_reading_order_and_confidence()
     {
        let server = Server::new(
            "/",
            vec![
                Reply {
                    status: "200 OK",
                    headers: "Content-Type: application/json\r\n".into(),
                    body: r#"{"Response":{"TextDetections":[{"DetectedText":"Bonjour le monde","Confidence":98},{"DetectedText":"Deuxième ligne","Confidence":92}],"RequestId":"req-1"}}"#.into(),
                    release: None,
                },
                Reply {
                    status: "200 OK",
                    headers: "Content-Type: application/json\r\n".into(),
                    body: r#"{"Response":{"TextDetections":[{"DetectedText":"Précision"}],"RequestId":"req-2"}}"#.into(),
                    release: None,
                },
            ],
        );

        let provider = TencentCloudProvider::with_test_endpoint(
            test_credentials(),
            &server.endpoint,
            MAX_RESPONSE_BYTES,
        );
        let img = RgbaImage::from_pixel(32, 16, Rgba([255, 255, 255, 255]));
        let mut prefs = OcrPreferences::default();
        prefs.tencent_cloud.action = TencentCloudOcrAction::GeneralBasic;
        prefs.tencent_cloud.region = "ap-shanghai".into();
        prefs.tencent_cloud.language = "fre".into();

        let basic = provider
            .recognize(&img, &prefs, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(basic.text, "Bonjour le monde\nDeuxième ligne");
        assert_eq!(basic.confidence, Some(95.0));

        prefs.tencent_cloud.action = TencentCloudOcrAction::GeneralAccurate;
        let accurate = provider
            .recognize(&img, &prefs, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(accurate.text, "Précision");
        assert_eq!(accurate.confidence, None);

        let requests = server.worker.await.unwrap();
        assert_eq!(requests.len(), 2);

        let h0 = requests[0].headers.to_ascii_lowercase();
        assert!(h0.contains("x-tc-action: generalbasicocr"));
        assert!(h0.contains("x-tc-version: 2018-11-19"));
        assert!(h0.contains("x-tc-region: ap-shanghai"));
        assert!(h0.contains("authorization: tc3-hmac-sha256 credential="));
        assert!(h0.contains("signedheaders=content-type;host;x-tc-action"));
        let b0: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(b0["LanguageType"], "fre");
        assert!(b0["ImageBase64"].as_str().is_some_and(|s| !s.is_empty()));

        let h1 = requests[1].headers.to_ascii_lowercase();
        assert!(h1.contains("x-tc-action: generalaccurateocr"));
        let b1: serde_json::Value = serde_json::from_str(&requests[1].body).unwrap();
        assert!(b1.get("LanguageType").is_none());
    }

    #[tokio::test]
    async fn loopback_maps_tencent_errors_redirects_oversized_and_timeouts() {
        let (_hold_tx, hold_rx) = std::sync::mpsc::channel();
        let server = Server::new(
            "/",
            vec![
                Reply {
                    status: "200 OK",
                    headers: "Content-Type: application/json\r\n".into(),
                    body: r#"{"Response":{"Error":{"Code":"AuthFailure.SignatureFailure","Message":"Bad signature"},"RequestId":"r1"}}"#.into(),
                    release: None,
                },
                Reply {
                    status: "200 OK",
                    headers: "Content-Type: application/json\r\n".into(),
                    body: r#"{"Response":{"Error":{"Code":"RequestLimitExceeded","Message":"Too many requests"},"RequestId":"r2"}}"#.into(),
                    release: None,
                },
                Reply {
                    status: "200 OK",
                    headers: "Content-Type: application/json\r\n".into(),
                    body: r#"{"Response":{"TextDetections":[],"RequestId":"r3"}}"#.into(),
                    release: None,
                },
                Reply {
                    status: "302 Found",
                    headers: "Location: https://evil.example.com/\r\n".into(),
                    body: String::new(),
                    release: None,
                },
                Reply {
                    status: "200 OK",
                    headers: "Content-Type: application/json\r\n".into(),
                    body: "x".repeat(4096),
                    release: None,
                },
                Reply {
                    status: "200 OK",
                    headers: "Content-Type: application/json\r\n".into(),
                    body: r#"{"Response":{"TextDetections":[{"DetectedText":"Late"}]}}"#.into(),
                    release: Some(hold_rx),
                },
            ],
        );

        let provider =
            TencentCloudProvider::with_test_endpoint(test_credentials(), &server.endpoint, 1024);
        let img = RgbaImage::from_pixel(16, 16, Rgba([255, 255, 255, 255]));
        let mut prefs = OcrPreferences::default();
        prefs.tencent_cloud.timeout_seconds = 1;

        assert_eq!(
            provider
                .recognize(&img, &prefs, CancellationToken::new())
                .await
                .unwrap_err()
                .code,
            OcrErrorCode::AuthFailed
        );
        assert_eq!(
            provider
                .recognize(&img, &prefs, CancellationToken::new())
                .await
                .unwrap_err()
                .code,
            OcrErrorCode::QuotaOrRateLimited
        );
        assert_eq!(
            provider
                .recognize(&img, &prefs, CancellationToken::new())
                .await
                .unwrap_err()
                .code,
            OcrErrorCode::EmptyText
        );
        assert_eq!(
            provider
                .recognize(&img, &prefs, CancellationToken::new())
                .await
                .unwrap_err()
                .code,
            OcrErrorCode::InvalidResponse
        );
        assert_eq!(
            provider
                .recognize(&img, &prefs, CancellationToken::new())
                .await
                .unwrap_err()
                .code,
            OcrErrorCode::InvalidResponse
        );
        assert_eq!(
            provider
                .recognize(&img, &prefs, CancellationToken::new())
                .await
                .unwrap_err()
                .code,
            OcrErrorCode::Timeout
        );
        drop(_hold_tx);
    }

    #[tokio::test]
    async fn test_connection_sends_built_in_ok_png_and_honors_cancellation() {
        let server = Server::new(
            "/",
            vec![Reply {
                status: "200 OK",
                headers: "Content-Type: application/json\r\n".into(),
                body: r#"{"Response":{"TextDetections":[{"DetectedText":"OK","Confidence":99}],"RequestId":"r-ok"}}"#.into(),
                release: None,
            }],
        );
        let provider = TencentCloudProvider::with_test_endpoint(
            test_credentials(),
            &server.endpoint,
            MAX_RESPONSE_BYTES,
        );
        let prefs = TencentCloudOcrPreferences::default();

        let cancelled = CancellationToken::new();
        cancelled.cancel();
        assert_eq!(
            provider
                .test_connection(&prefs, cancelled)
                .await
                .unwrap_err()
                .code,
            OcrErrorCode::Cancelled
        );

        let result = provider
            .test_connection(&prefs, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(result.detected_text, "OK");

        let requests = server.worker.await.unwrap();
        assert_eq!(requests.len(), 1);
        let body: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
        let sent_bytes = STANDARD
            .decode(body["ImageBase64"].as_str().unwrap())
            .unwrap();
        assert_eq!(image::guess_format(&sent_bytes).unwrap(), ImageFormat::Png);
        let img = image::load_from_memory(&sent_bytes).unwrap();
        assert_eq!((img.width(), img.height()), (64, 32));
    }
}
