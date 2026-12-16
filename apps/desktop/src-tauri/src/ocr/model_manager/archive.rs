use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

use cap_fs_ext::OpenOptionsFollowExt;
use cap_primitives::fs::FollowSymlinks;
use cap_std::fs::{Dir, OpenOptions};
use lexique_storage::OnnxLanguagePack;

use crate::{
    ocr::manager::{OcrError, OcrErrorCode},
    speech_cache,
};

use super::{
    LockfileFile, MAX_ARCHIVE_ENTRIES, MODEL_LICENSE_FILES, OcrOnnxItemKind, REQUIRED_FRENCH_CHARS,
    RUNTIME_ATTRIBUTION_MD, RUNTIME_LICENSE_FILES, download::sha256_file,
    manifest::validate_sha256_hex, runtime_library_name,
};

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

pub(super) fn check_required_staged_files(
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

pub(super) fn verify_staged_lockfile_hashes(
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

pub(super) fn extract_upstream_runtime_archive(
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

pub(super) enum RuntimeExtractionMode<'a> {
    Packaged,
    Upstream {
        library_member: &'a str,
        license_member: &'a str,
    },
}
