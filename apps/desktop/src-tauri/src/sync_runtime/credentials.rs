use super::state::{ClientMode, SyncFailure, SyncState, SyncView};
use crate::{
    google_drive::OAuthConfig, translation_store::CredentialStore, vocabulary::DatabasePath,
};
use lexique_storage as storage;
use rusqlite::Connection;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn random_id() -> Result<String, SyncFailure> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Could not create sync identity")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub(super) fn external_markers() -> Result<PathBuf, SyncFailure> {
    #[cfg(windows)]
    let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let root =
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let root: Option<PathBuf> = None;
    Ok(root
        .ok_or("Sync installation registry unavailable")?
        .join("Lexique/sync-installations"))
}

pub(crate) fn installation(
    db: &mut Connection,
    database: &Path,
    markers: &Path,
) -> Result<bool, SyncFailure> {
    let directory =
        std::fs::canonicalize(database.parent().ok_or("Learning directory unavailable")?)
            .map_err(|e| format!("Could not identify sync installation: {e}"))?;
    let saved: Option<String> = db
        .query_row(
            "SELECT installation_id FROM sync_state WHERE id=1",
            [],
            |r| r.get(0),
        )
        .map_err(SyncFailure::from)?;
    if let Some(id) = &saved {
        if crate::sync_installation::matches_marker(markers, id, &directory)? {
            return Ok(false);
        }
    }
    let id = random_id()?;
    crate::sync_installation::retain_marker(markers, &id, &directory)?;
    storage::rotate_sync_replica(db).map_err(SyncFailure::from)?;
    db.execute("UPDATE sync_state SET installation_id=?1 WHERE id=1", [&id])
        .map_err(SyncFailure::from)?;
    Ok(saved.is_some())
}

pub(super) fn native_credentials(
    path: &DatabasePath,
) -> Result<Arc<dyn CredentialStore + Send + Sync>, SyncFailure> {
    #[cfg(windows)]
    {
        Ok(Arc::new(
            crate::translation_credentials::WindowsCredentials::new(&path.0)?,
        ))
    }
    #[cfg(target_os = "macos")]
    {
        let _ = path;
        Ok(Arc::new(
            crate::translation_credentials_macos::MacCredentials::new()?,
        ))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        Err("Credential storage unavailable on this platform".into())
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ClientConfiguration {
    client_id: String,
    client_secret: String,
}

fn read_configuration(
    credentials: &dyn CredentialStore,
) -> Result<Option<ClientConfiguration>, SyncFailure> {
    credentials
        .read("google_drive_client")?
        .map(|saved| {
            let config = if saved.starts_with('{') {
                serde_json::from_str::<ClientConfiguration>(&saved)
                    .map_err(|_| SyncFailure::from("Invalid saved Google client configuration"))?
            } else {
                ClientConfiguration {
                    client_id: saved,
                    client_secret: String::new(),
                }
            };
            OAuthConfig::byo(config.client_id.clone()).map_err(SyncFailure::from)?;
            Ok(config)
        })
        .transpose()
}

pub(super) fn read_client(
    credentials: &dyn CredentialStore,
) -> Result<Option<String>, SyncFailure> {
    Ok(read_configuration(credentials)?.map(|config| config.client_id))
}

pub(super) fn read_oauth_config(
    credentials: &dyn CredentialStore,
) -> Result<Option<OAuthConfig>, SyncFailure> {
    read_configuration(credentials)?
        .map(|config| {
            if config.client_secret.is_empty() {
                OAuthConfig::byo(config.client_id)
            } else {
                OAuthConfig::settings(config.client_id, config.client_secret)
            }
            .map_err(SyncFailure::from)
        })
        .transpose()
}

pub(super) fn load_client(
    credentials: &dyn CredentialStore,
    view: &mut SyncView,
) -> Option<String> {
    match read_client(credentials) {
        Ok(client) => {
            view.client_mode = if client.is_some() {
                ClientMode::Byo
            } else {
                ClientMode::External
            };
            client
        }
        Err(error) => {
            view.client_mode = ClientMode::Byo;
            view.state = SyncState::ReauthorizationNeeded;
            view.error = Some(format!("Google Drive requires signing in again: {error}"));
            None
        }
    }
}

pub(super) fn save_client(
    credentials: &dyn CredentialStore,
    client: Option<&str>,
    secret: Option<&str>,
) -> Result<bool, SyncFailure> {
    let value = match (client, secret) {
        (Some(id), Some(secret)) => {
            OAuthConfig::settings(id.into(), secret.into()).map_err(SyncFailure::from)?;
            Some(
                serde_json::to_string(&ClientConfiguration {
                    client_id: id.into(),
                    client_secret: secret.into(),
                })
                .map_err(|_| SyncFailure::from("Could not encode Google client configuration"))?,
            )
        }
        (None, None) => None,
        _ => return Err("Google Client ID and Client Secret are required".into()),
    };
    if credentials
        .read("google_drive_client")
        .is_ok_and(|saved| saved == value)
    {
        return Ok(false);
    }
    credentials.clear("google_drive_oauth")?;
    match value {
        Some(value) => credentials.write("google_drive_client", &value)?,
        None => credentials.clear("google_drive_client")?,
    }
    Ok(true)
}
