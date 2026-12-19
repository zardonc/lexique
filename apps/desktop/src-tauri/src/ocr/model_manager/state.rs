use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use cap_fs_ext::OpenOptionsFollowExt;
use cap_primitives::fs::FollowSymlinks;
use cap_std::fs::{Dir, OpenOptions};
use lexique_storage::OcrPreferences;
use tokio_util::sync::CancellationToken;

use crate::{
    ocr::manager::{OcrError, OcrErrorCode, OcrManager},
    speech_cache,
};

use super::{
    LOCKFILE_JSON, Lockfile, LockfileFile, MAX_ARCHIVE_BYTES, MAX_EXPANDED_BYTES,
    MAX_MANIFEST_BYTES, OcrItemMetadata, OcrModelDownloads, OcrModelProgressEvent,
    OcrModelProgressPhase, OcrOnnxItemKind, OcrOnnxItemStatus, OcrOnnxStatus,
    archive::{
        RuntimeExtractionMode, extract_upstream_runtime_archive, extract_verified_archive,
        verify_staged_lockfile_hashes,
    },
    canonical_packs, current_platform,
    download::{make_progress, sha256_file},
    manifest::{
        effective_min_app_version, ensure_app_compatible, read_manifest_cache, validate_manifest,
        validate_sha256_hex,
    },
    pack_id_for, runtime_id_for_platform, runtime_library_name, validate_safe_segment,
};

pub(super) struct ArchiveInstall<'a> {
    pub(super) item: OcrItemMetadata<'a>,
    pub(super) archive_file: &'a std::fs::File,
    pub(super) lockfile_files: Option<&'a BTreeMap<String, LockfileFile>>,
    pub(super) extraction_mode: RuntimeExtractionMode<'a>,
}

pub(super) struct LocalZipImport<'a> {
    pub(super) kind: OcrOnnxItemKind,
    pub(super) item_id: &'a str,
    pub(super) zip_path: &'a Path,
    pub(super) expected_sha256_override: Option<&'a str>,
}

const INSTALLED_MIN_APP_VERSION_FILE: &str = "min-app-version.txt";
const PENDING_RUNTIME_DELETE_FILE: &str = "runtime-pending-delete";
const MAX_PENDING_MARKER_BYTES: usize = 256;
const TRASH_DIR_PREFIX: &str = ".del-";

fn unique_temp_name(prefix: &str, item_id: &str) -> String {
    format!(
        "{prefix}{item_id}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}

fn write_pending_runtime_delete(ocr_dir: &Dir, value: &str) -> Result<(), OcrError> {
    if value != "*" {
        validate_safe_segment(value, "pending runtime delete version")?;
    }
    let tmp = speech_cache::create_child(ocr_dir, ".tmp")
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let staging_name = unique_temp_name(".pending-rt-del-", "runtime");
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    let mut file = tmp
        .open_with(&staging_name, &options)
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    file.write_all(value.as_bytes())
        .and_then(|_| file.flush())
        .and_then(|_| file.sync_all())
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
    drop(file);
    let _ = ocr_dir.remove_file(PENDING_RUNTIME_DELETE_FILE);
    tmp.rename(&staging_name, ocr_dir, PENDING_RUNTIME_DELETE_FILE)
        .map_err(|e| {
            let _ = tmp.remove_file(&staging_name);
            OcrError::new(OcrErrorCode::InvalidResponse, e.to_string())
        })
}

fn read_pending_runtime_delete(ocr_dir: &Dir) -> Option<String> {
    let meta = ocr_dir.symlink_metadata(PENDING_RUNTIME_DELETE_FILE).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let file = ocr_dir
        .open_with(PENDING_RUNTIME_DELETE_FILE, &options)
        .ok()?;
    let mut content = String::new();
    file.take(MAX_PENDING_MARKER_BYTES as u64 + 1)
        .read_to_string(&mut content)
        .ok()?;
    if content.len() > MAX_PENDING_MARKER_BYTES {
        return None;
    }
    let trimmed = content.trim();
    if trimmed == "*" || validate_safe_segment(trimmed, "pending runtime delete version").is_ok() {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn remove_pending_runtime_delete(ocr_dir: &Dir) -> Result<(), OcrError> {
    match ocr_dir.remove_file(PENDING_RUNTIME_DELETE_FILE) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            err.to_string(),
        )),
    }
}

fn cleanup_trash_dirs(ocr_dir: &Dir) {
    let Ok(Some(tmp)) = open_ocr_subdir_if_present(ocr_dir, ".tmp") else {
        return;
    };
    let Ok(entries) = tmp.entries() else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(TRASH_DIR_PREFIX) {
            continue;
        }
        if let Ok(meta) = tmp.symlink_metadata(name)
            && meta.is_dir()
            && !meta.file_type().is_symlink()
        {
            let _ = tmp.remove_dir_all(name);
        }
    }
}

fn cleanup_stale_runtime_versions(ocr_dir: &Dir, active_version: Option<&str>) {
    let Ok(Some(runtime_dir)) = open_ocr_subdir_if_present(ocr_dir, "runtime") else {
        return;
    };
    let Ok(entries) = runtime_dir.entries() else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if active_version == Some(name) || validate_safe_segment(name, "runtime version").is_err() {
            continue;
        }
        if let Ok(meta) = runtime_dir.symlink_metadata(name)
            && meta.is_dir()
            && !meta.file_type().is_symlink()
        {
            let _ = runtime_dir.remove_dir_all(name);
        }
    }
}

fn remove_dir_transactional(
    ocr_dir: &Dir,
    parent: &Dir,
    dir_name: &str,
    database: &Path,
    kind: OcrOnnxItemKind,
    item_id: &str,
    after_commit: impl FnOnce(),
) -> Result<(), OcrError> {
    let existing_dir = match parent.symlink_metadata(dir_name) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => true,
        Ok(_) => {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Unsafe OCR resource directory: {dir_name}"),
            ));
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
        Err(err) => {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                err.to_string(),
            ));
        }
    };

    if !existing_dir {
        let _ = update_active_version(database, kind, item_id, None)?;
        after_commit();
        return Ok(());
    }

    let tmp = speech_cache::create_child(ocr_dir, ".tmp")
        .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
    let trash_name = unique_temp_name(TRASH_DIR_PREFIX, item_id);
    // Move aside BEFORE clearing the active pointer so a lock/permission failure preserves both files and DB state.
    parent.rename(dir_name, &tmp, &trash_name).map_err(|e| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            format!("Could not remove {item_id}: {e}"),
        )
    })?;

    if let Err(err) = update_active_version(database, kind, item_id, None) {
        let _ = tmp.rename(&trash_name, parent, dir_name);
        return Err(err);
    }

    after_commit();
    // Best-effort cleanup; any leftover .del-* directory is swept on the next startup.
    let _ = tmp.remove_dir_all(&trash_name);
    Ok(())
}

pub fn ocr_resources_path(database: &Path) -> Result<PathBuf, String> {
    let audio = speech_cache::managed_audio_directory(database)?;
    Ok(audio
        .parent()
        .and_then(Path::parent)
        .ok_or("Invalid application data directory")?
        .join("resources/ocr"))
}

pub(super) fn open_ocr_resources_dir(database: &Path) -> Result<Dir, String> {
    let data = speech_cache::data_directory(database)?;
    let resources = speech_cache::create_child(&data, "resources")?;
    speech_cache::create_child(&resources, "ocr")
}

pub(super) fn open_ocr_subdir_if_present(ocr_dir: &Dir, name: &str) -> Result<Option<Dir>, String> {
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

pub(super) fn stage_publish_and_switch(
    database: &Path,
    ocr_manager: &OcrManager,
    install: ArchiveInstall<'_>,
    cancel: Option<&CancellationToken>,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<(), OcrError> {
    let ArchiveInstall {
        item:
            OcrItemMetadata {
                kind,
                item_id,
                version,
                min_app_version,
                platform,
                language,
            },
        archive_file,
        lockfile_files,
        extraction_mode,
    } = install;
    validate_safe_segment(item_id, "item id")?;
    validate_safe_segment(version, "version")?;
    ensure_app_compatible(min_app_version, item_id)?;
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
    let extract_result = extract_result.and_then(|_| {
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create(true)
            .truncate(true)
            .follow(FollowSymlinks::No);
        let mut file = staged
            .open_with(INSTALLED_MIN_APP_VERSION_FILE, &options)
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))?;
        file.write_all(min_app_version.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|error| OcrError::new(OcrErrorCode::InvalidResponse, error.to_string()))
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
    if kind == OcrOnnxItemKind::Runtime {
        crate::ocr::onnx_local::mark_runtime_replaced();
        let _ = remove_pending_runtime_delete(&ocr_dir);
    }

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

pub(super) fn update_active_version(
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

pub(super) fn verify_installed_version_on_disk(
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
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let compatible = match dir.open_with(INSTALLED_MIN_APP_VERSION_FILE, &options) {
        Ok(file) => {
            let mut minimum = String::new();
            file.take(MAX_MANIFEST_BYTES as u64 + 1)
                .read_to_string(&mut minimum)
                .is_ok()
                && minimum.len() <= MAX_MANIFEST_BYTES
                && ensure_app_compatible(minimum.trim(), item_id).is_ok()
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let manifest = read_manifest_cache(ocr_dir).map(|cache| cache.manifest);
            let known_minimum = manifest.as_ref().and_then(|manifest| match kind {
                OcrOnnxItemKind::Runtime => manifest
                    .runtimes
                    .iter()
                    .find(|entry| {
                        entry.id == item_id
                            && entry.version == version
                            && entry.platform == platform
                    })
                    .map(|entry| &entry.min_app_version),
                OcrOnnxItemKind::Pack => manifest
                    .packs
                    .iter()
                    .find(|entry| entry.id == item_id && entry.version == version)
                    .map(|entry| &entry.min_app_version),
            });
            match (manifest.as_ref(), known_minimum) {
                (Some(manifest), Some(minimum)) => effective_min_app_version(manifest, minimum)
                    .and_then(|minimum| ensure_app_compatible(&minimum, item_id))
                    .is_ok(),
                _ => true,
            }
        }
        Err(_) => false,
    };
    if !compatible {
        return false;
    }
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
    let cached_manifest = read_manifest_cache(&ocr_dir)
        .map(|c| c.manifest)
        .filter(|manifest| validate_manifest(manifest, true).is_ok());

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
    let rt_manifest = cached_manifest.as_ref().and_then(|m| {
        m.runtimes.iter().find(|r| {
            r.platform == platform && ensure_app_compatible(&r.min_app_version, &r.id).is_ok()
        })
    });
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
            let entry = cached_manifest.as_ref().and_then(|m| {
                m.packs.iter().find(|p| {
                    p.id == pack_id && ensure_app_compatible(&p.min_app_version, &p.id).is_ok()
                })
            });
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

    let active_rt_path = installed_rt.as_deref().and_then(|ver| {
        let lib = runtime_library_name(platform).ok()?;
        let root = ocr_resources_path(database).ok()?;
        Some(root.join("runtime").join(ver).join(lib))
    });
    let runtime_restart_required =
        crate::ocr::onnx_local::runtime_restart_required(active_rt_path.as_deref()).then_some(true);
    let runtime_pending_delete = read_pending_runtime_delete(&ocr_dir)
        .is_some()
        .then_some(true);

    Ok(OcrOnnxStatus {
        platform: platform.into(),
        manifest_version: cached_manifest.as_ref().map(|m| m.version.clone()),
        manifest_cached: cached_manifest.is_some(),
        runtime,
        packs,
        runtime_restart_required,
        runtime_pending_delete,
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
        LocalZipImport {
            kind,
            item_id,
            zip_path,
            expected_sha256_override,
        },
        &lockfile,
        emit,
    )
}

pub(super) fn import_local_zip_with_lockfile(
    database: &Path,
    ocr_manager: &OcrManager,
    request: LocalZipImport<'_>,
    lockfile: &Lockfile,
    emit: &mut (dyn FnMut(OcrModelProgressEvent) + Send),
) -> Result<OcrOnnxStatus, OcrError> {
    let LocalZipImport {
        kind,
        item_id,
        zip_path,
        expected_sha256_override,
    } = request;
    ensure_app_compatible(&lockfile.min_app_version, "bundled resources")?;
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
    let mut min_app_version = lockfile.min_app_version.clone();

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
                    if let (Some(manifest), Some(entry)) = (&cached_manifest, manifest_entry)
                        && actual == validate_sha256_hex(&entry.sha256, item_id)?
                    {
                        validate_manifest(manifest, true)?;
                        min_app_version =
                            effective_min_app_version(manifest, &entry.min_app_version)?;
                        ensure_app_compatible(&min_app_version, item_id)?;
                    }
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
            let (mut ver, expected_archive_hash, mut files) =
                if let Some(hash) = expected_sha256_override {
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
                    if expected_sha256_override.is_none()
                        && let Some(pack) = lockfile.packs.get(item_id)
                    {
                        ver = pack.version.clone();
                        files = Some(pack.files.clone());
                    } else {
                        return Err(OcrError::new(
                            OcrErrorCode::ChecksumMismatch,
                            format!(
                                "Local ZIP SHA-256 mismatch for {item_id}: expected {expected}, got {actual}"
                            ),
                        ));
                    }
                } else if let (Some(manifest), Some(entry)) = (&cached_manifest, manifest_entry)
                    && actual == validate_sha256_hex(&entry.sha256, item_id)?
                {
                    validate_manifest(manifest, true)?;
                    min_app_version = effective_min_app_version(manifest, &entry.min_app_version)?;
                    ensure_app_compatible(&min_app_version, item_id)?;
                }
            }

            (ver, files, RuntimeExtractionMode::Packaged)
        }
    };

    stage_publish_and_switch(
        database,
        ocr_manager,
        ArchiveInstall {
            item: OcrItemMetadata {
                kind,
                item_id,
                version: &version,
                min_app_version: &min_app_version,
                platform,
                language,
            },
            archive_file: &file,
            lockfile_files: lockfile_files.as_ref(),
            extraction_mode,
        },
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

pub fn apply_pending_cleanup(database: &Path) -> Result<(), String> {
    if crate::ocr::onnx_local::is_runtime_loaded() {
        return Ok(());
    }
    let root = ocr_resources_path(database)?;
    match std::fs::symlink_metadata(&root) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {}
        Ok(_) => return Err("Unsafe OCR resource directory".into()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.to_string()),
    }

    let platform = current_platform()?;
    let runtime_id = runtime_id_for_platform(platform)?;
    let ocr_dir = open_ocr_resources_dir(database)?;
    let _lock = speech_cache::lock(&ocr_dir)?;

    cleanup_trash_dirs(&ocr_dir);

    let db_path = crate::vocabulary::DatabasePath(database.to_path_buf());
    let conn = crate::vocabulary::open(&db_path)?;
    let prefs = lexique_storage::ocr_preferences(&conn).map_err(|e| e.to_string())?;
    let active_version = prefs.onnx_local.active_runtime_version;
    drop(conn);

    if let Some(pending) = read_pending_runtime_delete(&ocr_dir) {
        if pending == "*" || active_version.as_deref() == Some(pending.as_str()) {
            remove_dir_transactional(
                &ocr_dir,
                &ocr_dir,
                "runtime",
                database,
                OcrOnnxItemKind::Runtime,
                &runtime_id,
                || {
                    let _ = remove_pending_runtime_delete(&ocr_dir);
                },
            )
            .map_err(|e| e.message)?;
        } else {
            remove_pending_runtime_delete(&ocr_dir).map_err(|e| e.message)?;
        }
    } else {
        cleanup_stale_runtime_versions(&ocr_dir, active_version.as_deref());
    }
    Ok(())
}

pub fn delete_item(
    database: &Path,
    ocr_manager: &OcrManager,
    downloads: &OcrModelDownloads,
    kind: OcrOnnxItemKind,
    item_id: &str,
) -> Result<OcrOnnxStatus, OcrError> {
    delete_item_with_runtime_loaded(
        database,
        ocr_manager,
        downloads,
        kind,
        item_id,
        crate::ocr::onnx_local::is_runtime_loaded(),
    )
}

pub(super) fn delete_item_with_runtime_loaded(
    database: &Path,
    ocr_manager: &OcrManager,
    downloads: &OcrModelDownloads,
    kind: OcrOnnxItemKind,
    item_id: &str,
    runtime_loaded: bool,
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

    if kind == OcrOnnxItemKind::Runtime && runtime_loaded {
        let db_path = crate::vocabulary::DatabasePath(database.to_path_buf());
        let conn = crate::vocabulary::open(&db_path)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?;
        let prefs = lexique_storage::ocr_preferences(&conn)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e.to_string()))?;
        let marker = prefs
            .onnx_local
            .active_runtime_version
            .as_deref()
            .unwrap_or("*");
        // Keep the loaded DLL and active pointer intact; defer deletion until the next startup.
        write_pending_runtime_delete(&ocr_dir, marker)?;
        return local_status(database, &prefs)
            .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e));
    }

    // Release active ONNX session BEFORE moving/deleting files.
    ocr_manager.release_onnx_session();

    match kind {
        OcrOnnxItemKind::Runtime => {
            remove_dir_transactional(
                &ocr_dir,
                &ocr_dir,
                "runtime",
                database,
                kind,
                item_id,
                || {
                    let _ = remove_pending_runtime_delete(&ocr_dir);
                },
            )?;
        }
        OcrOnnxItemKind::Pack => {
            if let Some(packs) = open_ocr_subdir_if_present(&ocr_dir, "packs")
                .map_err(|e| OcrError::new(OcrErrorCode::InvalidResponse, e))?
            {
                remove_dir_transactional(
                    &ocr_dir,
                    &packs,
                    item_id,
                    database,
                    kind,
                    item_id,
                    || {},
                )?;
            } else {
                let _ = update_active_version(database, kind, item_id, None)?;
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
