use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use cap_fs_ext::OpenOptionsFollowExt;
use cap_primitives::fs::FollowSymlinks;
use cap_std::fs::{Dir, OpenOptions};
use lexique_storage::{OcrPreferences, OnnxLanguagePack, OnnxModelTier};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::speech_cache;

use super::manager::{OcrError, OcrErrorCode, OcrManager};

pub const OCR_MODEL_PROGRESS_EVENT: &str = "ocr-model-progress";
pub const MAX_MANIFEST_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_EXPANDED_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_ARCHIVE_ENTRIES: usize = 1_000;

const MANIFEST_CACHE_FILE: &str = "manifest-cache.json";
const LOCKFILE_JSON: &str = include_str!("../../../../../resources/ocr-onnx/ocr-onnx-lock.json");
const RUNTIME_ATTRIBUTION_MD: &str =
    include_str!("../../../../../resources/ocr-onnx/licenses/ATTRIBUTION.md");
const REQUIRED_FRENCH_CHARS: &[&str] = &["é", "è", "ê", "ç", "œ", "’"];
const RUNTIME_LICENSE_FILES: &[&str] = &[
    "licenses/onnxruntime-LICENSE.txt",
    "licenses/ATTRIBUTION.md",
];
const MODEL_LICENSE_FILES: &[&str] = &[
    "licenses/rapidocr-LICENSE.txt",
    "licenses/paddleocr-LICENSE.txt",
    "licenses/ATTRIBUTION.md",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrOnnxItemKind {
    Runtime,
    Pack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrModelProgressPhase {
    Downloading,
    Verifying,
    Extracting,
    Switching,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrModelProgressEvent {
    pub item_id: String,
    pub kind: OcrOnnxItemKind,
    pub version: String,
    pub phase: OcrModelProgressPhase,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: u8,
    pub message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrManifestLicense {
    pub spdx: String,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrManifestRuntimeEntry {
    pub id: String,
    pub platform: String,
    pub version: String,
    pub min_app_version: String,
    #[serde(default)]
    pub file: Option<String>,
    pub size: u64,
    pub sha256: String,
    pub urls: Vec<String>,
    pub license: OcrManifestLicense,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrManifestPackEntry {
    pub id: String,
    pub tier: OnnxModelTier,
    pub language: OnnxLanguagePack,
    pub platform: String,
    pub version: String,
    pub min_app_version: String,
    #[serde(default)]
    pub file: Option<String>,
    pub size: u64,
    pub sha256: String,
    pub urls: Vec<String>,
    pub license: OcrManifestLicense,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrManifest {
    pub schema_version: u32,
    pub version: String,
    pub min_app_version: String,
    pub runtimes: Vec<OcrManifestRuntimeEntry>,
    pub packs: Vec<OcrManifestPackEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrOnnxItemStatus {
    pub id: String,
    pub kind: OcrOnnxItemKind,
    pub tier: Option<OnnxModelTier>,
    pub language: Option<OnnxLanguagePack>,
    pub installed_version: Option<String>,
    pub available_version: Option<String>,
    pub update_available: bool,
    pub size: Option<u64>,
    pub download_available: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrOnnxStatus {
    pub platform: String,
    pub manifest_version: Option<String>,
    pub manifest_cached: bool,
    pub runtime: OcrOnnxItemStatus,
    pub packs: Vec<OcrOnnxItemStatus>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ManifestCache {
    etag: Option<String>,
    manifest: OcrManifest,
}

#[derive(Deserialize)]
struct Lockfile {
    min_app_version: String,
    runtimes: BTreeMap<String, LockfileRuntime>,
    packs: BTreeMap<String, LockfilePack>,
}

#[derive(Deserialize)]
struct LockfileRuntime {
    version: String,
    sha256: String,
    #[serde(default)]
    library_member: Option<String>,
    #[serde(default)]
    license_member: Option<String>,
}

#[derive(Deserialize)]
struct LockfilePack {
    version: String,
    files: BTreeMap<String, LockfileFile>,
}

#[derive(Clone, Deserialize)]
struct LockfileFile {
    sha256: String,
    #[serde(default)]
    optional: bool,
}

#[derive(Default)]
pub struct OcrModelDownloads {
    active: Mutex<HashMap<String, CancellationToken>>,
}

impl OcrModelDownloads {
    pub fn begin(&self, id: &str) -> Result<CancellationToken, OcrError> {
        let mut guard = self.active.lock().map_err(|_| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                "Model download registry is unavailable",
            )
        })?;
        if guard.contains_key(id) {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Download already in progress for {id}"),
            ));
        }
        let token = CancellationToken::new();
        guard.insert(id.to_string(), token.clone());
        Ok(token)
    }

    pub fn cancel(&self, id: Option<&str>) -> bool {
        let Ok(mut guard) = self.active.lock() else {
            return false;
        };
        match id {
            Some(target) => {
                if let Some(token) = guard.remove(target) {
                    token.cancel();
                    true
                } else {
                    false
                }
            }
            None => {
                if guard.is_empty() {
                    return false;
                }
                for (_, token) in guard.drain() {
                    token.cancel();
                }
                true
            }
        }
    }

    pub fn finish(&self, id: &str) {
        if let Ok(mut guard) = self.active.lock() {
            guard.remove(id);
        }
    }
}

struct DownloadGuard<'a> {
    downloads: &'a OcrModelDownloads,
    id: String,
}

impl Drop for DownloadGuard<'_> {
    fn drop(&mut self) {
        self.downloads.finish(&self.id);
    }
}

pub fn pack_id_for(tier: OnnxModelTier, language: OnnxLanguagePack) -> &'static str {
    match (tier, language) {
        (OnnxModelTier::Mobile, OnnxLanguagePack::Latin) => "rapidocr-latin-mobile",
        (OnnxModelTier::Mobile, OnnxLanguagePack::Ch) => "rapidocr-ch-mobile",
        (OnnxModelTier::Server, OnnxLanguagePack::Latin) => "paddleocr-latin-server",
        (OnnxModelTier::Server, OnnxLanguagePack::Ch) => "paddleocr-ch-server",
    }
}

pub fn canonical_packs() -> &'static [(&'static str, OnnxModelTier, OnnxLanguagePack)] {
    &[
        (
            "rapidocr-latin-mobile",
            OnnxModelTier::Mobile,
            OnnxLanguagePack::Latin,
        ),
        (
            "rapidocr-ch-mobile",
            OnnxModelTier::Mobile,
            OnnxLanguagePack::Ch,
        ),
        (
            "paddleocr-latin-server",
            OnnxModelTier::Server,
            OnnxLanguagePack::Latin,
        ),
        (
            "paddleocr-ch-server",
            OnnxModelTier::Server,
            OnnxLanguagePack::Ch,
        ),
    ]
}

pub fn current_platform() -> Result<&'static str, String> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Ok("windows-x64"),
        ("macos", "aarch64") => Ok("macos-arm64"),
        ("macos", "x86_64") => Ok("macos-x64"),
        _ => Err("Local ONNX OCR is not supported on this platform".into()),
    }
}

pub fn runtime_id_for_platform(platform: &str) -> Result<String, String> {
    let _ = runtime_library_name(platform)?;
    Ok(format!("onnxruntime-{platform}"))
}

pub fn runtime_library_name(platform: &str) -> Result<&'static str, String> {
    match platform {
        "windows-x64" => Ok("onnxruntime.dll"),
        "macos-arm64" | "macos-x64" => Ok("libonnxruntime.dylib"),
        _ => Err(format!("Unsupported ONNX runtime platform: {platform}")),
    }
}

pub fn default_manifest_urls() -> Vec<String> {
    if let Some(raw) = option_env!("LEXIQUE_OCR_MANIFEST_URLS") {
        let urls: Vec<String> = raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        if !urls.is_empty() {
            return urls;
        }
    }
    vec![
        "https://github.com/zardonc/lexique/releases/download/ocr-onnx-v1/manifest.json".into(),
        "https://raw.githubusercontent.com/zardonc/lexique/main/resources/ocr-onnx/manifest.json"
            .into(),
    ]
}

pub(crate) fn validate_safe_segment(value: &str, label: &str) -> Result<(), OcrError> {
    if value.is_empty()
        || value.len() > 128
        || value.starts_with('.')
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Invalid {label}: {value}"),
        ));
    }
    Ok(())
}

mod manifest;
use manifest::{
    effective_min_app_version, ensure_app_compatible, http_client, read_manifest_cache,
    validate_sha256_hex,
};
pub use manifest::{fetch_manifest_with_maintenance, validate_manifest};

mod archive;
pub use archive::extract_verified_archive;
use archive::{
    RuntimeExtractionMode, extract_upstream_runtime_archive, verify_staged_lockfile_hashes,
};

mod download;
pub use download::download_and_install_with_maintenance;
use download::{make_progress, sha256_file};

mod state;
pub use state::{
    delete_item, import_local_zip, is_active_onnx_ready_on_disk, local_status, resolve_active_pack,
    resolve_active_runtime,
};
use state::{open_ocr_resources_dir, open_ocr_subdir_if_present, stage_publish_and_switch};

#[cfg(test)]
mod tests;
