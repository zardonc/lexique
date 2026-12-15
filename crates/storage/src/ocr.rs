use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::StorageError;

pub const OCR_METADATA_KEY: &str = "ocr-preferences";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrEngineId {
    WebWorker,
    AppleVision,
    OnnxLocal,
    TencentCloud,
    AiVision,
}

impl OcrEngineId {
    pub fn platform_default() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::AppleVision
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self::WebWorker
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WebWorkerPsmMode {
    #[default]
    Auto,
    Block,
    SingleLine,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WebWorkerOcrPreferences {
    pub languages: String,
    pub upscale_small_images: bool,
    pub auto_invert_dark: bool,
    pub adaptive_threshold: bool,
    pub psm_mode: WebWorkerPsmMode,
    pub idle_timeout_minutes: u32,
}

impl Default for WebWorkerOcrPreferences {
    fn default() -> Self {
        Self {
            languages: "fra+eng".into(),
            upscale_small_images: true,
            auto_invert_dark: true,
            adaptive_threshold: false,
            psm_mode: WebWorkerPsmMode::Auto,
            idle_timeout_minutes: 10,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppleVisionRecognitionLevel {
    #[default]
    Accurate,
    Fast,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AppleVisionOcrPreferences {
    pub recognition_level: AppleVisionRecognitionLevel,
    pub uses_language_correction: bool,
    pub automatically_detects_language: bool,
    pub recognition_languages: Vec<String>,
}

impl Default for AppleVisionOcrPreferences {
    fn default() -> Self {
        Self {
            recognition_level: AppleVisionRecognitionLevel::Accurate,
            uses_language_correction: true,
            automatically_detects_language: true,
            recognition_languages: vec!["fr-FR".into(), "en-US".into(), "zh-Hans".into()],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OnnxModelTier {
    #[default]
    Mobile,
    Server,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OnnxLanguagePack {
    #[default]
    Latin,
    Ch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OnnxExecutionProvider {
    #[default]
    Cpu,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OnnxLocalOcrPreferences {
    pub tier: OnnxModelTier,
    pub language_pack: OnnxLanguagePack,
    pub threads: u32,
    pub idle_timeout_minutes: u32,
    pub execution_provider: OnnxExecutionProvider,
    pub active_runtime_version: Option<String>,
    pub active_pack_versions: BTreeMap<String, String>,
}

impl Default for OnnxLocalOcrPreferences {
    fn default() -> Self {
        Self {
            tier: OnnxModelTier::Mobile,
            language_pack: OnnxLanguagePack::Latin,
            threads: 0,
            idle_timeout_minutes: 10,
            execution_provider: OnnxExecutionProvider::Cpu,
            active_runtime_version: None,
            active_pack_versions: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TencentCloudOcrAction {
    #[default]
    GeneralBasic,
    GeneralAccurate,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TencentCloudOcrPreferences {
    pub action: TencentCloudOcrAction,
    pub region: String,
    pub language: String,
    pub timeout_seconds: u32,
}

impl Default for TencentCloudOcrPreferences {
    fn default() -> Self {
        Self {
            action: TencentCloudOcrAction::GeneralBasic,
            region: "ap-guangzhou".into(),
            language: "auto".into(),
            timeout_seconds: 15,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AiVisionOcrPreset {
    #[default]
    PlainText,
    StructuredMarkdown,
    FormulaLatex,
    TableMarkdown,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AiVisionOcrPreferences {
    pub profile_id: Option<String>,
    pub model_override: String,
    pub preset: AiVisionOcrPreset,
    pub custom_prompt: String,
    pub max_image_side: u32,
    pub jpeg_quality: u8,
    pub stream: bool,
    pub timeout_seconds: u32,
}

impl Default for AiVisionOcrPreferences {
    fn default() -> Self {
        Self {
            profile_id: None,
            model_override: String::new(),
            preset: AiVisionOcrPreset::PlainText,
            custom_prompt: String::new(),
            max_image_side: 2048,
            jpeg_quality: 85,
            stream: true,
            timeout_seconds: 30,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OcrPreferences {
    pub active_engine: OcrEngineId,
    pub auto_fallback_to_local: bool,
    pub merge_line_breaks: bool,
    pub web_worker: WebWorkerOcrPreferences,
    pub apple_vision: AppleVisionOcrPreferences,
    pub onnx_local: OnnxLocalOcrPreferences,
    pub tencent_cloud: TencentCloudOcrPreferences,
    pub ai_vision: AiVisionOcrPreferences,
}

impl Default for OcrPreferences {
    fn default() -> Self {
        Self {
            active_engine: OcrEngineId::platform_default(),
            auto_fallback_to_local: false,
            merge_line_breaks: false,
            web_worker: WebWorkerOcrPreferences::default(),
            apple_vision: AppleVisionOcrPreferences::default(),
            onnx_local: OnnxLocalOcrPreferences::default(),
            tencent_cloud: TencentCloudOcrPreferences::default(),
            ai_vision: AiVisionOcrPreferences::default(),
        }
    }
}

pub fn ocr_preferences(connection: &Connection) -> Result<OcrPreferences, StorageError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [OCR_METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    match value {
        Some(value) => serde_json::from_str(&value).map_err(|error| {
            StorageError::Invalid(format!("Invalid saved OCR preferences: {error}"))
        }),
        None => Ok(OcrPreferences::default()),
    }
}

pub fn set_ocr_preferences(
    connection: &Connection,
    preferences: &OcrPreferences,
) -> Result<(), StorageError> {
    connection.execute(
        "INSERT INTO app_metadata (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [OCR_METADATA_KEY, &serde_json::to_string(preferences)?],
    )?;
    Ok(())
}

pub fn preserve_ocr_preferences(
    source: &Connection,
    destination: &Connection,
) -> Result<(), StorageError> {
    let value: Option<String> = source
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [OCR_METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(value) = value {
        destination.execute(
            "INSERT INTO app_metadata (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [OCR_METADATA_KEY, &value],
        )?;
    } else {
        destination.execute(
            "DELETE FROM app_metadata WHERE key = ?1",
            [OCR_METADATA_KEY],
        )?;
    }
    Ok(())
}
