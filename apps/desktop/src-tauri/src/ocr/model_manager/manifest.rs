use std::{
    io::{Read, Write},
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use cap_fs_ext::OpenOptionsFollowExt;
use cap_primitives::fs::FollowSymlinks;
use cap_std::fs::{Dir, OpenOptions};
use tokio_util::sync::CancellationToken;

use crate::{
    ocr::manager::{OcrError, OcrErrorCode},
    speech_cache,
};

use super::{
    MANIFEST_CACHE_FILE, MAX_ARCHIVE_BYTES, MAX_MANIFEST_BYTES, ManifestCache, OcrManifest,
    runtime_library_name,
    state::{open_ocr_resources_dir, open_ocr_subdir_if_present},
    validate_safe_segment,
};

pub(super) fn validate_sha256_hex(value: &str, label: &str) -> Result<String, OcrError> {
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Invalid SHA-256 for {label}"),
        ));
    }
    Ok(value.to_ascii_lowercase())
}

pub(super) fn validate_download_url(url: &str, allow_http_loopback: bool) -> Result<(), OcrError> {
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

pub(super) fn parse_min_app_version(value: &str, label: &str) -> Result<semver::Version, OcrError> {
    semver::Version::parse(value).map_err(|error| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Invalid min_app_version for {label}: {error}"),
        )
    })
}

pub(super) fn ensure_app_compatible(value: &str, label: &str) -> Result<(), OcrError> {
    ensure_version_compatible(value, label, env!("CARGO_PKG_VERSION"))
}

pub(super) fn ensure_version_compatible(
    value: &str,
    label: &str,
    current: &str,
) -> Result<(), OcrError> {
    let mut minimum = parse_min_app_version(value, label)?;
    let mut current = semver::Version::parse(current)
        .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?;
    minimum.build = semver::BuildMetadata::EMPTY;
    current.build = semver::BuildMetadata::EMPTY;
    if current < minimum {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("OCR {label} requires Lexique {minimum}; current app version is {current}"),
        ));
    }
    Ok(())
}

pub(super) fn effective_min_app_version(
    manifest: &OcrManifest,
    item_minimum: &str,
) -> Result<String, OcrError> {
    let mut root = parse_min_app_version(&manifest.min_app_version, "manifest")?;
    let mut item = parse_min_app_version(item_minimum, "item")?;
    root.build = semver::BuildMetadata::EMPTY;
    item.build = semver::BuildMetadata::EMPTY;
    Ok(root.max(item).to_string())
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
    ensure_app_compatible(&manifest.min_app_version, "manifest")?;
    for rt in &manifest.runtimes {
        parse_min_app_version(&rt.min_app_version, &rt.id)?;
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
        parse_min_app_version(&pack.min_app_version, &pack.id)?;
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

pub(super) fn read_manifest_cache(ocr_dir: &Dir) -> Option<ManifestCache> {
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

pub(super) fn write_manifest_cache(ocr_dir: &Dir, cache: &ManifestCache) -> Result<(), OcrError> {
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

pub(super) fn http_client(
    allow_http_loopback: bool,
    timeout_secs: u64,
) -> Result<reqwest::Client, OcrError> {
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
