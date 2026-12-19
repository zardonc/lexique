use std::{
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    time::{Duration, Instant},
};

use cap_fs_ext::OpenOptionsFollowExt;
use cap_primitives::fs::FollowSymlinks;
use cap_std::fs::{Dir, OpenOptions};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::{
    ocr::manager::{OcrError, OcrErrorCode, OcrManager},
    speech_cache,
};

use super::{
    DownloadGuard, MAX_ARCHIVE_BYTES, OcrItemMetadata, OcrModelDownloads, OcrModelProgressEvent,
    OcrModelProgressPhase, OcrOnnxItemKind, OcrOnnxStatus,
    archive::RuntimeExtractionMode,
    current_platform,
    manifest::{
        effective_min_app_version, ensure_app_compatible, http_client, read_manifest_cache,
        validate_manifest, validate_sha256_hex,
    },
    state::{
        ArchiveInstall, local_status, open_ocr_resources_dir, open_ocr_subdir_if_present,
        stage_publish_and_switch,
    },
};

struct ArchiveDownload<'a> {
    item: OcrItemMetadata<'a>,
    urls: &'a [String],
    expected_size: u64,
    expected_sha256: &'a str,
}

pub(super) fn sha256_file(file: &mut std::fs::File) -> Result<String, OcrError> {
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

pub(super) fn progress_percent(downloaded: u64, total: Option<u64>) -> u8 {
    match total {
        Some(t) if t > 0 => ((downloaded.min(t) * 100) / t) as u8,
        _ => 0,
    }
}

pub(super) fn make_progress(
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

async fn download_archive_to_part(
    ocr_dir: &Dir,
    archive: ArchiveDownload<'_>,
    cancel: CancellationToken,
    allow_http_loopback: bool,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<(String, std::fs::File), OcrError> {
    let ArchiveDownload {
        item:
            OcrItemMetadata {
                kind,
                item_id,
                version,
                ..
            },
        urls,
        expected_size,
        expected_sha256,
    } = archive;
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

    let (version, urls, size, sha256, language, min_app_version) = match kind {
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
            ensure_app_compatible(&entry.min_app_version, &entry.id)?;
            (
                entry.version.clone(),
                entry.urls.clone(),
                entry.size,
                entry.sha256.clone(),
                None,
                effective_min_app_version(&manifest, &entry.min_app_version)?,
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
            ensure_app_compatible(&entry.min_app_version, &entry.id)?;
            (
                entry.version.clone(),
                entry.urls.clone(),
                entry.size,
                entry.sha256.clone(),
                Some(entry.language),
                effective_min_app_version(&manifest, &entry.min_app_version)?,
            )
        }
    };

    let token = downloads.begin(item_id)?;
    let _guard = DownloadGuard {
        downloads,
        id: item_id.to_string(),
    };

    let item = OcrItemMetadata {
        kind,
        item_id,
        version: &version,
        min_app_version: &min_app_version,
        platform,
        language,
    };
    let (part_name, part_file) = download_archive_to_part(
        &ocr_dir,
        ArchiveDownload {
            item,
            urls: &urls,
            expected_size: size,
            expected_sha256: &sha256,
        },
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
        ArchiveInstall {
            item,
            archive_file: &part_file,
            lockfile_files: None,
            extraction_mode: RuntimeExtractionMode::Packaged,
        },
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
