use crate::{speech_cache, speech_tasks::SpeechTasks, vocabulary::DatabasePath};
use cap_fs_ext::OpenOptionsFollowExt;
use cap_primitives::fs::FollowSymlinks;
use cap_std::fs::{Dir, OpenOptions};
use serde::Serialize;
use std::{
    collections::HashSet,
    io::{Cursor, Read, Write},
    path::{Component, Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
    time::Duration,
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

const MAX_ZIP: u64 = 400 * 1024 * 1024;
const MAX_EXPANDED: u64 = 1024 * 1024 * 1024;
static INSTALL: Mutex<()> = Mutex::new(());

#[derive(Serialize)]
pub struct PackStatus {
    installed: bool,
    source: Option<&'static str>,
    download_available: bool,
}

fn expected_hash() -> Result<&'static str, String> {
    option_env!("LEXIQUE_SPEECH_PACK_SHA256")
        .filter(|value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| {
            "This build has no verified speech pack; obtain a build with a pinned resource checksum"
                .into()
        })
}

fn installed_path(database: &Path) -> Result<PathBuf, String> {
    let audio = speech_cache::managed_audio_directory(database)?;
    Ok(audio
        .parent()
        .and_then(Path::parent)
        .ok_or("Invalid application data directory")?
        .join("resources/speech"))
}

fn runtime_file() -> &'static str {
    if cfg!(windows) {
        "runtime/python.exe"
    } else {
        "runtime/bin/python3"
    }
}

pub fn resolve(database: &Path, bundled: &Path) -> Result<PathBuf, String> {
    for path in [bundled.to_path_buf(), installed_path(database)?] {
        if path.join(runtime_file()).is_file() {
            return Ok(path);
        }
    }
    Err("Offline speech pack is not installed; import or download it in Settings → Speech".into())
}

fn status(database: &Path, bundled: &Path) -> Result<PackStatus, String> {
    let source = if bundled.join(runtime_file()).is_file() {
        Some("bundled")
    } else if installed_path(database)?.join(runtime_file()).is_file() {
        Some("installed")
    } else {
        None
    };
    Ok(PackStatus {
        installed: source.is_some(),
        source,
        download_available: expected_hash().is_ok(),
    })
}

fn member_path(name: &str) -> Result<PathBuf, String> {
    if name.contains(['\\', ':']) {
        return Err("Invalid speech archive path".into());
    }
    let path = Path::new(name);
    if !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err("Speech archive path traversal rejected".into());
    }
    let relative = path
        .strip_prefix("speech")
        .map_err(|_| "Speech archive must contain only speech/")?;
    if relative.as_os_str().is_empty() {
        return Err("Empty speech archive entry".into());
    }
    Ok(relative.to_path_buf())
}

fn extract(bytes: &[u8], staged: &Dir) -> Result<(), String> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid speech ZIP: {e}"))?;
    if archive.len() > 20_000 {
        return Err("Too many speech archive entries".into());
    }
    let mut total = 0u64;
    let mut names = HashSet::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?.into_owned();
        if name == "speech/" && entry.is_dir() {
            continue;
        }
        let relative = member_path(name.trim_end_matches('/'))?;
        if !names.insert(relative.to_string_lossy().to_lowercase()) {
            return Err("Duplicate speech archive entry".into());
        }
        if entry.unix_mode().is_some_and(|mode| {
            mode & 0o170000 != 0
                && mode & 0o170000 != if entry.is_dir() { 0o040000 } else { 0o100000 }
        }) {
            return Err("Speech archive links and special files are forbidden".into());
        }
        total = total
            .checked_add(entry.size())
            .ok_or("Speech archive size overflow")?;
        if total > MAX_EXPANDED {
            return Err("Expanded speech archive exceeds limit".into());
        }
        let mut directory = staged.try_clone().map_err(|e| e.to_string())?;
        let parents = if entry.is_dir() {
            relative.as_path()
        } else {
            relative.parent().ok_or("Invalid archive file")?
        };
        for component in parents.components() {
            let Component::Normal(name) = component else {
                return Err("Invalid archive directory".into());
            };
            directory = speech_cache::create_child(
                &directory,
                name.to_str().ok_or("Non-UTF8 speech path")?,
            )?;
        }
        if entry.is_dir() {
            continue;
        }
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create_new(true)
            .follow(FollowSymlinks::No);
        let mut file = directory
            .open_with(
                relative.file_name().ok_or("Invalid archive filename")?,
                &options,
            )
            .map_err(|e| e.to_string())?;
        let size = entry.size();
        let copied = std::io::copy(&mut entry.by_ref().take(size + 1), &mut file)
            .map_err(|e| e.to_string())?;
        if copied != size {
            return Err("Speech archive entry size mismatch".into());
        }
        file.flush()
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use cap_std::fs::PermissionsExt;
            file.set_permissions(cap_std::fs::Permissions::from_mode(
                if entry.unix_mode().is_some_and(|m| m & 0o111 != 0) {
                    0o755
                } else {
                    0o644
                },
            ))
            .map_err(|e| e.to_string())?;
        }
    }
    for name in [
        runtime_file(),
        "inventory.json",
        "assets/voice.bin",
        if cfg!(windows) {
            "opusenc.dll"
        } else {
            "libopusenc.dylib"
        },
    ] {
        if !staged.metadata(name).is_ok_and(|m| m.is_file()) {
            return Err(format!("Incomplete speech pack: {name}"));
        }
    }
    Ok(())
}

fn install(bytes: &[u8], database: &Path, hash: &str) -> Result<(), String> {
    if bytes.len() as u64 > MAX_ZIP || lexique_storage::content_hash(bytes) != hash {
        return Err("Speech pack checksum mismatch or size limit exceeded".into());
    }
    let resources =
        speech_cache::create_child(&speech_cache::data_directory(database)?, "resources")?;
    let _lock = speech_cache::lock(&resources)?;
    if resources.symlink_metadata("speech").is_ok() {
        return Err("A speech pack is already installed; the existing pack was preserved".into());
    }
    let name = format!(
        ".speech-install-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    );
    let staged = speech_cache::create_child(&resources, &name)?;
    let result = extract(bytes, &staged);
    // Windows directory handles must close before publishing the staged directory.
    drop(staged);
    let result = result.and_then(|_| {
        resources
            .rename(&name, &resources, "speech")
            .map_err(|e| format!("Could not publish speech pack: {e}"))
    });
    if result.is_err()
        && let Err(error) = resources.remove_dir_all(&name)
    {
        return Err(format!(
            "{}; staging cleanup failed: {error}",
            result.unwrap_err()
        ));
    }
    result
}

fn asset_name() -> Result<String, String> {
    let (os, arch) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => ("windows", "x64"),
        ("macos", "aarch64") => ("macos", "arm64"),
        ("macos", "x86_64") => ("macos", "x64"),
        _ => return Err("No speech pack is available for this platform".into()),
    };
    Ok(format!("Lexique-speech-{os}-{arch}-v1.zip"))
}

async fn download() -> Result<Vec<u8>, String> {
    let url = format!(
        "https://github.com/zardonc/lexique/releases/download/speech-assets-v1/{}",
        asset_name()?
    );
    let client = reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Speech download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Speech download unavailable: {e}"))?;
    if response.content_length().is_some_and(|size| size > MAX_ZIP) {
        return Err("Speech download exceeds size limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Speech download interrupted: {e}"))?
    {
        if bytes.len() as u64 + chunk.len() as u64 > MAX_ZIP {
            return Err("Speech download exceeds size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[tauri::command]
pub async fn speech_pack_status(
    app: tauri::AppHandle,
    database: State<'_, DatabasePath>,
) -> Result<PackStatus, String> {
    status(
        &database.0,
        &app.path()
            .resource_dir()
            .map_err(|e| e.to_string())?
            .join("speech"),
    )
}

#[tauri::command]
pub async fn speech_pack_install(
    app: tauri::AppHandle,
    database: State<'_, DatabasePath>,
    tasks: State<'_, SpeechTasks>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    online: bool,
) -> Result<PackStatus, String> {
    let _admission = maintenance.admit_reader()?;
    let hash = expected_hash()?;
    let bytes = if online {
        download().await?
    } else {
        let selected = app
            .dialog()
            .file()
            .add_filter("Speech ZIP", &["zip"])
            .blocking_pick_file();
        let Some(path) = selected else {
            return speech_pack_status(app, database).await;
        };
        let path = path.into_path().map_err(|e| e.to_string())?;
        tauri::async_runtime::spawn_blocking(move || {
            let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
            if file.metadata().map_err(|e| e.to_string())?.len() > MAX_ZIP {
                return Err("Speech ZIP exceeds size limit".to_string());
            }
            let mut bytes = Vec::new();
            file.take(MAX_ZIP + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            Ok(bytes)
        })
        .await
        .map_err(|e| e.to_string())??
    };
    let _installation = INSTALL
        .try_lock()
        .map_err(|_| "Speech installation is already running")?;
    let cancelled = AtomicBool::new(false);
    let _pause = tasks.pause(&cancelled)?;
    install(&bytes, &database.0, hash)?;
    tasks.wake()?;
    status(
        &database.0,
        &app.path()
            .resource_dir()
            .map_err(|e| e.to_string())?
            .join("speech"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_archive_traversal_and_platform_paths() {
        for name in [
            "../speech/a",
            "speech/../../a",
            "/speech/a",
            "speech/a:b",
            "speech\\a",
            "other/a",
            "speech/",
        ] {
            assert!(member_path(name).is_err(), "{name}");
        }
        assert_eq!(
            member_path("speech/assets/voice.bin").unwrap(),
            Path::new("assets/voice.bin")
        );
    }
    #[test]
    fn checksum_failure_does_not_create_or_replace_resources() {
        assert!(
            install(
                b"invalid",
                Path::new("does-not-exist/lexique.sqlite3"),
                &"a".repeat(64)
            )
            .unwrap_err()
            .contains("checksum")
        );
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn installs_atomically_and_preserves_existing_pack_on_retry() {
        let root = std::env::temp_dir().join(format!(
            "lexique-speech-pack-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let data = if cfg!(windows) {
            root.join("Lexique-data/data")
        } else {
            root.join("app-data")
        };
        std::fs::create_dir_all(&data).unwrap();
        let database = data.join("lexique.sqlite3");
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in [
            runtime_file(),
            "inventory.json",
            "assets/voice.bin",
            if cfg!(windows) {
                "opusenc.dll"
            } else {
                "libopusenc.dylib"
            },
        ] {
            zip.start_file(
                format!("speech/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"fixture").unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let hash = lexique_storage::content_hash(&bytes);
        install(&bytes, &database, &hash).unwrap();
        let path = installed_path(&database).unwrap();
        assert_eq!(resolve(&database, &root.join("absent")).unwrap(), path);
        assert!(
            install(&bytes, &database, &hash)
                .unwrap_err()
                .contains("preserved")
        );
        assert_eq!(
            std::fs::read(path.join("assets/voice.bin")).unwrap(),
            b"fixture"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
