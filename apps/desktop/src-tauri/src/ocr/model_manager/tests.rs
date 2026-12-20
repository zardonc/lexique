use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use cap_fs_ext::OpenOptionsFollowExt;
use cap_primitives::fs::FollowSymlinks;
use cap_std::fs::{Dir, OpenOptions};
use lexique_storage::{OcrPreferences, OnnxLanguagePack, OnnxModelTier};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::{
    ocr::manager::{OcrErrorCode, OcrManager},
    speech_cache,
};

use super::{
    LOCKFILE_JSON, Lockfile, LockfileRuntime, MAX_EXPANDED_BYTES, MODEL_LICENSE_FILES,
    ManifestCache, OcrManifest, OcrManifestLicense, OcrManifestPackEntry, OcrManifestRuntimeEntry,
    OcrModelDownloads, OcrModelProgressPhase, OcrOnnxItemKind, RUNTIME_LICENSE_FILES,
    archive::{extract_verified_archive, validate_member_path},
    current_platform,
    download::{download_and_install, download_and_install_with_maintenance},
    manifest::{
        ensure_app_compatible, ensure_version_compatible, fetch_manifest, validate_manifest,
        write_manifest_cache,
    },
    runtime_id_for_platform, runtime_library_name,
    state::{
        LocalZipImport, apply_pending_cleanup, delete_item, delete_item_with_runtime_loaded,
        import_local_zip, import_local_zip_with_lockfile, is_active_onnx_ready_on_disk,
        local_status, ocr_resources_path, open_ocr_resources_dir, resolve_active_pack,
        resolve_active_runtime,
    },
};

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

#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    target_os = "macos"
))]
#[test]
fn manifest_rejects_future_app_version_and_malformed_item_minimums() {
    let platform = current_platform().unwrap();
    let mut manifest = make_manifest(
        platform,
        "1.0.0",
        b"runtime",
        vec!["https://example.com/runtime.zip".into()],
        "1.0.0",
        b"pack",
        vec!["https://example.com/pack.zip".into()],
    );
    validate_manifest(&manifest, false).unwrap();
    manifest.min_app_version = "99.0.0".into();
    assert_eq!(
        validate_manifest(&manifest, false).unwrap_err().code,
        OcrErrorCode::InvalidResponse
    );
    manifest.min_app_version = env!("CARGO_PKG_VERSION").into();
    manifest.runtimes[0].min_app_version = String::new();
    assert!(validate_manifest(&manifest, false).is_err());
    manifest.runtimes[0].min_app_version = env!("CARGO_PKG_VERSION").into();
    manifest.packs[0].min_app_version = "not-a-version".into();
    assert!(validate_manifest(&manifest, false).is_err());
}

#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    target_os = "macos"
))]
#[test]
fn local_status_hides_incompatible_items_and_manifest_after_app_rollback() {
    let root = test_temp_dir("app-version-status");
    let db = test_database(&root);
    let dir = open_ocr_resources_dir(&db).unwrap();
    let platform = current_platform().unwrap();
    let mut manifest = make_manifest(
        platform,
        "1.0.0",
        b"runtime",
        vec!["https://example.com/runtime.zip".into()],
        "1.0.0",
        b"pack",
        vec!["https://example.com/pack.zip".into()],
    );
    manifest.packs[0].min_app_version = "99.0.0".into();
    write_manifest_cache(
        &dir,
        &ManifestCache {
            etag: None,
            manifest: manifest.clone(),
        },
    )
    .unwrap();
    let status = local_status(&db, &OcrPreferences::default()).unwrap();
    assert!(status.runtime.download_available);
    assert!(!status.packs[0].download_available);
    assert!(status.packs[0].available_version.is_none());
    assert!(!status.packs[0].update_available);
    manifest.min_app_version = "99.0.0".into();
    write_manifest_cache(
        &dir,
        &ManifestCache {
            etag: None,
            manifest,
        },
    )
    .unwrap();
    let status = local_status(&db, &OcrPreferences::default()).unwrap();
    assert!(!status.runtime.download_available);
    assert!(status.runtime.available_version.is_none());
    drop(dir);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn app_version_comparison_includes_prerelease_and_ignores_build_metadata() {
    for (current, minimum, compatible) in [
        ("0.1.0-beta.4", "0.1.0-beta.3", true),
        ("0.1.0-beta.4", "0.1.0-beta.10", false),
        ("0.1.0-beta.10", "0.1.0-beta.4", true),
        ("0.1.0-rc.1", "0.1.0-beta.10", true),
        ("0.1.0-beta.4", "0.1.0", false),
        ("0.1.0", "0.1.0-beta.10", true),
        ("0.1.0", "0.1.1-beta.1", false),
        ("0.1.0+app.1", "0.1.0+pack.2", true),
        ("0.1.0-beta.4+app.1", "0.1.0-beta.4+pack.2", true),
    ] {
        let result = ensure_version_compatible(minimum, "test pack", current);
        assert_eq!(result.is_ok(), compatible, "{current} versus {minimum}");
        if let Err(error) = result {
            assert_eq!(error.code, OcrErrorCode::InvalidResponse);
        }
    }
    ensure_app_compatible(env!("CARGO_PKG_VERSION"), "test pack").unwrap();
    let mut current = semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    current.build = semver::BuildMetadata::EMPTY;
    ensure_app_compatible(&format!("{current}+pack.1"), "test pack").unwrap();
    let future = format!("{}.0.0", current.major + 1);
    for minimum in [future.as_str(), "invalid"] {
        assert_eq!(
            ensure_app_compatible(minimum, "test pack")
                .unwrap_err()
                .code,
            OcrErrorCode::InvalidResponse
        );
    }
}

#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    target_os = "macos"
))]
#[tokio::test]
async fn incompatible_item_download_and_zip_import_preserve_active_preferences() {
    let root = test_temp_dir("app-version-install");
    let db = test_database(&root);
    let dir = open_ocr_resources_dir(&db).unwrap();
    let platform = current_platform().unwrap();
    let pack = valid_latin_pack_zip(b"det");
    let runtime = valid_runtime_zip(platform, b"runtime");
    let mut manifest = make_manifest(
        platform,
        "1.0.0",
        &runtime,
        vec!["http://127.0.0.1:9/runtime.zip".into()],
        "1.0.0",
        &pack,
        vec!["http://127.0.0.1:9/pack.zip".into()],
    );
    manifest.runtimes[0].min_app_version = "99.0.0".into();
    manifest.packs[0].min_app_version = "99.0.0".into();
    write_manifest_cache(
        &dir,
        &ManifestCache {
            etag: None,
            manifest,
        },
    )
    .unwrap();
    let manager = OcrManager::default();
    let downloads = OcrModelDownloads::default();
    for (kind, id) in [
        (
            OcrOnnxItemKind::Runtime,
            runtime_id_for_platform(platform).unwrap(),
        ),
        (OcrOnnxItemKind::Pack, "rapidocr-latin-mobile".into()),
    ] {
        let error = download_and_install(&db, &manager, &downloads, kind, &id, true, &mut |_| {})
            .await
            .unwrap_err();
        assert_eq!(error.code, OcrErrorCode::InvalidResponse);
        assert!(error.message.contains("requires Lexique 99.0.0"));
    }
    let zip = root.join("pack.zip");
    std::fs::write(&zip, pack).unwrap();
    let mut preferences = OcrPreferences::default();
    preferences
        .onnx_local
        .active_pack_versions
        .insert("rapidocr-latin-mobile".into(), "0.9.0".into());
    let connection = crate::vocabulary::open(&crate::vocabulary::DatabasePath(db.clone())).unwrap();
    lexique_storage::set_ocr_preferences(&connection, &preferences).unwrap();
    let error = import_local_zip(
        &db,
        &manager,
        OcrOnnxItemKind::Pack,
        "rapidocr-latin-mobile",
        &zip,
        None,
        &mut |_| {},
    )
    .unwrap_err();
    assert_eq!(error.code, OcrErrorCode::InvalidResponse);
    assert!(error.message.contains("requires Lexique 99.0.0"));
    assert_eq!(
        lexique_storage::ocr_preferences(&connection).unwrap(),
        preferences
    );
    drop(connection);
    drop(dir);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    target_os = "macos"
))]
#[test]
fn installed_minimum_gates_readiness_and_resolution_without_a_cached_manifest() {
    let root = test_temp_dir("installed-minimum");
    let db = test_database(&root);
    let platform = current_platform().unwrap();
    let resources = ocr_resources_path(&db).unwrap();
    let runtime = resources.join("runtime/1.23.2");
    let pack = resources.join("packs/rapidocr-latin-mobile/1.0.0");
    std::fs::create_dir_all(&runtime).unwrap();
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::write(
        runtime.join(runtime_library_name(platform).unwrap()),
        b"runtime",
    )
    .unwrap();
    for name in ["det.onnx", "rec.onnx", "keys.txt"] {
        std::fs::write(pack.join(name), b"model").unwrap();
    }
    let mut preferences = OcrPreferences::default();
    preferences.onnx_local.active_runtime_version = Some("1.23.2".into());
    preferences
        .onnx_local
        .active_pack_versions
        .insert("rapidocr-latin-mobile".into(), "1.0.0".into());
    assert!(is_active_onnx_ready_on_disk(&db, &preferences));
    std::fs::write(pack.join("min-app-version.txt"), "99.0.0").unwrap();
    assert!(!is_active_onnx_ready_on_disk(&db, &preferences));
    assert_eq!(
        resolve_active_pack(&db, &preferences).unwrap_err().code,
        OcrErrorCode::ModelMissing
    );
    let status = local_status(&db, &preferences).unwrap();
    assert!(status.runtime.installed_version.is_some());
    assert!(status.packs[0].installed_version.is_none());
    std::fs::write(pack.join("min-app-version.txt"), env!("CARGO_PKG_VERSION")).unwrap();
    std::fs::write(runtime.join("min-app-version.txt"), "99.0.0").unwrap();
    assert_eq!(
        resolve_active_runtime(&db, &preferences).unwrap_err().code,
        OcrErrorCode::ModelMissing
    );
    std::fs::write(
        runtime.join("min-app-version.txt"),
        env!("CARGO_PKG_VERSION"),
    )
    .unwrap();
    assert!(is_active_onnx_ready_on_disk(&db, &preferences));
    std::fs::remove_dir_all(root).unwrap();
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
    let ok_staged = Dir::open_ambient_dir(&ok_staged_path, cap_std::ambient_authority()).unwrap();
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
    async fn atomic_update_preserves_v1_on_checksum_mismatch_and_cleans_up_after_session_release() {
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
            min_app_version: env!("CARGO_PKG_VERSION").into(),
            runtimes,
            packs: BTreeMap::new(),
        };

        let manager = OcrManager::default();
        // No cached manifest, no expected_sha256_override, purely air-gapped via lockfile.
        let status = import_local_zip_with_lockfile(
            &db,
            &manager,
            LocalZipImport {
                kind: OcrOnnxItemKind::Runtime,
                item_id: &rt_id,
                zip_path: &zip_path,
                expected_sha256_override: None,
            },
            &synthetic_lock,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(status.runtime.installed_version.as_deref(), Some("1.23.2"));

        let mut future_manifest = make_manifest(
            platform,
            "2.0.0",
            b"future-runtime",
            vec!["https://example.com/runtime.zip".into()],
            "2.0.0",
            b"future-pack",
            vec!["https://example.com/pack.zip".into()],
        );
        future_manifest.min_app_version = "99.0.0".into();
        future_manifest.runtimes[0].min_app_version = "99.0.0".into();
        let directory = open_ocr_resources_dir(&db).unwrap();
        write_manifest_cache(
            &directory,
            &ManifestCache {
                etag: None,
                manifest: future_manifest,
            },
        )
        .unwrap();
        drop(directory);
        let status = import_local_zip_with_lockfile(
            &db,
            &manager,
            LocalZipImport {
                kind: OcrOnnxItemKind::Runtime,
                item_id: &rt_id,
                zip_path: &zip_path,
                expected_sha256_override: None,
            },
            &synthetic_lock,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(status.runtime.installed_version.as_deref(), Some("1.23.2"));

        let runtime_dir = ocr_resources_path(&db).unwrap().join("runtime/1.23.2");
        assert_eq!(
            std::fs::read_to_string(runtime_dir.join("min-app-version.txt")).unwrap(),
            env!("CARGO_PKG_VERSION")
        );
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
            LocalZipImport {
                kind: OcrOnnxItemKind::Runtime,
                item_id: &rt_id,
                zip_path: &tampered_path,
                expected_sha256_override: None,
            },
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

    #[test]
    fn loaded_runtime_delete_defers_until_restart_and_preserves_ready_state() {
        let root = test_temp_dir("deferred-rt-delete");
        let db = test_database(&root);
        let platform = current_platform().unwrap();
        let rt_id = runtime_id_for_platform(platform).unwrap();
        let rt_zip = valid_runtime_zip(platform, b"rt-v1");
        let pack_zip = valid_latin_pack_zip(b"pack-v1");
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

        let rt_path = root.join("rt.zip");
        let pack_path = root.join("pack.zip");
        std::fs::write(&rt_path, &rt_zip).unwrap();
        std::fs::write(&pack_path, &pack_zip).unwrap();

        let manager = OcrManager::default();
        let downloads = OcrModelDownloads::default();
        import_local_zip(
            &db,
            &manager,
            OcrOnnxItemKind::Runtime,
            &rt_id,
            &rt_path,
            None,
            &mut |_| {},
        )
        .unwrap();
        import_local_zip(
            &db,
            &manager,
            OcrOnnxItemKind::Pack,
            "rapidocr-latin-mobile",
            &pack_path,
            None,
            &mut |_| {},
        )
        .unwrap();

        let status = delete_item_with_runtime_loaded(
            &db,
            &manager,
            &downloads,
            OcrOnnxItemKind::Runtime,
            &rt_id,
            true,
        )
        .unwrap();
        assert_eq!(status.runtime.installed_version.as_deref(), Some("1.23.2"));
        assert_eq!(status.runtime_pending_delete, Some(true));

        let conn = crate::vocabulary::open(&crate::vocabulary::DatabasePath(db.clone())).unwrap();
        let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
        assert!(is_active_onnx_ready_on_disk(&db, &prefs));
        drop(conn);

        apply_pending_cleanup(&db).unwrap();

        let conn = crate::vocabulary::open(&crate::vocabulary::DatabasePath(db.clone())).unwrap();
        let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
        assert_eq!(prefs.onnx_local.active_runtime_version, None);
        assert!(!is_active_onnx_ready_on_disk(&db, &prefs));
        let after = local_status(&db, &prefs).unwrap();
        assert_eq!(after.runtime.installed_version, None);
        assert_eq!(after.runtime_pending_delete, None);
        assert!(!ocr_resources_path(&db).unwrap().join("runtime").exists());
        drop(conn);
        drop(ocr_dir);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn runtime_update_clears_pending_delete_and_startup_sweeps_stale_version() {
        let root = test_temp_dir("rt-update-clears-pending-del");
        let db = test_database(&root);
        let platform = current_platform().unwrap();
        let rt_id = runtime_id_for_platform(platform).unwrap();
        let rt_v1 = valid_runtime_zip(platform, b"rt-v1");
        let rt_v2 = valid_runtime_zip(platform, b"rt-v2");
        let pack_zip = valid_latin_pack_zip(b"pack-v1");
        let ocr_dir = open_ocr_resources_dir(&db).unwrap();

        write_manifest_cache(
            &ocr_dir,
            &ManifestCache {
                etag: None,
                manifest: make_manifest(
                    platform,
                    "1.23.2",
                    &rt_v1,
                    vec!["https://example.invalid/rt-v1.zip".into()],
                    "1.0.0",
                    &pack_zip,
                    vec!["https://example.invalid/pack.zip".into()],
                ),
            },
        )
        .unwrap();
        let v1_path = root.join("rt-v1.zip");
        std::fs::write(&v1_path, &rt_v1).unwrap();
        let manager = OcrManager::default();
        let downloads = OcrModelDownloads::default();
        import_local_zip(
            &db,
            &manager,
            OcrOnnxItemKind::Runtime,
            &rt_id,
            &v1_path,
            None,
            &mut |_| {},
        )
        .unwrap();

        let pending = delete_item_with_runtime_loaded(
            &db,
            &manager,
            &downloads,
            OcrOnnxItemKind::Runtime,
            &rt_id,
            true,
        )
        .unwrap();
        assert_eq!(pending.runtime_pending_delete, Some(true));

        write_manifest_cache(
            &ocr_dir,
            &ManifestCache {
                etag: None,
                manifest: make_manifest(
                    platform,
                    "1.24.0",
                    &rt_v2,
                    vec!["https://example.invalid/rt-v2.zip".into()],
                    "1.0.0",
                    &pack_zip,
                    vec!["https://example.invalid/pack.zip".into()],
                ),
            },
        )
        .unwrap();
        let v2_path = root.join("rt-v2.zip");
        std::fs::write(&v2_path, &rt_v2).unwrap();
        let updated = import_local_zip(
            &db,
            &manager,
            OcrOnnxItemKind::Runtime,
            &rt_id,
            &v2_path,
            None,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(updated.runtime.installed_version.as_deref(), Some("1.24.0"));
        assert_eq!(updated.runtime_pending_delete, None);

        // Simulate an orphaned superseded directory left locked during an in-session upgrade.
        let stale_dir = ocr_resources_path(&db).unwrap().join("runtime/1.23.2");
        std::fs::create_dir_all(&stale_dir).unwrap();
        std::fs::write(stale_dir.join("stale.dll"), b"old").unwrap();

        apply_pending_cleanup(&db).unwrap();

        let conn = crate::vocabulary::open(&crate::vocabulary::DatabasePath(db.clone())).unwrap();
        let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
        assert_eq!(
            prefs.onnx_local.active_runtime_version.as_deref(),
            Some("1.24.0")
        );
        assert!(!stale_dir.exists());
        assert!(resolve_active_runtime(&db, &prefs).unwrap().is_file());
        drop(conn);
        drop(ocr_dir);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn locked_runtime_delete_failure_preserves_active_pointer_and_files() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = test_temp_dir("locked-rt-delete");
        let db = test_database(&root);
        let platform = current_platform().unwrap();
        let rt_id = runtime_id_for_platform(platform).unwrap();
        let rt_zip = valid_runtime_zip(platform, b"rt-locked-v1");
        let pack_zip = valid_latin_pack_zip(b"pack-v1");
        let ocr_dir = open_ocr_resources_dir(&db).unwrap();

        write_manifest_cache(
            &ocr_dir,
            &ManifestCache {
                etag: None,
                manifest: make_manifest(
                    platform,
                    "1.23.2",
                    &rt_zip,
                    vec!["https://example.invalid/rt.zip".into()],
                    "1.0.0",
                    &pack_zip,
                    vec!["https://example.invalid/pack.zip".into()],
                ),
            },
        )
        .unwrap();
        let rt_path = root.join("rt.zip");
        let pack_path = root.join("pack.zip");
        std::fs::write(&rt_path, &rt_zip).unwrap();
        std::fs::write(&pack_path, &pack_zip).unwrap();

        let manager = OcrManager::default();
        let downloads = OcrModelDownloads::default();
        import_local_zip(
            &db,
            &manager,
            OcrOnnxItemKind::Runtime,
            &rt_id,
            &rt_path,
            None,
            &mut |_| {},
        )
        .unwrap();
        import_local_zip(
            &db,
            &manager,
            OcrOnnxItemKind::Pack,
            "rapidocr-latin-mobile",
            &pack_path,
            None,
            &mut |_| {},
        )
        .unwrap();

        let conn = crate::vocabulary::open(&crate::vocabulary::DatabasePath(db.clone())).unwrap();
        let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
        let dll_path = resolve_active_runtime(&db, &prefs).unwrap();
        drop(conn);

        // Hold an exclusive handle (no FILE_SHARE_DELETE) so Windows rejects moving/deleting runtime/.
        let lock_handle = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&dll_path)
            .unwrap();

        let err = delete_item_with_runtime_loaded(
            &db,
            &manager,
            &downloads,
            OcrOnnxItemKind::Runtime,
            &rt_id,
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::InvalidResponse);

        let conn = crate::vocabulary::open(&crate::vocabulary::DatabasePath(db.clone())).unwrap();
        let prefs = lexique_storage::ocr_preferences(&conn).unwrap();
        assert_eq!(
            prefs.onnx_local.active_runtime_version.as_deref(),
            Some("1.23.2")
        );
        assert!(is_active_onnx_ready_on_disk(&db, &prefs));
        assert!(dll_path.is_file());
        drop(lock_handle);
        drop(conn);
        drop(ocr_dir);
        std::fs::remove_dir_all(root).unwrap();
    }
}
