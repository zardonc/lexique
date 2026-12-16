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

fn validate_sha256_hex(value: &str, label: &str) -> Result<String, OcrError> {
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Invalid SHA-256 for {label}"),
        ));
    }
    Ok(value.to_ascii_lowercase())
}

fn validate_download_url(url: &str, allow_http_loopback: bool) -> Result<(), OcrError> {
    if url.is_empty() || url.len() > 2048 || url.chars().any(char::is_control) {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Invalid download URL",
        ));
    }
    if url.starts_with("https://") && url.len() > "https://".len() {
        return Ok(());
    }
    #[cfg(test)]
    if allow_http_loopback && url.starts_with("http://127.0.0.1:") {
        return Ok(());
    }
    let _ = allow_http_loopback;
    Err(OcrError::new(
        OcrErrorCode::InvalidResponse,
        format!("Download URL must use HTTPS: {url}"),
    ))
}

pub fn validate_member_path(name: &str) -> Result<PathBuf, OcrError> {
    if name.is_empty()
        || name.contains(['\\', ':'])
        || name.starts_with('/')
        || name
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Invalid OCR archive path: {name}"),
        ));
    }
    let path = Path::new(name);
    let mut components = path.components().peekable();
    if components.peek().is_none() {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Empty OCR archive entry",
        ));
    }
    if !components.all(|c| matches!(c, Component::Normal(_))) {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("OCR archive path traversal rejected: {name}"),
        ));
    }
    Ok(path.to_path_buf())
}

fn check_required_staged_files(
    staged: &Dir,
    kind: OcrOnnxItemKind,
    platform: &str,
    language: Option<OnnxLanguagePack>,
) -> Result<(), OcrError> {
    match kind {
        OcrOnnxItemKind::Runtime => {
            let lib = runtime_library_name(platform)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
            for required in std::iter::once(lib).chain(RUNTIME_LICENSE_FILES.iter().copied()) {
                if !staged.metadata(required).is_ok_and(|m| m.is_file()) {
                    return Err(OcrError::new(
                        OcrErrorCode::InvalidResponse,
                        format!("Incomplete ONNX runtime archive: missing {required}"),
                    ));
                }
            }
        }
        OcrOnnxItemKind::Pack => {
            for required in ["det.onnx", "rec.onnx", "keys.txt"]
                .into_iter()
                .chain(MODEL_LICENSE_FILES.iter().copied())
            {
                if !staged.metadata(required).is_ok_and(|m| m.is_file()) {
                    return Err(OcrError::new(
                        OcrErrorCode::InvalidResponse,
                        format!("Incomplete ONNX model pack archive: missing {required}"),
                    ));
                }
            }
            if language == Some(OnnxLanguagePack::Latin) {
                let mut options = OpenOptions::new();
                options.read(true).follow(FollowSymlinks::No);
                let mut file = staged
                    .open_with("keys.txt", &options)
                    .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
                let mut content = String::new();
                file.read_to_string(&mut content).map_err(|e| {
                    OcrError::new(
                        OcrErrorCode::InvalidResponse,
                        format!("Invalid keys.txt encoding: {e}"),
                    )
                })?;
                let lines: HashSet<&str> = content.lines().collect();
                let missing: Vec<&str> = REQUIRED_FRENCH_CHARS
                    .iter()
                    .copied()
                    .filter(|ch| !lines.contains(ch))
                    .collect();
                if !missing.is_empty() {
                    return Err(OcrError::new(
                        OcrErrorCode::InvalidResponse,
                        format!("Latin keys.txt missing French characters: {missing:?}"),
                    ));
                }
            }
        }
    }
    Ok(())
}

pub fn extract_verified_archive(
    archive_file: &std::fs::File,
    staged: &Dir,
    kind: OcrOnnxItemKind,
    platform: &str,
    language: Option<OnnxLanguagePack>,
    max_expanded: u64,
) -> Result<(), OcrError> {
    let mut reader = archive_file
        .try_clone()
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    reader
        .seek(SeekFrom::Start(0))
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Invalid OCR archive ZIP: {e}"),
        )
    })?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Too many entries in OCR archive",
        ));
    }
    let mut total = 0u64;
    let mut seen = HashSet::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        let raw_name = entry
            .name()
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?
            .into_owned();
        let trimmed = raw_name.trim_end_matches('/');
        if trimmed.is_empty() && entry.is_dir() {
            continue;
        }
        let relative = validate_member_path(trimmed)?;
        if !seen.insert(relative.to_string_lossy().to_ascii_lowercase()) {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Duplicate OCR archive entry: {trimmed}"),
            ));
        }
        if entry.is_symlink()
            || entry.unix_mode().is_some_and(|mode| {
                let file_type = mode & 0o170000;
                file_type != 0 && file_type != if entry.is_dir() { 0o040000 } else { 0o100000 }
            })
        {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Archive links and special files are forbidden: {trimmed}"),
            ));
        }
        total = total.checked_add(entry.size()).ok_or_else(|| {
            OcrError::new(OcrErrorCode::InvalidResponse, "OCR archive size overflow")
        })?;
        if total > max_expanded {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                "Expanded OCR archive exceeds size limit",
            ));
        }
        let mut directory = staged
            .try_clone()
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        let parents = if entry.is_dir() {
            relative.as_path()
        } else {
            relative.parent().ok_or_else(|| {
                OcrError::new(OcrErrorCode::InvalidResponse, "Invalid archive file path")
            })?
        };
        for component in parents.components() {
            let Component::Normal(segment) = component else {
                return Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    "Invalid archive directory component",
                ));
            };
            let segment_str = segment.to_str().ok_or_else(|| {
                OcrError::new(OcrErrorCode::InvalidResponse, "Non-UTF8 OCR archive path")
            })?;
            directory = speech_cache::create_child(&directory, segment_str)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
        }
        if entry.is_dir() {
            continue;
        }
        let file_name = relative.file_name().ok_or_else(|| {
            OcrError::new(OcrErrorCode::InvalidResponse, "Invalid archive filename")
        })?;
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create_new(true)
            .follow(FollowSymlinks::No);
        let mut out = directory
            .open_with(file_name, &options)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        let expected_size = entry.size();
        let copied = std::io::copy(&mut entry.by_ref().take(expected_size + 1), &mut out)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        if copied != expected_size {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                "OCR archive entry size mismatch",
            ));
        }
        out.flush()
            .and_then(|_| out.sync_all())
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        #[cfg(unix)]
        {
            use cap_std::fs::PermissionsExt;
            let mode = if entry.unix_mode().is_some_and(|m| m & 0o111 != 0) {
                0o755
            } else {
                0o644
            };
            out.set_permissions(cap_std::fs::Permissions::from_mode(mode))
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        }
    }
    check_required_staged_files(staged, kind, platform, language)
}

pub fn ocr_resources_path(database: &Path) -> Result<PathBuf, String> {
    let audio = speech_cache::managed_audio_directory(database)?;
    Ok(audio
        .parent()
        .and_then(Path::parent)
        .ok_or("Invalid application data directory")?
        .join("resources/ocr"))
}

fn open_ocr_resources_dir(database: &Path) -> Result<Dir, String> {
    let data = speech_cache::data_directory(database)?;
    let resources = speech_cache::create_child(&data, "resources")?;
    speech_cache::create_child(&resources, "ocr")
}

fn open_ocr_subdir_if_present(ocr_dir: &Dir, name: &str) -> Result<Option<Dir>, String> {
    match ocr_dir.symlink_metadata(name) {
        Ok(meta) => {
            if !meta.is_dir() || meta.file_type().is_symlink() {
                return Err(format!("Unsafe OCR resource directory: {name}"));
            }
            speech_cache::create_child(ocr_dir, name).map(Some)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

pub fn validate_manifest(
    manifest: &OcrManifest,
    allow_http_loopback: bool,
) -> Result<(), OcrError> {
    if manifest.schema_version != 1 {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!(
                "Unsupported OCR manifest schema_version: {}",
                manifest.schema_version
            ),
        ));
    }
    if manifest.version.trim().is_empty() || manifest.min_app_version.trim().is_empty() {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "OCR manifest requires version and min_app_version",
        ));
    }
    for rt in &manifest.runtimes {
        validate_safe_segment(&rt.id, "runtime id")?;
        validate_safe_segment(&rt.version, "runtime version")?;
        let _ = runtime_library_name(&rt.platform)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
        validate_sha256_hex(&rt.sha256, &rt.id)?;
        if rt.size == 0 || rt.size > MAX_ARCHIVE_BYTES {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Invalid archive size for runtime {}", rt.id),
            ));
        }
        if rt.urls.is_empty() {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Runtime {} has no download URLs", rt.id),
            ));
        }
        for url in &rt.urls {
            validate_download_url(url, allow_http_loopback)?;
        }
        if rt.license.spdx.trim().is_empty() || rt.license.files.is_empty() {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Runtime {} missing license metadata", rt.id),
            ));
        }
    }
    for pack in &manifest.packs {
        validate_safe_segment(&pack.id, "pack id")?;
        validate_safe_segment(&pack.version, "pack version")?;
        validate_sha256_hex(&pack.sha256, &pack.id)?;
        if pack.size == 0 || pack.size > MAX_ARCHIVE_BYTES {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Invalid archive size for pack {}", pack.id),
            ));
        }
        if pack.urls.is_empty() {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Pack {} has no download URLs", pack.id),
            ));
        }
        for url in &pack.urls {
            validate_download_url(url, allow_http_loopback)?;
        }
        if pack.license.spdx.trim().is_empty() || pack.license.files.is_empty() {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Pack {} missing license metadata", pack.id),
            ));
        }
    }
    Ok(())
}

fn read_manifest_cache(ocr_dir: &Dir) -> Option<ManifestCache> {
    let tmp = open_ocr_subdir_if_present(ocr_dir, ".tmp").ok()??;
    let meta = tmp.symlink_metadata(MANIFEST_CACHE_FILE).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_MANIFEST_BYTES as u64 {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let file = tmp.open_with(MANIFEST_CACHE_FILE, &options).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_MANIFEST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn write_manifest_cache(ocr_dir: &Dir, cache: &ManifestCache) -> Result<(), OcrError> {
    let tmp = speech_cache::create_child(ocr_dir, ".tmp")
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let payload = serde_json::to_vec_pretty(cache)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    let staging_name = format!(
        ".manifest-cache-{}-{}.tmp",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    let mut file = tmp
        .open_with(&staging_name, &options)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    file.write_all(&payload)
        .and_then(|_| file.flush())
        .and_then(|_| file.sync_all())
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    drop(file);
    let _ = tmp.remove_file(MANIFEST_CACHE_FILE);
    tmp.rename(&staging_name, &tmp, MANIFEST_CACHE_FILE)
        .map_err(|e| {
            let _ = tmp.remove_file(&staging_name);
            OcrError::new(OcrErrorCode::InvalidResponse, e.to_string())
        })?;
    Ok(())
}

fn http_client(allow_http_loopback: bool, timeout_secs: u64) -> Result<reqwest::Client, OcrError> {
    #[cfg(not(test))]
    let https_only = {
        let _ = allow_http_loopback;
        true
    };
    #[cfg(test)]
    let https_only = !allow_http_loopback;

    reqwest::Client::builder()
        .https_only(https_only)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| OcrError::new(OcrErrorCode::NetworkError, e.to_string()))
}

pub async fn fetch_manifest(
    database: &Path,
    manifest_urls: &[String],
    cancel: CancellationToken,
    allow_http_loopback: bool,
) -> Result<OcrManifest, OcrError> {
    fetch_manifest_with_maintenance(database, manifest_urls, None, cancel, allow_http_loopback)
        .await
}

pub async fn fetch_manifest_with_maintenance(
    database: &Path,
    manifest_urls: &[String],
    maintenance: Option<&crate::maintenance::MaintenanceCoordinator>,
    cancel: CancellationToken,
    allow_http_loopback: bool,
) -> Result<OcrManifest, OcrError> {
    if let Some(coordinator) = maintenance {
        let _check = coordinator
            .admit()
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    }
    if manifest_urls.is_empty() {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "No OCR manifest URLs configured",
        ));
    }
    for url in manifest_urls {
        validate_download_url(url, allow_http_loopback)?;
    }
    let ocr_dir = open_ocr_resources_dir(database)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let cached = read_manifest_cache(&ocr_dir);
    let cached_etag = cached.as_ref().and_then(|c| c.etag.clone());
    let client = http_client(allow_http_loopback, 60)?;

    let mut last_error = String::from("Failed to fetch OCR model manifest");
    for url in manifest_urls {
        if cancel.is_cancelled() {
            return Err(OcrError::cancelled());
        }
        let mut req = client.get(url);
        if let Some(etag) = &cached_etag {
            req = req.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        let response = tokio::select! {
            _ = cancel.cancelled() => return Err(OcrError::cancelled()),
            res = req.send() => res,
        };
        let mut response = match response {
            Ok(resp) => resp,
            Err(err) => {
                last_error = format!("Manifest request failed for {url}: {err}");
                continue;
            }
        };
        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            if let Some(ref existing) = cached
                && validate_manifest(&existing.manifest, allow_http_loopback).is_ok()
            {
                return Ok(existing.manifest.clone());
            }
            last_error =
                format!("Received 304 Not Modified without a valid cached manifest from {url}");
            continue;
        }
        if !response.status().is_success() {
            last_error = format!("Manifest server returned {} for {url}", response.status());
            continue;
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_MANIFEST_BYTES as u64)
        {
            last_error = format!("Manifest exceeds size limit from {url}");
            continue;
        }
        let etag = response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(ToOwned::to_owned);
        let mut bytes = Vec::new();
        let mut stream_failed = false;
        loop {
            let next = tokio::select! {
                _ = cancel.cancelled() => return Err(OcrError::cancelled()),
                chunk = response.chunk() => chunk,
            };
            match next {
                Ok(Some(chunk)) => {
                    if bytes.len() + chunk.len() > MAX_MANIFEST_BYTES {
                        last_error = format!("Manifest exceeded size cap from {url}");
                        stream_failed = true;
                        break;
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(err) => {
                    last_error = format!("Manifest stream failed for {url}: {err}");
                    stream_failed = true;
                    break;
                }
            }
        }
        if stream_failed {
            continue;
        }
        let manifest: OcrManifest = match serde_json::from_slice(&bytes) {
            Ok(parsed) => parsed,
            Err(err) => {
                last_error = format!("Invalid manifest JSON from {url}: {err}");
                continue;
            }
        };
        if let Err(err) = validate_manifest(&manifest, allow_http_loopback) {
            last_error = err.message;
            continue;
        }
        let _write_admission = match maintenance {
            Some(coordinator) => Some(
                coordinator
                    .admit()
                    .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?,
            ),
            None => None,
        };
        let _lock = speech_cache::lock(&ocr_dir)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
        write_manifest_cache(
            &ocr_dir,
            &ManifestCache {
                etag,
                manifest: manifest.clone(),
            },
        )?;
        return Ok(manifest);
    }
    Err(OcrError::new(OcrErrorCode::NetworkError, last_error))
}

fn sha256_file(file: &mut std::fs::File) -> Result<String, OcrError> {
    file.seek(SeekFrom::Start(0))
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buf)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buf[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn progress_percent(downloaded: u64, total: Option<u64>) -> u8 {
    match total {
        Some(t) if t > 0 => ((downloaded.min(t) * 100) / t) as u8,
        _ => 0,
    }
}

fn make_progress(
    item_id: &str,
    kind: OcrOnnxItemKind,
    version: &str,
    phase: OcrModelProgressPhase,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    message: Option<String>,
) -> OcrModelProgressEvent {
    let percent = match phase {
        OcrModelProgressPhase::Completed => 100,
        OcrModelProgressPhase::Verifying
        | OcrModelProgressPhase::Extracting
        | OcrModelProgressPhase::Switching => 100,
        _ => progress_percent(downloaded_bytes, total_bytes),
    };
    OcrModelProgressEvent {
        item_id: item_id.to_string(),
        kind,
        version: version.to_string(),
        phase,
        downloaded_bytes,
        total_bytes,
        percent,
        message,
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_archive_to_part(
    ocr_dir: &Dir,
    kind: OcrOnnxItemKind,
    item_id: &str,
    version: &str,
    urls: &[String],
    expected_size: u64,
    expected_sha256: &str,
    cancel: CancellationToken,
    allow_http_loopback: bool,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<(String, std::fs::File), OcrError> {
    if expected_size == 0 || expected_size > MAX_ARCHIVE_BYTES {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Requested archive exceeds download size limit",
        ));
    }
    let expected_hash = validate_sha256_hex(expected_sha256, item_id)?;
    let tmp = speech_cache::create_child(ocr_dir, ".tmp")
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let part_name = format!("{item_id}-{version}.zip.part");
    let mut open_opts = OpenOptions::new();
    open_opts
        .read(true)
        .write(true)
        .create(true)
        .follow(FollowSymlinks::No);
    let mut part_file = tmp
        .open_with(&part_name, &open_opts)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?
        .into_std();

    let mut existing_len = part_file
        .metadata()
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?
        .len();
    if existing_len > expected_size || existing_len > MAX_ARCHIVE_BYTES {
        part_file
            .set_len(0)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        existing_len = 0;
    }

    if existing_len == expected_size {
        emit(make_progress(
            item_id,
            kind,
            version,
            OcrModelProgressPhase::Verifying,
            existing_len,
            Some(expected_size),
            None,
        ));
        if sha256_file(&mut part_file)? == expected_hash {
            return Ok((part_name, part_file));
        }
        part_file
            .set_len(0)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    }

    let client = http_client(allow_http_loopback, 600)?;
    let mut last_error = format!("Download failed for {item_id}");
    let mut completed_download = false;

    for url in urls {
        if cancel.is_cancelled() {
            emit(make_progress(
                item_id,
                kind,
                version,
                OcrModelProgressPhase::Cancelled,
                part_file.metadata().map(|m| m.len()).unwrap_or(0),
                Some(expected_size),
                None,
            ));
            return Err(OcrError::cancelled());
        }
        let mut resume_from = part_file
            .metadata()
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?
            .len();
        if resume_from >= expected_size {
            part_file
                .set_len(0)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
            resume_from = 0;
        }
        let mut request = client.get(url);
        if resume_from > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={resume_from}-"));
        }
        let response = tokio::select! {
            _ = cancel.cancelled() => {
                emit(make_progress(
                    item_id, kind, version, OcrModelProgressPhase::Cancelled,
                    resume_from, Some(expected_size), None,
                ));
                return Err(OcrError::cancelled());
            }
            res = request.send() => res,
        };
        let mut response = match response {
            Ok(resp) => resp,
            Err(err) => {
                last_error = format!("Download request failed for {url}: {err}");
                continue;
            }
        };
        let status = response.status();
        let mut downloaded = if status == reqwest::StatusCode::PARTIAL_CONTENT && resume_from > 0 {
            if let Some(range) = response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                && !range.starts_with(&format!("bytes {resume_from}-"))
            {
                last_error = format!("Unexpected Content-Range header '{range}' from {url}");
                continue;
            }
            part_file
                .seek(SeekFrom::End(0))
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
            resume_from
        } else if status == reqwest::StatusCode::OK {
            part_file
                .set_len(0)
                .and_then(|_| part_file.seek(SeekFrom::Start(0)))
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
            0
        } else {
            last_error = format!("Download server returned {status} for {url}");
            continue;
        };

        if response
            .content_length()
            .is_some_and(|len| downloaded.saturating_add(len) > MAX_ARCHIVE_BYTES)
        {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                "Download exceeds maximum allowed archive size",
            ));
        }

        let mut last_percent = progress_percent(downloaded, Some(expected_size));
        let mut last_emit = Instant::now();
        emit(make_progress(
            item_id,
            kind,
            version,
            OcrModelProgressPhase::Downloading,
            downloaded,
            Some(expected_size),
            None,
        ));

        let mut stream_err = None;
        loop {
            let chunk = tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = part_file.flush();
                    emit(make_progress(
                        item_id, kind, version, OcrModelProgressPhase::Cancelled,
                        downloaded, Some(expected_size), None,
                    ));
                    return Err(OcrError::cancelled());
                }
                next = response.chunk() => next,
            };
            match chunk {
                Ok(Some(bytes)) => {
                    if downloaded.saturating_add(bytes.len() as u64) > MAX_ARCHIVE_BYTES {
                        let _ = tmp.remove_file(&part_name);
                        return Err(OcrError::new(
                            OcrErrorCode::InvalidResponse,
                            "Download exceeded maximum archive size",
                        ));
                    }
                    part_file
                        .write_all(&bytes)
                        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
                    downloaded += bytes.len() as u64;
                    let pct = progress_percent(downloaded, Some(expected_size));
                    if pct != last_percent || last_emit.elapsed() >= Duration::from_millis(100) {
                        last_percent = pct;
                        last_emit = Instant::now();
                        emit(make_progress(
                            item_id,
                            kind,
                            version,
                            OcrModelProgressPhase::Downloading,
                            downloaded,
                            Some(expected_size),
                            None,
                        ));
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    stream_err = Some(format!("Download interrupted for {url}: {err}"));
                    break;
                }
            }
        }
        let _ = part_file.flush();
        if let Some(err) = stream_err {
            last_error = err;
            continue;
        }
        part_file
            .sync_all()
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        completed_download = true;
        break;
    }

    if !completed_download {
        emit(make_progress(
            item_id,
            kind,
            version,
            OcrModelProgressPhase::Failed,
            part_file.metadata().map(|m| m.len()).unwrap_or(0),
            Some(expected_size),
            Some(last_error.clone()),
        ));
        return Err(OcrError::new(OcrErrorCode::NetworkError, last_error));
    }

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }

    let final_size = part_file
        .metadata()
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?
        .len();
    emit(make_progress(
        item_id,
        kind,
        version,
        OcrModelProgressPhase::Verifying,
        final_size,
        Some(expected_size),
        None,
    ));
    let actual_hash = sha256_file(&mut part_file)?;
    if actual_hash != expected_hash {
        drop(part_file);
        let _ = tmp.remove_file(&part_name);
        let msg = format!(
            "SHA-256 checksum mismatch for {item_id} v{version}: expected {expected_hash}, got {actual_hash}"
        );
        emit(make_progress(
            item_id,
            kind,
            version,
            OcrModelProgressPhase::Failed,
            final_size,
            Some(expected_size),
            Some(msg.clone()),
        ));
        return Err(OcrError::new(OcrErrorCode::ChecksumMismatch, msg));
    }

    Ok((part_name, part_file))
}

fn verify_staged_lockfile_hashes(
    staged: &Dir,
    expected_files: &BTreeMap<String, LockfileFile>,
) -> Result<(), OcrError> {
    for (name, spec) in expected_files {
        let exists = staged.metadata(name).is_ok_and(|m| m.is_file());
        if !exists {
            if spec.optional {
                continue;
            }
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Missing required model file in archive: {name}"),
            ));
        }
        let mut options = OpenOptions::new();
        options.read(true).follow(FollowSymlinks::No);
        let mut file = staged
            .open_with(name, &options)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?
            .into_std();
        let actual = sha256_file(&mut file)?;
        let expected = validate_sha256_hex(&spec.sha256, name)?;
        if actual != expected {
            return Err(OcrError::new(
                OcrErrorCode::ChecksumMismatch,
                format!("Model file {name} SHA-256 mismatch: expected {expected}, got {actual}"),
            ));
        }
    }
    Ok(())
}

fn extract_upstream_runtime_archive(
    archive_file: &std::fs::File,
    staged: &Dir,
    platform: &str,
    library_member: &str,
    license_member: &str,
    max_expanded: u64,
) -> Result<(), OcrError> {
    let lib_name = runtime_library_name(platform)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let expected_lib = validate_member_path(library_member)?;
    let expected_lic = validate_member_path(license_member)?;

    let mut reader = archive_file
        .try_clone()
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    reader
        .seek(SeekFrom::Start(0))
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Invalid upstream ONNX runtime ZIP: {e}"),
        )
    })?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Too many entries in OCR archive",
        ));
    }

    let licenses_dir = speech_cache::create_child(staged, "licenses")
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let mut total = 0u64;
    let mut found_lib = false;
    let mut found_lic = false;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        let raw_name = entry
            .name()
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?
            .into_owned();
        let trimmed = raw_name.trim_end_matches('/');
        if entry.is_dir() {
            continue;
        }
        let Ok(relative) = validate_member_path(trimmed) else {
            continue;
        };
        let target = if relative == expected_lib && !found_lib {
            found_lib = true;
            Some((staged, lib_name, true))
        } else if relative == expected_lic && !found_lic {
            found_lic = true;
            Some((&licenses_dir, "onnxruntime-LICENSE.txt", false))
        } else {
            None
        };
        let Some((dest_dir, dest_name, executable)) = target else {
            continue;
        };
        if entry.is_symlink()
            || entry.unix_mode().is_some_and(|mode| {
                let file_type = mode & 0o170000;
                file_type != 0 && file_type != 0o100000
            })
        {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Archive links and special files are forbidden: {trimmed}"),
            ));
        }
        total = total.checked_add(entry.size()).ok_or_else(|| {
            OcrError::new(OcrErrorCode::InvalidResponse, "OCR archive size overflow")
        })?;
        if total > max_expanded {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                "Expanded OCR archive exceeds size limit",
            ));
        }
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create_new(true)
            .follow(FollowSymlinks::No);
        let mut out = dest_dir
            .open_with(dest_name, &options)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        let expected_size = entry.size();
        let copied = std::io::copy(&mut entry.by_ref().take(expected_size + 1), &mut out)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        if copied != expected_size {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                "OCR archive entry size mismatch",
            ));
        }
        out.flush()
            .and_then(|_| out.sync_all())
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        #[cfg(unix)]
        {
            use cap_std::fs::PermissionsExt;
            let mode = if executable { 0o755 } else { 0o644 };
            out.set_permissions(cap_std::fs::Permissions::from_mode(mode))
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        }
        #[cfg(not(unix))]
        let _ = executable;
    }

    if !found_lib || !found_lic {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!(
                "Upstream ONNX runtime ZIP missing required members ({library_member}, {license_member})"
            ),
        ));
    }

    let mut attr_opts = OpenOptions::new();
    attr_opts
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    let mut attr_file = licenses_dir
        .open_with("ATTRIBUTION.md", &attr_opts)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    attr_file
        .write_all(RUNTIME_ATTRIBUTION_MD.as_bytes())
        .and_then(|_| attr_file.flush())
        .and_then(|_| attr_file.sync_all())
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;

    check_required_staged_files(staged, OcrOnnxItemKind::Runtime, platform, None)
}

enum RuntimeExtractionMode<'a> {
    Packaged,
    Upstream {
        library_member: &'a str,
        license_member: &'a str,
    },
}

#[allow(clippy::too_many_arguments)]
fn stage_publish_and_switch(
    database: &Path,
    ocr_manager: &OcrManager,
    kind: OcrOnnxItemKind,
    item_id: &str,
    version: &str,
    platform: &str,
    language: Option<OnnxLanguagePack>,
    archive_file: &std::fs::File,
    lockfile_files: Option<&BTreeMap<String, LockfileFile>>,
    extraction_mode: RuntimeExtractionMode<'_>,
    cancel: Option<&CancellationToken>,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<(), OcrError> {
    validate_safe_segment(item_id, "item id")?;
    validate_safe_segment(version, "version")?;
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        return Err(OcrError::cancelled());
    }

    let archive_size = archive_file.metadata().map(|m| m.len()).unwrap_or(0);
    emit(make_progress(
        item_id,
        kind,
        version,
        OcrModelProgressPhase::Extracting,
        archive_size,
        Some(archive_size),
        None,
    ));

    let ocr_dir = open_ocr_resources_dir(database)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let tmp = speech_cache::create_child(&ocr_dir, ".tmp")
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let staging_name = format!(
        ".stage-{}-{}-{}",
        item_id,
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let staged = speech_cache::create_child(&tmp, &staging_name)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;

    let extract_result = match extraction_mode {
        RuntimeExtractionMode::Packaged => extract_verified_archive(
            archive_file,
            &staged,
            kind,
            platform,
            language,
            MAX_EXPANDED_BYTES,
        ),
        RuntimeExtractionMode::Upstream {
            library_member,
            license_member,
        } => extract_upstream_runtime_archive(
            archive_file,
            &staged,
            platform,
            library_member,
            license_member,
            MAX_EXPANDED_BYTES,
        ),
    }
    .and_then(|_| {
        if let Some(files) = lockfile_files {
            verify_staged_lockfile_hashes(&staged, files)
        } else {
            Ok(())
        }
    });
    // Windows directory handles must close before atomic rename.
    drop(staged);

    if let Err(err) = extract_result {
        let _ = tmp.remove_dir_all(&staging_name);
        return Err(err);
    }
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        let _ = tmp.remove_dir_all(&staging_name);
        return Err(OcrError::cancelled());
    }

    emit(make_progress(
        item_id,
        kind,
        version,
        OcrModelProgressPhase::Switching,
        archive_size,
        Some(archive_size),
        None,
    ));

    let _lock = speech_cache::lock(&ocr_dir)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let target_parent = match kind {
        OcrOnnxItemKind::Runtime => speech_cache::create_child(&ocr_dir, "runtime")
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?,
        OcrOnnxItemKind::Pack => {
            let packs = speech_cache::create_child(&ocr_dir, "packs")
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
            speech_cache::create_child(&packs, item_id)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?
        }
    };

    let mut backup_name: Option<String> = None;
    if target_parent.symlink_metadata(version).is_ok() {
        let bak = format!(
            ".bak-{}-{}-{}",
            item_id,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        target_parent.rename(version, &tmp, &bak).map_err(|e| {
            let _ = tmp.remove_dir_all(&staging_name);
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Could not stage replacement for {item_id} v{version}: {e}"),
            )
        })?;
        backup_name = Some(bak);
    }

    if let Err(err) = tmp.rename(&staging_name, &target_parent, version) {
        let _ = tmp.remove_dir_all(&staging_name);
        if let Some(ref bak) = backup_name {
            let _ = tmp.rename(bak, &target_parent, version);
        }
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Could not atomically publish {item_id} v{version}: {err}"),
        ));
    }

    let previous_version = update_active_version(database, kind, item_id, Some(version));
    let previous_version = match previous_version {
        Ok(prev) => prev,
        Err(err) => {
            let _ = target_parent.remove_dir_all(version);
            if let Some(ref bak) = backup_name {
                let _ = tmp.rename(bak, &target_parent, version);
            }
            return Err(err);
        }
    };

    // Safely release any active ONNX session BEFORE deleting superseded versions.
    ocr_manager.release_onnx_session();

    if let Some(bak) = backup_name {
        let _ = tmp.remove_dir_all(&bak);
    }
    if let Some(old_ver) = previous_version
        && old_ver != version
        && validate_safe_segment(&old_ver, "previous version").is_ok()
        && let Ok(meta) = target_parent.symlink_metadata(&old_ver)
        && meta.is_dir()
        && !meta.file_type().is_symlink()
    {
        let _ = target_parent.remove_dir_all(&old_ver);
    }

    emit(make_progress(
        item_id,
        kind,
        version,
        OcrModelProgressPhase::Completed,
        archive_size,
        Some(archive_size),
        None,
    ));
    Ok(())
}

fn update_active_version(
    database: &Path,
    kind: OcrOnnxItemKind,
    item_id: &str,
    new_version: Option<&str>,
) -> Result<Option<String>, OcrError> {
    let db_path = crate::vocabulary::DatabasePath(database.to_path_buf());
    let connection = crate::vocabulary::open(&db_path)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let mut prefs = lexique_storage::ocr_preferences(&connection)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    let previous = match kind {
        OcrOnnxItemKind::Runtime => match new_version {
            Some(ver) => prefs.onnx_local.active_runtime_version.replace(ver.into()),
            None => prefs.onnx_local.active_runtime_version.take(),
        },
        OcrOnnxItemKind::Pack => match new_version {
            Some(ver) => prefs
                .onnx_local
                .active_pack_versions
                .insert(item_id.into(), ver.into()),
            None => prefs.onnx_local.active_pack_versions.remove(item_id),
        },
    };
    lexique_storage::set_ocr_preferences(&connection, &prefs)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    Ok(previous)
}

fn verify_installed_version_on_disk(
    ocr_dir: &Dir,
    kind: OcrOnnxItemKind,
    item_id: &str,
    version: &str,
    platform: &str,
) -> bool {
    if validate_safe_segment(item_id, "id").is_err()
        || validate_safe_segment(version, "version").is_err()
    {
        return false;
    }
    let version_dir = match kind {
        OcrOnnxItemKind::Runtime => open_ocr_subdir_if_present(ocr_dir, "runtime")
            .ok()
            .flatten()
            .and_then(|rt| open_ocr_subdir_if_present(&rt, version).ok().flatten()),
        OcrOnnxItemKind::Pack => open_ocr_subdir_if_present(ocr_dir, "packs")
            .ok()
            .flatten()
            .and_then(|packs| open_ocr_subdir_if_present(&packs, item_id).ok().flatten())
            .and_then(|pack| open_ocr_subdir_if_present(&pack, version).ok().flatten()),
    };
    let Some(dir) = version_dir else {
        return false;
    };
    match kind {
        OcrOnnxItemKind::Runtime => runtime_library_name(platform)
            .ok()
            .is_some_and(|lib| dir.metadata(lib).is_ok_and(|m| m.is_file())),
        OcrOnnxItemKind::Pack => ["det.onnx", "rec.onnx", "keys.txt"]
            .into_iter()
            .all(|name| dir.metadata(name).is_ok_and(|m| m.is_file())),
    }
}

pub fn local_status(
    database: &Path,
    preferences: &OcrPreferences,
) -> Result<OcrOnnxStatus, String> {
    let platform = current_platform()?;
    let runtime_id = runtime_id_for_platform(platform)?;
    let ocr_dir = open_ocr_resources_dir(database)?;
    let cached_manifest = read_manifest_cache(&ocr_dir).map(|c| c.manifest);

    let installed_rt = preferences
        .onnx_local
        .active_runtime_version
        .as_deref()
        .filter(|ver| {
            verify_installed_version_on_disk(
                &ocr_dir,
                OcrOnnxItemKind::Runtime,
                &runtime_id,
                ver,
                platform,
            )
        })
        .map(ToOwned::to_owned);
    let rt_manifest = cached_manifest
        .as_ref()
        .and_then(|m| m.runtimes.iter().find(|r| r.platform == platform));
    let runtime = OcrOnnxItemStatus {
        id: runtime_id,
        kind: OcrOnnxItemKind::Runtime,
        tier: None,
        language: None,
        installed_version: installed_rt.clone(),
        available_version: rt_manifest.map(|r| r.version.clone()),
        update_available: match (&installed_rt, rt_manifest) {
            (Some(inst), Some(avail)) => inst != &avail.version,
            _ => false,
        },
        size: rt_manifest.map(|r| r.size),
        download_available: rt_manifest.is_some(),
    };

    let packs = canonical_packs()
        .iter()
        .map(|&(pack_id, tier, language)| {
            let installed = preferences
                .onnx_local
                .active_pack_versions
                .get(pack_id)
                .filter(|ver| {
                    verify_installed_version_on_disk(
                        &ocr_dir,
                        OcrOnnxItemKind::Pack,
                        pack_id,
                        ver,
                        platform,
                    )
                })
                .cloned();
            let entry = cached_manifest
                .as_ref()
                .and_then(|m| m.packs.iter().find(|p| p.id == pack_id));
            OcrOnnxItemStatus {
                id: pack_id.into(),
                kind: OcrOnnxItemKind::Pack,
                tier: Some(tier),
                language: Some(language),
                installed_version: installed.clone(),
                available_version: entry.map(|p| p.version.clone()),
                update_available: match (&installed, entry) {
                    (Some(inst), Some(avail)) => inst != &avail.version,
                    _ => false,
                },
                size: entry.map(|p| p.size),
                download_available: entry.is_some(),
            }
        })
        .collect();

    Ok(OcrOnnxStatus {
        platform: platform.into(),
        manifest_version: cached_manifest.as_ref().map(|m| m.version.clone()),
        manifest_cached: cached_manifest.is_some(),
        runtime,
        packs,
    })
}

pub fn is_active_onnx_ready_on_disk(database: &Path, preferences: &OcrPreferences) -> bool {
    let Ok(platform) = current_platform() else {
        return false;
    };
    let Ok(runtime_id) = runtime_id_for_platform(platform) else {
        return false;
    };
    let Ok(ocr_dir) = open_ocr_resources_dir(database) else {
        return false;
    };
    let Some(rt_ver) = preferences.onnx_local.active_runtime_version.as_deref() else {
        return false;
    };
    if !verify_installed_version_on_disk(
        &ocr_dir,
        OcrOnnxItemKind::Runtime,
        &runtime_id,
        rt_ver,
        platform,
    ) {
        return false;
    }
    let pack_id = pack_id_for(
        preferences.onnx_local.tier,
        preferences.onnx_local.language_pack,
    );
    let Some(pack_ver) = preferences.onnx_local.active_pack_versions.get(pack_id) else {
        return false;
    };
    verify_installed_version_on_disk(&ocr_dir, OcrOnnxItemKind::Pack, pack_id, pack_ver, platform)
}

pub fn resolve_active_runtime(
    database: &Path,
    preferences: &OcrPreferences,
) -> Result<PathBuf, OcrError> {
    let platform = current_platform().map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    let runtime_id = runtime_id_for_platform(platform)
        .map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    let version = preferences
        .onnx_local
        .active_runtime_version
        .as_deref()
        .ok_or_else(|| {
            OcrError::new(OcrErrorCode::ModelMissing, "ONNX runtime is not installed")
        })?;
    let ocr_dir = open_ocr_resources_dir(database)
        .map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    if !verify_installed_version_on_disk(
        &ocr_dir,
        OcrOnnxItemKind::Runtime,
        &runtime_id,
        version,
        platform,
    ) {
        return Err(OcrError::new(
            OcrErrorCode::ModelMissing,
            "Active ONNX runtime files are missing on disk",
        ));
    }
    let lib =
        runtime_library_name(platform).map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    let root =
        ocr_resources_path(database).map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    Ok(root.join("runtime").join(version).join(lib))
}

pub fn resolve_active_pack(
    database: &Path,
    preferences: &OcrPreferences,
) -> Result<PathBuf, OcrError> {
    let platform = current_platform().map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    let pack_id = pack_id_for(
        preferences.onnx_local.tier,
        preferences.onnx_local.language_pack,
    );
    let version = preferences
        .onnx_local
        .active_pack_versions
        .get(pack_id)
        .ok_or_else(|| {
            OcrError::new(
                OcrErrorCode::ModelMissing,
                format!("ONNX language pack {pack_id} is not installed"),
            )
        })?;
    let ocr_dir = open_ocr_resources_dir(database)
        .map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    if !verify_installed_version_on_disk(
        &ocr_dir,
        OcrOnnxItemKind::Pack,
        pack_id,
        version,
        platform,
    ) {
        return Err(OcrError::new(
            OcrErrorCode::ModelMissing,
            format!("Active ONNX model pack {pack_id} files are missing on disk"),
        ));
    }
    let root =
        ocr_resources_path(database).map_err(|e| OcrError::new(OcrErrorCode::ModelMissing, e))?;
    Ok(root.join("packs").join(pack_id).join(version))
}

#[allow(clippy::too_many_arguments)]
pub async fn download_and_install(
    database: &Path,
    ocr_manager: &OcrManager,
    downloads: &OcrModelDownloads,
    kind: OcrOnnxItemKind,
    item_id: &str,
    allow_http_loopback: bool,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<OcrOnnxStatus, OcrError> {
    download_and_install_with_maintenance(
        database,
        ocr_manager,
        downloads,
        None,
        kind,
        item_id,
        allow_http_loopback,
        emit,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn download_and_install_with_maintenance(
    database: &Path,
    ocr_manager: &OcrManager,
    downloads: &OcrModelDownloads,
    maintenance: Option<&crate::maintenance::MaintenanceCoordinator>,
    kind: OcrOnnxItemKind,
    item_id: &str,
    allow_http_loopback: bool,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<OcrOnnxStatus, OcrError> {
    if let Some(coordinator) = maintenance {
        // Reject immediately if backup/restore is already active without blocking across the HTTP transfer.
        let _check = coordinator
            .admit()
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    }
    let platform =
        current_platform().map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let ocr_dir = open_ocr_resources_dir(database)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let manifest = read_manifest_cache(&ocr_dir)
        .map(|c| c.manifest)
        .ok_or_else(|| {
            OcrError::new(
                OcrErrorCode::ModelMissing,
                "Check for model updates first before downloading",
            )
        })?;
    validate_manifest(&manifest, allow_http_loopback)?;

    let (version, urls, size, sha256, language) = match kind {
        OcrOnnxItemKind::Runtime => {
            let entry = manifest
                .runtimes
                .iter()
                .find(|r| r.id == item_id && r.platform == platform)
                .ok_or_else(|| {
                    OcrError::new(
                        OcrErrorCode::ModelMissing,
                        format!("Runtime {item_id} not found in manifest for {platform}"),
                    )
                })?;
            (
                entry.version.clone(),
                entry.urls.clone(),
                entry.size,
                entry.sha256.clone(),
                None,
            )
        }
        OcrOnnxItemKind::Pack => {
            let entry = manifest
                .packs
                .iter()
                .find(|p| p.id == item_id)
                .ok_or_else(|| {
                    OcrError::new(
                        OcrErrorCode::ModelMissing,
                        format!("Model pack {item_id} not found in manifest"),
                    )
                })?;
            (
                entry.version.clone(),
                entry.urls.clone(),
                entry.size,
                entry.sha256.clone(),
                Some(entry.language),
            )
        }
    };

    let token = downloads.begin(item_id)?;
    let _guard = DownloadGuard {
        downloads,
        id: item_id.to_string(),
    };

    let (part_name, part_file) = download_archive_to_part(
        &ocr_dir,
        kind,
        item_id,
        &version,
        &urls,
        size,
        &sha256,
        token.clone(),
        allow_http_loopback,
        emit,
    )
    .await?;

    // Acquire write admission for staging, atomic publish, and DB preference commit
    // so backup/restore drains cleanly without holding write admission across long HTTP downloads.
    let _write_admission = match maintenance {
        Some(coordinator) => Some(
            coordinator
                .admit()
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?,
        ),
        None => None,
    };

    let install_result = stage_publish_and_switch(
        database,
        ocr_manager,
        kind,
        item_id,
        &version,
        platform,
        language,
        &part_file,
        None,
        RuntimeExtractionMode::Packaged,
        Some(&token),
        emit,
    );
    drop(part_file);
    match install_result {
        Ok(()) => {
            if let Ok(Some(tmp)) = open_ocr_subdir_if_present(&ocr_dir, ".tmp") {
                let _ = tmp.remove_file(&part_name);
            }
            let db_path = crate::vocabulary::DatabasePath(database.to_path_buf());
            let conn = crate::vocabulary::open(&db_path)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
            let prefs = lexique_storage::ocr_preferences(&conn)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
            local_status(database, &prefs)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))
        }
        Err(err) => {
            emit(make_progress(
                item_id,
                kind,
                &version,
                if err.code == OcrErrorCode::Cancelled {
                    OcrModelProgressPhase::Cancelled
                } else {
                    OcrModelProgressPhase::Failed
                },
                0,
                Some(size),
                Some(err.message.clone()),
            ));
            Err(err)
        }
    }
}

pub fn import_local_zip(
    database: &Path,
    ocr_manager: &OcrManager,
    kind: OcrOnnxItemKind,
    item_id: &str,
    zip_path: &Path,
    expected_sha256_override: Option<&str>,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<OcrOnnxStatus, OcrError> {
    let lockfile: Lockfile = serde_json::from_str(LOCKFILE_JSON)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    import_local_zip_with_lockfile(
        database,
        ocr_manager,
        kind,
        item_id,
        zip_path,
        expected_sha256_override,
        &lockfile,
        emit,
    )
}

#[allow(clippy::too_many_arguments)]
fn import_local_zip_with_lockfile(
    database: &Path,
    ocr_manager: &OcrManager,
    kind: OcrOnnxItemKind,
    item_id: &str,
    zip_path: &Path,
    expected_sha256_override: Option<&str>,
    lockfile: &Lockfile,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<OcrOnnxStatus, OcrError> {
    let platform =
        current_platform().map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let language = match kind {
        OcrOnnxItemKind::Runtime => {
            let expected_id = runtime_id_for_platform(platform)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
            if item_id != expected_id {
                return Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("Runtime ID {item_id} does not match current platform {platform}"),
                ));
            }
            None
        }
        OcrOnnxItemKind::Pack => {
            let (_, _, lang) = canonical_packs()
                .iter()
                .find(|(id, _, _)| *id == item_id)
                .ok_or_else(|| {
                    OcrError::new(
                        OcrErrorCode::InvalidResponse,
                        format!("Unknown OCR model pack ID: {item_id}"),
                    )
                })?;
            Some(*lang)
        }
    };

    let path_meta = std::fs::symlink_metadata(zip_path)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    if !path_meta.is_file() || path_meta.file_type().is_symlink() {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Selected model ZIP must be a regular file",
        ));
    }
    if path_meta.len() == 0 || path_meta.len() > MAX_ARCHIVE_BYTES {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Selected model ZIP is empty or exceeds size limit",
        ));
    }

    let mut file = std::fs::File::open(zip_path)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    let ocr_dir = open_ocr_resources_dir(database)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let cached_manifest = read_manifest_cache(&ocr_dir).map(|c| c.manifest);

    let (version, lockfile_files, extraction_mode) = match kind {
        OcrOnnxItemKind::Runtime => {
            let manifest_entry = cached_manifest.as_ref().and_then(|m| {
                m.runtimes
                    .iter()
                    .find(|r| r.id == item_id && r.platform == platform)
            });
            let lock_runtime = lockfile.runtimes.get(platform);
            let default_ver = manifest_entry
                .map(|r| r.version.clone())
                .or_else(|| lock_runtime.map(|r| r.version.clone()))
                .ok_or_else(|| {
                    OcrError::new(OcrErrorCode::InvalidResponse, "Unknown runtime version")
                })?;

            emit(make_progress(
                item_id,
                kind,
                &default_ver,
                OcrModelProgressPhase::Verifying,
                path_meta.len(),
                Some(path_meta.len()),
                None,
            ));

            let actual = sha256_file(&mut file)?;

            let packaged_hash = expected_sha256_override
                .map(ToOwned::to_owned)
                .or_else(|| manifest_entry.map(|r| r.sha256.clone()))
                .or_else(|| option_env!("LEXIQUE_OCR_RUNTIME_SHA256").map(ToOwned::to_owned));

            if let Some(expected_raw) = packaged_hash {
                let expected = validate_sha256_hex(&expected_raw, item_id)?;
                if actual == expected {
                    (default_ver, None, RuntimeExtractionMode::Packaged)
                } else if expected_sha256_override.is_none()
                    && let Some(rt) = lock_runtime
                    && let (Some(lib_member), Some(lic_member)) =
                        (rt.library_member.as_deref(), rt.license_member.as_deref())
                    && validate_sha256_hex(&rt.sha256, item_id)? == actual
                {
                    (
                        rt.version.clone(),
                        None,
                        RuntimeExtractionMode::Upstream {
                            library_member: lib_member,
                            license_member: lic_member,
                        },
                    )
                } else {
                    return Err(OcrError::new(
                        OcrErrorCode::ChecksumMismatch,
                        format!(
                            "Local ZIP SHA-256 mismatch for {item_id}: expected {expected}, got {actual}"
                        ),
                    ));
                }
            } else if let Some(rt) = lock_runtime
                && let (Some(lib_member), Some(lic_member)) =
                    (rt.library_member.as_deref(), rt.license_member.as_deref())
            {
                let expected = validate_sha256_hex(&rt.sha256, item_id)?;
                if actual != expected {
                    return Err(OcrError::new(
                        OcrErrorCode::ChecksumMismatch,
                        format!(
                            "Local ZIP SHA-256 mismatch for {item_id}: expected {expected}, got {actual}"
                        ),
                    ));
                }
                (
                    rt.version.clone(),
                    None,
                    RuntimeExtractionMode::Upstream {
                        library_member: lib_member,
                        license_member: lic_member,
                    },
                )
            } else {
                return Err(OcrError::new(
                    OcrErrorCode::ChecksumMismatch,
                    "No verified runtime SHA-256 available; check model updates once or use a pinned runtime archive",
                ));
            }
        }
        OcrOnnxItemKind::Pack => {
            let manifest_entry = cached_manifest
                .as_ref()
                .and_then(|m| m.packs.iter().find(|p| p.id == item_id));
            let (ver, expected_archive_hash, files) = if let Some(hash) = expected_sha256_override {
                let ver = manifest_entry
                    .map(|p| p.version.clone())
                    .or_else(|| lockfile.packs.get(item_id).map(|p| p.version.clone()))
                    .unwrap_or_else(|| "1.0.0".into());
                (ver, Some(hash.to_string()), None)
            } else if let Some(entry) = manifest_entry {
                (entry.version.clone(), Some(entry.sha256.clone()), None)
            } else {
                let pack_lock = lockfile.packs.get(item_id).ok_or_else(|| {
                    OcrError::new(
                        OcrErrorCode::ChecksumMismatch,
                        format!("No pinned checksum metadata for pack {item_id}"),
                    )
                })?;
                (
                    pack_lock.version.clone(),
                    None,
                    Some(pack_lock.files.clone()),
                )
            };

            emit(make_progress(
                item_id,
                kind,
                &ver,
                OcrModelProgressPhase::Verifying,
                path_meta.len(),
                Some(path_meta.len()),
                None,
            ));

            if let Some(expected) = expected_archive_hash {
                let expected = validate_sha256_hex(&expected, item_id)?;
                let actual = sha256_file(&mut file)?;
                if actual != expected {
                    return Err(OcrError::new(
                        OcrErrorCode::ChecksumMismatch,
                        format!(
                            "Local ZIP SHA-256 mismatch for {item_id}: expected {expected}, got {actual}"
                        ),
                    ));
                }
            }

            (ver, files, RuntimeExtractionMode::Packaged)
        }
    };

    stage_publish_and_switch(
        database,
        ocr_manager,
        kind,
        item_id,
        &version,
        platform,
        language,
        &file,
        lockfile_files.as_ref(),
        extraction_mode,
        None,
        emit,
    )?;

    let db_path = crate::vocabulary::DatabasePath(database.to_path_buf());
    let conn = crate::vocabulary::open(&db_path)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let prefs = lexique_storage::ocr_preferences(&conn)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    local_status(database, &prefs).map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))
}

pub fn delete_item(
    database: &Path,
    ocr_manager: &OcrManager,
    downloads: &OcrModelDownloads,
    kind: OcrOnnxItemKind,
    item_id: &str,
) -> Result<OcrOnnxStatus, OcrError> {
    let platform =
        current_platform().map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    match kind {
        OcrOnnxItemKind::Runtime => {
            let expected = runtime_id_for_platform(platform)
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
            if item_id != expected {
                return Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("Unknown runtime ID: {item_id}"),
                ));
            }
        }
        OcrOnnxItemKind::Pack => {
            if !canonical_packs().iter().any(|(id, _, _)| *id == item_id) {
                return Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("Unknown OCR model pack ID: {item_id}"),
                ));
            }
        }
    }

    downloads.cancel(Some(item_id));
    let ocr_dir = open_ocr_resources_dir(database)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let _lock = speech_cache::lock(&ocr_dir)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;

    // Release active ONNX session BEFORE deleting files.
    ocr_manager.release_onnx_session();
    let _ = update_active_version(database, kind, item_id, None)?;

    match kind {
        OcrOnnxItemKind::Runtime => {
            if let Ok(meta) = ocr_dir.symlink_metadata("runtime")
                && meta.is_dir()
                && !meta.file_type().is_symlink()
            {
                ocr_dir
                    .remove_dir_all("runtime")
                    .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
            }
        }
        OcrOnnxItemKind::Pack => {
            if let Ok(Some(packs)) = open_ocr_subdir_if_present(&ocr_dir, "packs")
                && let Ok(meta) = packs.symlink_metadata(item_id)
                && meta.is_dir()
                && !meta.file_type().is_symlink()
            {
                packs
                    .remove_dir_all(item_id)
                    .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
            }
        }
    }

    if let Ok(Some(tmp)) = open_ocr_subdir_if_present(&ocr_dir, ".tmp") {
        let prefix = format!("{item_id}-");
        if let Ok(entries) = tmp.entries() {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && name.starts_with(&prefix)
                    && name.ends_with(".zip.part")
                {
                    let _ = tmp.remove_file(name);
                }
            }
        }
    }

    let db_path = crate::vocabulary::DatabasePath(database.to_path_buf());
    let conn = crate::vocabulary::open(&db_path)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let prefs = lexique_storage::ocr_preferences(&conn)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    local_status(database, &prefs).map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lexique-ocr-mm-{label}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn test_database(root: &Path) -> PathBuf {
        let data = if cfg!(windows) {
            root.join("Lexique-data/data")
        } else {
            root.join("app-data")
        };
        std::fs::create_dir_all(&data).unwrap();
        let db = data.join("lexique.sqlite3");
        crate::startup::initialize_connection(&db).unwrap();
        db
    }

    fn build_zip_bytes(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut cursor);
            for (entry_name, content, unix_mode) in entries {
                let mut options = zip::write::SimpleFileOptions::default();
                if let Some(mode) = unix_mode {
                    options = options.unix_permissions(*mode);
                }
                zip.start_file(*entry_name, options).unwrap();
                zip.write_all(content).unwrap();
            }
            zip.finish().unwrap();
        }
        cursor.into_inner()
    }

    fn build_zip_file(dir: &Path, name: &str, entries: &[(&str, &[u8], Option<u32>)]) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, build_zip_bytes(entries)).unwrap();
        path
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    fn valid_latin_pack_zip(det_payload: &[u8]) -> Vec<u8> {
        build_zip_bytes(&[
            ("det.onnx", det_payload, None),
            ("rec.onnx", b"rec-model-weights", None),
            ("keys.txt", "a\nb\né\nè\nê\nç\nœ\n’\n".as_bytes(), None),
            ("licenses/rapidocr-LICENSE.txt", b"Apache-2.0", None),
            ("licenses/paddleocr-LICENSE.txt", b"Apache-2.0", None),
            ("licenses/ATTRIBUTION.md", b"Attribution", None),
        ])
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    fn valid_runtime_zip(platform: &str, payload: &[u8]) -> Vec<u8> {
        let lib = runtime_library_name(platform).unwrap();
        build_zip_bytes(&[
            (lib, payload, None),
            ("licenses/onnxruntime-LICENSE.txt", b"MIT", None),
            ("licenses/ATTRIBUTION.md", b"Attribution", None),
        ])
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    fn sha256_bytes(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        format!("{:x}", h.finalize())
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    struct BinaryReply {
        status: &'static str,
        headers: String,
        body: Vec<u8>,
        chunk_delay: Option<Duration>,
        release: Option<std::sync::mpsc::Receiver<()>>,
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    struct BinaryServer {
        base_url: String,
        worker: tokio::task::JoinHandle<Vec<String>>,
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    impl BinaryServer {
        fn start(replies: Vec<BinaryReply>) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let base_url = format!("http://{}", listener.local_addr().unwrap());
            let worker = tokio::task::spawn_blocking(move || {
                let mut recorded_headers = Vec::new();
                for reply in replies {
                    let deadline = Instant::now() + Duration::from_secs(5);
                    let mut socket = loop {
                        match listener.accept() {
                            Ok((s, _)) => break s,
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                if Instant::now() >= deadline {
                                    return recorded_headers;
                                }
                                std::thread::sleep(Duration::from_millis(5));
                            }
                            Err(e) => panic!("accept failed: {e}"),
                        }
                    };
                    socket.set_nonblocking(false).unwrap();
                    socket
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    socket
                        .set_write_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    let mut req_bytes = Vec::new();
                    let mut buf = [0u8; 4096];
                    loop {
                        let n = socket.read(&mut buf).unwrap();
                        if n == 0 {
                            break;
                        }
                        req_bytes.extend_from_slice(&buf[..n]);
                        if req_bytes.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    recorded_headers.push(String::from_utf8_lossy(&req_bytes).into_owned());
                    if let Some(release) = reply.release {
                        let _ = release.recv_timeout(Duration::from_secs(5));
                    }
                    let head = format!(
                        "HTTP/1.1 {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
                        reply.status,
                        reply.headers,
                        reply.body.len()
                    );
                    if socket.write_all(head.as_bytes()).is_err() {
                        continue;
                    }
                    if let Some(delay) = reply.chunk_delay {
                        for chunk in reply.body.chunks(64) {
                            if socket.write_all(chunk).is_err() {
                                break;
                            }
                            let _ = socket.flush();
                            std::thread::sleep(delay);
                        }
                    } else {
                        let _ = socket.write_all(&reply.body);
                    }
                }
                recorded_headers
            });
            Self { base_url, worker }
        }
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    fn make_manifest(
        platform: &str,
        rt_ver: &str,
        rt_bytes: &[u8],
        rt_urls: Vec<String>,
        pack_ver: &str,
        pack_bytes: &[u8],
        pack_urls: Vec<String>,
    ) -> OcrManifest {
        OcrManifest {
            schema_version: 1,
            version: pack_ver.into(),
            min_app_version: "0.1.0-beta.4".into(),
            runtimes: vec![OcrManifestRuntimeEntry {
                id: runtime_id_for_platform(platform).unwrap(),
                platform: platform.into(),
                version: rt_ver.into(),
                min_app_version: "0.1.0-beta.4".into(),
                file: Some(format!("runtime-{rt_ver}.zip")),
                size: rt_bytes.len() as u64,
                sha256: sha256_bytes(rt_bytes),
                urls: rt_urls,
                license: OcrManifestLicense {
                    spdx: "MIT".into(),
                    files: RUNTIME_LICENSE_FILES.iter().map(|s| (*s).into()).collect(),
                },
            }],
            packs: vec![OcrManifestPackEntry {
                id: "rapidocr-latin-mobile".into(),
                tier: OnnxModelTier::Mobile,
                language: OnnxLanguagePack::Latin,
                platform: "any".into(),
                version: pack_ver.into(),
                min_app_version: "0.1.0-beta.4".into(),
                file: Some(format!("pack-{pack_ver}.zip")),
                size: pack_bytes.len() as u64,
                sha256: sha256_bytes(pack_bytes),
                urls: pack_urls,
                license: OcrManifestLicense {
                    spdx: "Apache-2.0".into(),
                    files: MODEL_LICENSE_FILES.iter().map(|s| (*s).into()).collect(),
                },
            }],
        }
    }

    #[test]
    fn rejects_zip_slip_symlinks_duplicates_and_size_limits() {
        for bad in [
            "../evil.txt",
            "a/../../b",
            "/abs/file.onnx",
            "win\\path.onnx",
            "drive:file.onnx",
            "",
            ".",
            "sub/./file.onnx",
        ] {
            assert!(
                validate_member_path(bad).is_err(),
                "expected error for {bad}"
            );
        }
        assert_eq!(
            validate_member_path("licenses/ATTRIBUTION.md").unwrap(),
            Path::new("licenses/ATTRIBUTION.md")
        );

        let root = test_temp_dir("slice1");
        let staged_path = root.join("staged");
        std::fs::create_dir_all(&staged_path).unwrap();
        let staged = Dir::open_ambient_dir(&staged_path, cap_std::ambient_authority()).unwrap();

        let symlink_zip = root.join("symlink.zip");
        {
            let file = std::fs::File::create(&symlink_zip).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.add_symlink(
                "onnxruntime.dll",
                "/etc/passwd",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.start_file(
                "licenses/onnxruntime-LICENSE.txt",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"MIT").unwrap();
            zip.start_file(
                "licenses/ATTRIBUTION.md",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"notice").unwrap();
            zip.finish().unwrap();
        }
        let f = std::fs::File::open(&symlink_zip).unwrap();
        assert!(
            extract_verified_archive(
                &f,
                &staged,
                OcrOnnxItemKind::Runtime,
                "windows-x64",
                None,
                MAX_EXPANDED_BYTES
            )
            .is_err()
        );

        let dup_zip = build_zip_file(
            &root,
            "dup.zip",
            &[
                ("det.onnx", b"1", None),
                ("DET.ONNX", b"2", None),
                ("rec.onnx", b"r", None),
                ("keys.txt", b"a\n", None),
                ("licenses/rapidocr-LICENSE.txt", b"a", None),
                ("licenses/paddleocr-LICENSE.txt", b"a", None),
                ("licenses/ATTRIBUTION.md", b"a", None),
            ],
        );
        let f = std::fs::File::open(&dup_zip).unwrap();
        assert!(
            extract_verified_archive(
                &f,
                &staged,
                OcrOnnxItemKind::Pack,
                "windows-x64",
                Some(OnnxLanguagePack::Ch),
                MAX_EXPANDED_BYTES
            )
            .is_err()
        );

        let big_zip = build_zip_file(
            &root,
            "big.zip",
            &[
                ("onnxruntime.dll", &[1u8; 256], None),
                ("licenses/onnxruntime-LICENSE.txt", b"MIT", None),
                ("licenses/ATTRIBUTION.md", b"notice", None),
            ],
        );
        let f = std::fs::File::open(&big_zip).unwrap();
        assert!(
            extract_verified_archive(
                &f,
                &staged,
                OcrOnnxItemKind::Runtime,
                "windows-x64",
                None,
                100
            )
            .is_err()
        );

        let ok_staged_path = root.join("ok-staged");
        std::fs::create_dir_all(&ok_staged_path).unwrap();
        let ok_staged =
            Dir::open_ambient_dir(&ok_staged_path, cap_std::ambient_authority()).unwrap();
        let ok_zip = build_zip_file(
            &root,
            "ok.zip",
            &[
                ("det.onnx", b"det-data", None),
                ("rec.onnx", b"rec-data", None),
                ("keys.txt", "é\nè\nê\nç\nœ\n’\n".as_bytes(), None),
                ("licenses/rapidocr-LICENSE.txt", b"Apache", None),
                ("licenses/paddleocr-LICENSE.txt", b"Apache", None),
                ("licenses/ATTRIBUTION.md", b"Attribution", None),
            ],
        );
        let f = std::fs::File::open(&ok_zip).unwrap();
        extract_verified_archive(
            &f,
            &ok_staged,
            OcrOnnxItemKind::Pack,
            "windows-x64",
            Some(OnnxLanguagePack::Latin),
            MAX_EXPANDED_BYTES,
        )
        .unwrap();
        assert_eq!(
            std::fs::read(ok_staged_path.join("det.onnx")).unwrap(),
            b"det-data"
        );
        drop(ok_staged);
        drop(staged);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    )))]
    #[test]
    fn unsupported_platform_reports_clean_error() {
        let root = test_temp_dir("unsupported-platform");
        let db = test_database(&root);
        let prefs = OcrPreferences::default();
        assert!(current_platform().is_err());
        let err = local_status(&db, &prefs).unwrap_err();
        assert!(
            err.contains("not supported on this platform"),
            "unexpected error: {err}"
        );
        assert!(!is_active_onnx_ready_on_disk(&db, &prefs));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(any(
        all(target_os = "windows", target_arch = "x86_64"),
        target_os = "macos"
    ))]
    mod supported_platform_tests {
        use super::*;
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };

        #[tokio::test]
        async fn manifest_fetch_uses_mirror_fallback_and_etag_304_cache() {
            let root = test_temp_dir("manifest-etag");
            let db = test_database(&root);
            let platform = current_platform().unwrap();
            let rt_zip = valid_runtime_zip(platform, b"rt-v1");
            let pack_zip = valid_latin_pack_zip(b"det-v1");
            let manifest = make_manifest(
                platform,
                "1.23.2",
                &rt_zip,
                vec!["https://example.invalid/rt.zip".into()],
                "1.0.0",
                &pack_zip,
                vec!["https://example.invalid/pack.zip".into()],
            );
            let body = serde_json::to_vec(&manifest).unwrap();

            let server = BinaryServer::start(vec![
                BinaryReply {
                    status: "503 Service Unavailable",
                    headers: String::new(),
                    body: b"down".to_vec(),
                    chunk_delay: None,
                    release: None,
                },
                BinaryReply {
                    status: "200 OK",
                    headers: "ETag: \"v1-etag\"\r\nContent-Type: application/json\r\n".into(),
                    body,
                    chunk_delay: None,
                    release: None,
                },
                BinaryReply {
                    status: "304 Not Modified",
                    headers: "ETag: \"v1-etag\"\r\n".into(),
                    body: Vec::new(),
                    chunk_delay: None,
                    release: None,
                },
            ]);

            let urls = vec![
                format!("{}/primary/manifest.json", server.base_url),
                format!("{}/mirror/manifest.json", server.base_url),
            ];
            let first = fetch_manifest(&db, &urls, CancellationToken::new(), true)
                .await
                .unwrap();
            assert_eq!(first.version, "1.0.0");

            let second = fetch_manifest(
                &db,
                &[format!("{}/primary/manifest.json", server.base_url)],
                CancellationToken::new(),
                true,
            )
            .await
            .unwrap();
            assert_eq!(second.version, "1.0.0");

            let headers = server.worker.await.unwrap();
            assert_eq!(headers.len(), 3);
            assert!(headers[0].starts_with("GET /primary/manifest.json "));
            assert!(headers[1].starts_with("GET /mirror/manifest.json "));
            assert!(
                headers[2]
                    .to_ascii_lowercase()
                    .contains("if-none-match: \"v1-etag\"")
            );
            std::fs::remove_dir_all(root).unwrap();
        }

        #[tokio::test]
        async fn download_supports_range_resume_mirror_fallback_and_progress() {
            let root = test_temp_dir("range-mirror");
            let db = test_database(&root);
            let platform = current_platform().unwrap();
            let rt_zip = valid_runtime_zip(platform, b"rt-v1");
            let pack_zip = valid_latin_pack_zip(&vec![b'D'; 4096]);
            let split = pack_zip.len() / 2;
            let first_half = pack_zip[..split].to_vec();
            let second_half = pack_zip[split..].to_vec();

            // Pre-seed partial .part file to verify HTTP Range resume
            let ocr_dir = open_ocr_resources_dir(&db).unwrap();
            let tmp = speech_cache::create_child(&ocr_dir, ".tmp").unwrap();
            {
                let mut opts = OpenOptions::new();
                opts.write(true).create(true).follow(FollowSymlinks::No);
                let mut part = tmp
                    .open_with("rapidocr-latin-mobile-1.0.0.zip.part", &opts)
                    .unwrap();
                part.write_all(&first_half).unwrap();
                part.flush().unwrap();
            }

            let server = BinaryServer::start(vec![
                BinaryReply {
                    status: "502 Bad Gateway",
                    headers: String::new(),
                    body: b"primary failed".to_vec(),
                    chunk_delay: None,
                    release: None,
                },
                BinaryReply {
                    status: "206 Partial Content",
                    headers: format!(
                        "Content-Range: bytes {}-{}/{}\r\n",
                        split,
                        pack_zip.len() - 1,
                        pack_zip.len()
                    ),
                    body: second_half,
                    chunk_delay: None,
                    release: None,
                },
            ]);

            let manifest = make_manifest(
                platform,
                "1.23.2",
                &rt_zip,
                vec![format!("{}/rt.zip", server.base_url)],
                "1.0.0",
                &pack_zip,
                vec![
                    format!("{}/primary/pack.zip", server.base_url),
                    format!("{}/mirror/pack.zip", server.base_url),
                ],
            );
            write_manifest_cache(
                &ocr_dir,
                &ManifestCache {
                    etag: None,
                    manifest,
                },
            )
            .unwrap();

            let manager = OcrManager::default();
            let downloads = OcrModelDownloads::default();
            let mut events = Vec::new();
            let status = download_and_install(
                &db,
                &manager,
                &downloads,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                true,
                &mut |ev| events.push(ev),
            )
            .await
            .unwrap();

            let pack_status = status
                .packs
                .iter()
                .find(|p| p.id == "rapidocr-latin-mobile")
                .unwrap();
            assert_eq!(pack_status.installed_version.as_deref(), Some("1.0.0"));
            assert!(!pack_status.update_available);
            assert!(
                events
                    .iter()
                    .any(|e| e.phase == OcrModelProgressPhase::Downloading)
            );
            assert!(
                events
                    .iter()
                    .any(|e| e.phase == OcrModelProgressPhase::Verifying)
            );
            assert!(
                events
                    .iter()
                    .any(|e| e.phase == OcrModelProgressPhase::Extracting)
            );
            assert!(
                events
                    .iter()
                    .any(|e| e.phase == OcrModelProgressPhase::Switching)
            );
            assert_eq!(
                events.last().unwrap().phase,
                OcrModelProgressPhase::Completed
            );

            let headers = server.worker.await.unwrap();
            assert_eq!(headers.len(), 2);
            assert!(
                headers[0]
                    .to_ascii_lowercase()
                    .contains(&format!("range: bytes={split}-"))
            );
            assert!(
                headers[1]
                    .to_ascii_lowercase()
                    .contains(&format!("range: bytes={split}-"))
            );
            drop(tmp);
            drop(ocr_dir);
            std::fs::remove_dir_all(root).unwrap();
        }

        #[tokio::test]
        async fn cancellation_aborts_download_preserves_part_and_existing_version() {
            let root = test_temp_dir("cancel");
            let db = test_database(&root);
            let platform = current_platform().unwrap();
            let rt_zip = valid_runtime_zip(platform, b"rt-v1");
            let pack_v1 = valid_latin_pack_zip(b"v1-working");
            let pack_v2 = valid_latin_pack_zip(&vec![b'Z'; 2048]);

            let manager = OcrManager::default();
            let downloads = OcrModelDownloads::default();

            // Install v1 first via local ZIP import with explicit hash
            let v1_path = root.join("v1.zip");
            std::fs::write(&v1_path, &pack_v1).unwrap();
            let v1_hash = sha256_bytes(&pack_v1);
            import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                &v1_path,
                Some(&v1_hash),
                &mut |_| {},
            )
            .unwrap();

            // Prepare slow v2 download and cancel mid-flight
            let (tx, rx) = std::sync::mpsc::channel();
            let server = BinaryServer::start(vec![BinaryReply {
                status: "200 OK",
                headers: String::new(),
                body: pack_v2.clone(),
                chunk_delay: Some(Duration::from_millis(50)),
                release: Some(rx),
            }]);
            let ocr_dir = open_ocr_resources_dir(&db).unwrap();
            let manifest = make_manifest(
                platform,
                "1.23.2",
                &rt_zip,
                vec![format!("{}/rt.zip", server.base_url)],
                "2.0.0",
                &pack_v2,
                vec![format!("{}/pack-v2.zip", server.base_url)],
            );
            write_manifest_cache(
                &ocr_dir,
                &ManifestCache {
                    etag: None,
                    manifest,
                },
            )
            .unwrap();

            let downloads = Arc::new(downloads);
            let dl_for_cancel = Arc::clone(&downloads);
            let cancel_task = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(80)).await;
                assert!(dl_for_cancel.cancel(Some("rapidocr-latin-mobile")));
                let _ = tx.send(());
            });

            let err = download_and_install(
                &db,
                &manager,
                &downloads,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                true,
                &mut |_| {},
            )
            .await
            .unwrap_err();
            cancel_task.await.unwrap();
            assert_eq!(err.code, OcrErrorCode::Cancelled);

            // Existing v1 must be completely preserved!
            let db_path = crate::vocabulary::DatabasePath(db.clone());
            let conn = crate::vocabulary::open(&db_path).unwrap();
            let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
            assert_eq!(
                prefs
                    .onnx_local
                    .active_pack_versions
                    .get("rapidocr-latin-mobile")
                    .map(String::as_str),
                Some("1.0.0")
            );
            let active_dir = resolve_active_pack(&db, &prefs).unwrap();
            assert_eq!(
                std::fs::read(active_dir.join("det.onnx")).unwrap(),
                b"v1-working"
            );
            drop(conn);
            drop(ocr_dir);
            std::fs::remove_dir_all(root).unwrap();
        }

        #[tokio::test]
        async fn atomic_update_preserves_v1_on_checksum_mismatch_and_cleans_up_after_session_release()
         {
            let root = test_temp_dir("atomic-update");
            let db = test_database(&root);
            let platform = current_platform().unwrap();
            let rt_zip = valid_runtime_zip(platform, b"rt-v1");
            let pack_v1 = valid_latin_pack_zip(b"v1-model");
            let pack_v2 = valid_latin_pack_zip(b"v2-model");
            let corrupted_v2 = valid_latin_pack_zip(b"tampered-v2");

            let manager = OcrManager::default();
            let downloads = OcrModelDownloads::default();

            // Install v1
            let v1_path = root.join("v1.zip");
            std::fs::write(&v1_path, &pack_v1).unwrap();
            let v1_hash = sha256_bytes(&pack_v1);
            import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                &v1_path,
                Some(&v1_hash),
                &mut |_| {},
            )
            .unwrap();

            let ocr_dir = open_ocr_resources_dir(&db).unwrap();
            let v1_dir = ocr_resources_path(&db)
                .unwrap()
                .join("packs/rapidocr-latin-mobile/1.0.0");
            assert!(v1_dir.is_dir());

            // Attempt update to v2 where server serves corrupted payload (checksum mismatch)
            let bad_server = BinaryServer::start(vec![BinaryReply {
                status: "200 OK",
                headers: String::new(),
                body: corrupted_v2,
                chunk_delay: None,
                release: None,
            }]);
            let manifest_v2 = make_manifest(
                platform,
                "1.23.2",
                &rt_zip,
                vec![format!("{}/rt.zip", bad_server.base_url)],
                "2.0.0",
                &pack_v2,
                vec![format!("{}/pack-v2.zip", bad_server.base_url)],
            );
            write_manifest_cache(
                &ocr_dir,
                &ManifestCache {
                    etag: None,
                    manifest: manifest_v2,
                },
            )
            .unwrap();

            let err = download_and_install(
                &db,
                &manager,
                &downloads,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                true,
                &mut |_| {},
            )
            .await
            .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::ChecksumMismatch);

            // v1 still active and intact, v2 does not exist
            assert!(v1_dir.is_dir());
            assert!(
                !ocr_resources_path(&db)
                    .unwrap()
                    .join("packs/rapidocr-latin-mobile/2.0.0")
                    .exists()
            );

            // Now serve valid v2 and verify session release hook fires BEFORE v1 directory is deleted!
            let v1_exists_during_release = Arc::new(AtomicUsize::new(0));
            let flag = Arc::clone(&v1_exists_during_release);
            let v1_dir_check = v1_dir.clone();
            manager.set_onnx_release_hook(move || {
                if v1_dir_check.exists() {
                    flag.fetch_add(1, Ordering::SeqCst);
                }
            });

            let good_server = BinaryServer::start(vec![BinaryReply {
                status: "200 OK",
                headers: String::new(),
                body: pack_v2.clone(),
                chunk_delay: None,
                release: None,
            }]);
            let manifest_v2_good = make_manifest(
                platform,
                "1.23.2",
                &rt_zip,
                vec![format!("{}/rt.zip", good_server.base_url)],
                "2.0.0",
                &pack_v2,
                vec![format!("{}/pack-v2.zip", good_server.base_url)],
            );
            write_manifest_cache(
                &ocr_dir,
                &ManifestCache {
                    etag: None,
                    manifest: manifest_v2_good,
                },
            )
            .unwrap();

            let updated = download_and_install(
                &db,
                &manager,
                &downloads,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                true,
                &mut |_| {},
            )
            .await
            .unwrap();

            assert_eq!(
                updated
                    .packs
                    .iter()
                    .find(|p| p.id == "rapidocr-latin-mobile")
                    .unwrap()
                    .installed_version
                    .as_deref(),
                Some("2.0.0")
            );
            // Hook saw v1 still present when releasing session, and v1 is removed afterward!
            assert_eq!(v1_exists_during_release.load(Ordering::SeqCst), 1);
            assert!(!v1_dir.exists());

            let db_path = crate::vocabulary::DatabasePath(db.clone());
            let conn = crate::vocabulary::open(&db_path).unwrap();
            let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
            let active_dir = resolve_active_pack(&db, &prefs).unwrap();
            assert_eq!(
                std::fs::read(active_dir.join("det.onnx")).unwrap(),
                b"v2-model"
            );

            // Test safe deletion
            let deleted = delete_item(
                &db,
                &manager,
                &downloads,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
            )
            .unwrap();
            assert_eq!(
                deleted
                    .packs
                    .iter()
                    .find(|p| p.id == "rapidocr-latin-mobile")
                    .unwrap()
                    .installed_version,
                None
            );
            assert!(!active_dir.exists());
            drop(conn);
            drop(ocr_dir);
            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn local_zip_import_verifies_checksum_and_rejects_tampered_or_traversal_archives() {
            let root = test_temp_dir("local-import");
            let db = test_database(&root);
            let platform = current_platform().unwrap();
            let rt_zip = valid_runtime_zip(platform, b"rt-local-v1");
            let pack_zip = valid_latin_pack_zip(b"local-pack-v1");
            let ocr_dir = open_ocr_resources_dir(&db).unwrap();

            let manifest = make_manifest(
                platform,
                "1.23.2",
                &rt_zip,
                vec!["https://example.invalid/rt.zip".into()],
                "1.0.0",
                &pack_zip,
                vec!["https://example.invalid/pack.zip".into()],
            );
            write_manifest_cache(
                &ocr_dir,
                &ManifestCache {
                    etag: None,
                    manifest,
                },
            )
            .unwrap();

            let manager = OcrManager::default();
            let rt_path = root.join("rt.zip");
            std::fs::write(&rt_path, &rt_zip).unwrap();
            let status = import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Runtime,
                &runtime_id_for_platform(platform).unwrap(),
                &rt_path,
                None,
                &mut |_| {},
            )
            .unwrap();
            assert_eq!(status.runtime.installed_version.as_deref(), Some("1.23.2"));

            // Tampered pack ZIP rejected with ChecksumMismatch
            let tampered_path = root.join("tampered.zip");
            std::fs::write(&tampered_path, valid_latin_pack_zip(b"tampered")).unwrap();
            let err = import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                &tampered_path,
                None,
                &mut |_| {},
            )
            .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::ChecksumMismatch);

            // Path-traversal ZIP rejected even with matching override hash
            let evil_zip = build_zip_bytes(&[("../escape.txt", b"bad", None)]);
            let evil_hash = sha256_bytes(&evil_zip);
            let evil_path = root.join("evil.zip");
            std::fs::write(&evil_path, &evil_zip).unwrap();
            let err = import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                &evil_path,
                Some(&evil_hash),
                &mut |_| {},
            )
            .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::InvalidResponse);

            // Valid pack ZIP imports cleanly and marks active ONNX ready on disk
            let ok_path = root.join("pack.zip");
            std::fs::write(&ok_path, &pack_zip).unwrap();
            let status = import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                &ok_path,
                None,
                &mut |_| {},
            )
            .unwrap();
            assert_eq!(
                status
                    .packs
                    .iter()
                    .find(|p| p.id == "rapidocr-latin-mobile")
                    .unwrap()
                    .installed_version
                    .as_deref(),
                Some("1.0.0")
            );

            let db_path = crate::vocabulary::DatabasePath(db.clone());
            let conn = crate::vocabulary::open(&db_path).unwrap();
            let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
            assert!(is_active_onnx_ready_on_disk(&db, &prefs));
            assert!(resolve_active_runtime(&db, &prefs).unwrap().is_file());
            assert!(resolve_active_pack(&db, &prefs).unwrap().is_dir());

            drop(conn);
            drop(ocr_dir);
            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn local_status_works_offline_and_airgapped_zip_rejects_unverified_files() {
            let root = test_temp_dir("offline-status");
            let db = test_database(&root);
            let prefs = OcrPreferences::default();

            // Zero network requests: local_status returns platform runtime + 4 canonical packs
            let status = local_status(&db, &prefs).unwrap();
            assert!(!status.manifest_cached);
            assert_eq!(status.manifest_version, None);
            assert_eq!(status.runtime.installed_version, None);
            assert!(!status.runtime.download_available);
            assert_eq!(status.packs.len(), 4);
            assert!(
                status
                    .packs
                    .iter()
                    .all(|p| !p.download_available && p.installed_version.is_none())
            );

            // Air-gapped pack import without cached manifest validates per-file lockfile SHA-256
            let manager = OcrManager::default();
            let fake_pack = root.join("fake-pack.zip");
            std::fs::write(&fake_pack, valid_latin_pack_zip(b"not-real-weights")).unwrap();
            let err = import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                &fake_pack,
                None,
                &mut |_| {},
            )
            .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::ChecksumMismatch);

            // Air-gapped runtime import without cached manifest or pinned env hash is rejected safely
            let platform = current_platform().unwrap();
            let fake_rt = root.join("fake-rt.zip");
            std::fs::write(&fake_rt, valid_runtime_zip(platform, b"fake-dll")).unwrap();
            let err = import_local_zip(
                &db,
                &manager,
                OcrOnnxItemKind::Runtime,
                &runtime_id_for_platform(platform).unwrap(),
                &fake_rt,
                None,
                &mut |_| {},
            )
            .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::ChecksumMismatch);

            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn portable_directory_move_preserves_installed_onnx_runtime_and_packs() {
            let root_a = test_temp_dir("portable-move-a");
            let root_b = test_temp_dir("portable-move-b");
            std::fs::remove_dir_all(&root_b).unwrap();

            let db_a = test_database(&root_a);
            let platform = current_platform().unwrap();
            let rt_zip = valid_runtime_zip(platform, b"rt-portable-v1");
            let pack_zip = valid_latin_pack_zip(b"pack-portable-v1");
            let ocr_dir_a = open_ocr_resources_dir(&db_a).unwrap();

            let manifest = make_manifest(
                platform,
                "1.23.2",
                &rt_zip,
                vec!["https://example.invalid/rt.zip".into()],
                "1.0.0",
                &pack_zip,
                vec!["https://example.invalid/pack.zip".into()],
            );
            write_manifest_cache(
                &ocr_dir_a,
                &ManifestCache {
                    etag: None,
                    manifest,
                },
            )
            .unwrap();

            let manager = OcrManager::default();
            let rt_path = root_a.join("rt.zip");
            std::fs::write(&rt_path, &rt_zip).unwrap();
            import_local_zip(
                &db_a,
                &manager,
                OcrOnnxItemKind::Runtime,
                &runtime_id_for_platform(platform).unwrap(),
                &rt_path,
                None,
                &mut |_| {},
            )
            .unwrap();

            let pack_path = root_a.join("pack.zip");
            std::fs::write(&pack_path, &pack_zip).unwrap();
            import_local_zip(
                &db_a,
                &manager,
                OcrOnnxItemKind::Pack,
                "rapidocr-latin-mobile",
                &pack_path,
                None,
                &mut |_| {},
            )
            .unwrap();
            drop(ocr_dir_a);

            // Move the entire portable directory to a brand-new location.
            std::fs::rename(&root_a, &root_b).unwrap();
            let db_b = if cfg!(windows) {
                root_b.join("Lexique-data/data/lexique.sqlite3")
            } else {
                root_b.join("app-data/lexique.sqlite3")
            };

            let db_path_b = crate::vocabulary::DatabasePath(db_b.clone());
            let conn_b = crate::vocabulary::open(&db_path_b).unwrap();
            let prefs_b = lexique_storage::ocr_preferences(&conn_b).unwrap();
            let status_b = local_status(&db_b, &prefs_b).unwrap();
            assert_eq!(
                status_b.runtime.installed_version.as_deref(),
                Some("1.23.2")
            );
            assert_eq!(
                status_b
                    .packs
                    .iter()
                    .find(|p| p.id == "rapidocr-latin-mobile")
                    .unwrap()
                    .installed_version
                    .as_deref(),
                Some("1.0.0")
            );
            assert!(is_active_onnx_ready_on_disk(&db_b, &prefs_b));
            let resolved_rt = resolve_active_runtime(&db_b, &prefs_b).unwrap();
            let resolved_pack = resolve_active_pack(&db_b, &prefs_b).unwrap();
            assert!(resolved_rt.starts_with(&root_b));
            assert!(resolved_pack.starts_with(&root_b));
            assert!(resolved_rt.is_file());
            assert!(resolved_pack.is_dir());

            drop(conn_b);
            std::fs::remove_dir_all(root_b).unwrap();
        }

        #[test]
        fn air_gapped_upstream_runtime_zip_verifies_against_lockfile_and_extracts_pinned_members() {
            // Verify embedded repo lockfile pins sha256 + library_member + license_member for every platform.
            let real_lock: Lockfile = serde_json::from_str(LOCKFILE_JSON).unwrap();
            for plat in ["windows-x64", "macos-arm64", "macos-x64"] {
                let rt = real_lock.runtimes.get(plat).unwrap();
                assert_eq!(rt.sha256.len(), 64);
                assert!(rt.library_member.as_deref().is_some_and(|s| !s.is_empty()));
                assert!(rt.license_member.as_deref().is_some_and(|s| !s.is_empty()));
            }

            let root = test_temp_dir("airgap-upstream-runtime");
            let db = test_database(&root);
            let platform = current_platform().unwrap();
            let rt_id = runtime_id_for_platform(platform).unwrap();
            let lib_name = runtime_library_name(platform).unwrap();
            let lib_member = format!("onnxruntime-upstream-1.23.2/lib/{lib_name}");
            let lic_member = "onnxruntime-upstream-1.23.2/LICENSE";

            let upstream_bytes = build_zip_bytes(&[
                (&lib_member, b"official-ort-binary-payload", None),
                (lic_member, b"MIT License - Microsoft Corporation", None),
                (
                    "onnxruntime-upstream-1.23.2/README.md",
                    b"ignored extra file",
                    None,
                ),
            ]);
            let upstream_sha = sha256_bytes(&upstream_bytes);
            let zip_path = root.join("onnxruntime-upstream-1.23.2.zip");
            std::fs::write(&zip_path, &upstream_bytes).unwrap();

            let mut runtimes = BTreeMap::new();
            runtimes.insert(
                platform.to_string(),
                LockfileRuntime {
                    version: "1.23.2".into(),
                    sha256: upstream_sha,
                    library_member: Some(lib_member),
                    license_member: Some(lic_member.into()),
                },
            );
            let synthetic_lock = Lockfile {
                runtimes,
                packs: BTreeMap::new(),
            };

            let manager = OcrManager::default();
            // No cached manifest, no expected_sha256_override, purely air-gapped via lockfile.
            let status = import_local_zip_with_lockfile(
                &db,
                &manager,
                OcrOnnxItemKind::Runtime,
                &rt_id,
                &zip_path,
                None,
                &synthetic_lock,
                &mut |_| {},
            )
            .unwrap();
            assert_eq!(status.runtime.installed_version.as_deref(), Some("1.23.2"));

            let runtime_dir = ocr_resources_path(&db).unwrap().join("runtime/1.23.2");
            assert_eq!(
                std::fs::read(runtime_dir.join(lib_name)).unwrap(),
                b"official-ort-binary-payload"
            );
            assert_eq!(
                std::fs::read(runtime_dir.join("licenses/onnxruntime-LICENSE.txt")).unwrap(),
                b"MIT License - Microsoft Corporation"
            );
            assert!(runtime_dir.join("licenses/ATTRIBUTION.md").is_file());
            // Extra unrelated upstream files must not be unpacked into runtime/<ver>/.
            assert!(!runtime_dir.join("README.md").exists());

            // Tampered upstream ZIP must fail SHA-256 verification cleanly.
            let tampered_path = root.join("tampered-upstream.zip");
            let tampered_bytes = build_zip_bytes(&[
                (
                    &format!("onnxruntime-upstream-1.23.2/lib/{lib_name}"),
                    b"tampered",
                    None,
                ),
                (lic_member, b"MIT", None),
            ]);
            std::fs::write(&tampered_path, &tampered_bytes).unwrap();
            let err = import_local_zip_with_lockfile(
                &db,
                &manager,
                OcrOnnxItemKind::Runtime,
                &rt_id,
                &tampered_path,
                None,
                &synthetic_lock,
                &mut |_| {},
            )
            .unwrap_err();
            assert_eq!(err.code, OcrErrorCode::ChecksumMismatch);

            std::fs::remove_dir_all(root).unwrap();
        }

        #[tokio::test]
        async fn download_and_install_rejects_when_maintenance_coordinator_is_busy() {
            let root = test_temp_dir("maintenance-busy-download");
            let db = test_database(&root);
            let platform = current_platform().unwrap();
            let coordinator = crate::maintenance::MaintenanceCoordinator::default();
            let cancelled = std::sync::atomic::AtomicBool::new(false);
            let _guard = coordinator.begin(&cancelled).unwrap();

            let manager = OcrManager::default();
            let downloads = OcrModelDownloads::default();
            let err = download_and_install_with_maintenance(
                &db,
                &manager,
                &downloads,
                Some(&coordinator),
                OcrOnnxItemKind::Runtime,
                &runtime_id_for_platform(platform).unwrap(),
                true,
                &mut |_| {},
            )
            .await
            .unwrap_err();
            assert!(
                err.message.contains("maintenance_busy"),
                "unexpected error: {}",
                err.message
            );
            drop(_guard);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}
