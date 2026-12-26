use super::state::{ClientMode, SyncFailure, SyncState, SyncView};
use crate::{
    google_drive::OAuthConfig,
    translation_store::{
        CredentialStore, GOOGLE_DRIVE_CLIENT_SLOT, LEGACY_GOOGLE_CLIENT_SLOT, clear_google_oauth,
        read_sync_credential,
    },
    vocabulary::DatabasePath,
};
use lexique_storage as storage;
use rusqlite::Connection;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use zeroize::Zeroizing;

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
    client_secret: Zeroizing<String>,
}

fn read_configuration(
    credentials: &dyn CredentialStore,
) -> Result<Option<OAuthConfig>, SyncFailure> {
    read_sync_credential(
        credentials,
        GOOGLE_DRIVE_CLIENT_SLOT,
        LEGACY_GOOGLE_CLIENT_SLOT,
    )?
    .map(|saved| {
        if saved.starts_with('{') {
            let config = serde_json::from_str::<ClientConfiguration>(&saved)
                .map_err(|_| SyncFailure::from("Invalid saved Google client configuration"))?;
            OAuthConfig::settings(config.client_id, config.client_secret.to_string())
        } else {
            OAuthConfig::byo(saved.to_string())
        }
        .map_err(SyncFailure::from)
    })
    .transpose()
}

pub(super) fn read_client(
    credentials: &dyn CredentialStore,
) -> Result<Option<String>, SyncFailure> {
    Ok(read_configuration(credentials)?.map(|config| config.client_id().to_owned()))
}

pub(super) fn read_oauth_config(
    credentials: &dyn CredentialStore,
) -> Result<Option<OAuthConfig>, SyncFailure> {
    read_configuration(credentials).map_err(|error| SyncFailure {
        state: SyncState::ConfigurationNeeded,
        message: format!("Google Drive client configuration unavailable: {error}"),
    })
}

pub(super) fn load_client(credentials: &dyn CredentialStore, view: &mut SyncView) {
    if view.provider != lexique_sync::SyncProvider::GoogleDrive {
        view.default_client_available = false;
        match read_onedrive_client(credentials) {
            Ok(client) => {
                view.client_mode = if client.is_some() {
                    ClientMode::Byo
                } else {
                    ClientMode::External
                }
            }
            Err(error) => {
                view.state = SyncState::ConfigurationNeeded;
                view.error = Some(error.to_string());
            }
        }
        return;
    }
    match read_client(credentials) {
        Ok(client) => {
            view.client_mode = if client.is_some() {
                ClientMode::Byo
            } else {
                ClientMode::External
            };
        }
        Err(error) => {
            view.client_mode = ClientMode::Byo;
            view.state = SyncState::ConfigurationNeeded;
            view.error = Some(format!(
                "Google Drive client configuration unavailable: {error}"
            ));
        }
    }
}

pub(super) fn read_onedrive_client(
    credentials: &dyn CredentialStore,
) -> Result<Option<String>, SyncFailure> {
    credentials
        .read(crate::translation_store::ONEDRIVE_CLIENT_SLOT)?
        .map(|id| {
            if valid_onedrive_client(&id) {
                Ok(id)
            } else {
                Err("sync_onedrive_invalid_client_id".into())
            }
        })
        .transpose()
}

fn valid_onedrive_client(id: &str) -> bool {
    crate::onedrive::valid_client_id(id)
}

pub(super) fn validate_provider_client(
    provider: lexique_sync::SyncProvider,
    client: Option<&str>,
    secret: Option<&str>,
) -> Result<(), SyncFailure> {
    if provider == lexique_sync::SyncProvider::GoogleDrive {
        return validate_client(client, secret);
    }
    if secret.is_some() {
        return Err("sync_onedrive_secret_forbidden".into());
    }
    match client {
        Some(id) if !valid_onedrive_client(id) => Err("sync_onedrive_invalid_client_id".into()),
        _ => Ok(()),
    }
}

pub(super) fn save_provider_client(
    credentials: &dyn CredentialStore,
    provider: lexique_sync::SyncProvider,
    client: Option<&str>,
    secret: Option<&str>,
) -> Result<bool, SyncFailure> {
    if provider == lexique_sync::SyncProvider::GoogleDrive {
        return save_client(credentials, client, secret);
    }
    validate_provider_client(provider, client, secret)?;
    use crate::translation_store::{ONEDRIVE_CLIENT_SLOT, ONEDRIVE_OAUTH_SLOT};
    let previous = credentials.read(ONEDRIVE_CLIENT_SLOT)?.map(Zeroizing::new);
    if previous.as_deref().map(String::as_str) == client {
        return Ok(false);
    }
    match client {
        Some(id) => credentials.write(ONEDRIVE_CLIENT_SLOT, id)?,
        None => credentials.clear(ONEDRIVE_CLIENT_SLOT)?,
    }
    if let Err(error) = credentials.clear(ONEDRIVE_OAUTH_SLOT) {
        let restored = match previous {
            Some(saved) => credentials.write(ONEDRIVE_CLIENT_SLOT, &saved),
            None => credentials.clear(ONEDRIVE_CLIENT_SLOT),
        };
        return Err(match restored {
            Ok(()) => error.into(),
            Err(restore) => {
                format!("{error}; could not restore OneDrive client configuration: {restore}")
                    .into()
            }
        });
    }
    Ok(true)
}

pub(super) fn validate_client(
    client: Option<&str>,
    secret: Option<&str>,
) -> Result<(), SyncFailure> {
    client_configuration(client, secret).map(|_| ())
}

fn client_configuration(
    client: Option<&str>,
    secret: Option<&str>,
) -> Result<Option<ClientConfiguration>, SyncFailure> {
    match (client, secret) {
        (Some(id), Some(secret)) => {
            OAuthConfig::settings(id.into(), secret.into()).map_err(SyncFailure::from)?;
            Ok(Some(ClientConfiguration {
                client_id: id.into(),
                client_secret: Zeroizing::new(secret.into()),
            }))
        }
        (None, None) => Ok(None),
        _ => Err("Google Client ID and Client Secret are required".into()),
    }
}

pub(super) fn save_client(
    credentials: &dyn CredentialStore,
    client: Option<&str>,
    secret: Option<&str>,
) -> Result<bool, SyncFailure> {
    let value = client_configuration(client, secret)?
        .map(|config| serde_json::to_string(&config).map(Zeroizing::new))
        .transpose()
        .map_err(|_| SyncFailure::from("Could not encode Google client configuration"))?;
    let previous = read_sync_credential(
        credentials,
        GOOGLE_DRIVE_CLIENT_SLOT,
        LEGACY_GOOGLE_CLIENT_SLOT,
    );
    if previous.as_ref().is_ok_and(|saved| saved == &value) {
        return Ok(false);
    }
    match &value {
        Some(value) => credentials.write(GOOGLE_DRIVE_CLIENT_SLOT, &value)?,
        None => {
            credentials.clear(LEGACY_GOOGLE_CLIENT_SLOT)?;
            credentials.clear(GOOGLE_DRIVE_CLIENT_SLOT)?;
        }
    }
    if let Err(error) = clear_google_oauth(credentials) {
        let restored = match previous {
            Ok(Some(saved)) => credentials.write(GOOGLE_DRIVE_CLIENT_SLOT, &saved),
            Ok(None) => credentials.clear(GOOGLE_DRIVE_CLIENT_SLOT),
            Err(error) => Err(error),
        };
        return Err(match restored {
            Ok(()) => SyncFailure::from(error),
            Err(restore) => SyncFailure {
                state: SyncState::ConfigurationNeeded,
                message: format!(
                    "{error}; could not restore Google client configuration: {restore}"
                ),
            },
        });
    }
    Ok(true)
}
