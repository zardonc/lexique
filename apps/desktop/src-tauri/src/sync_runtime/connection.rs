use super::{
    SyncResponse,
    cloud::{DurableCloud, NativeCloud, NativeOAuth},
    credentials::{random_id, read_oauth_config},
    publish,
    state::{SyncFailure, SyncState, SyncView, read_view, retain_sync_error, status_name},
};
use crate::{
    cloud_dataset::{DatasetDiscovery, DatasetRoot},
    google_drive::{OAuth, OAuthConfig},
    maintenance::MaintenanceCoordinator,
    translation_store::CredentialStore,
    vocabulary::DatabasePath,
};
use lexique_storage as storage;
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::AtomicBool},
};
use tauri::Manager;

pub(super) fn open_database(database: &Path) -> Result<Connection, String> {
    crate::vocabulary::open(&DatabasePath(database.to_owned()))
}

pub(super) fn read_onedrive_upload_session(
    database: &Path,
    root: &str,
    path: &str,
) -> Result<Option<zeroize::Zeroizing<String>>, String> {
    storage::read_sync_upload_session(&open_database(database)?, "onedrive", root, path)
        .map(|value| value.map(zeroize::Zeroizing::new))
        .map_err(|error| error.to_string())
}

pub(super) fn write_onedrive_upload_session(
    database: &Path,
    root: &str,
    path: &str,
    handle: Option<&str>,
) -> Result<(), String> {
    storage::write_sync_upload_session(&open_database(database)?, "onedrive", root, path, handle)
        .map_err(|error| error.to_string())
}

pub(super) fn set_metadata(db: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    db.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [key, value])?;
    Ok(())
}

pub(crate) async fn connection_root(
    google: &NativeCloud,
    folder: Option<String>,
    choice: storage::FirstConnectChoice,
    created_folder: Option<&str>,
    metadata: &wire::DatasetMetadata,
) -> Result<DatasetRoot, SyncFailure> {
    let folder = folder.filter(|id| {
        choice != storage::FirstConnectChoice::NewDataset || Some(id.as_str()) == created_folder
    });
    if let Some(folder) = folder {
        google
            .discover_datasets()
            .await
            .map_err(SyncFailure::from)?
            .into_iter()
            .find(|root| root.folder_id == folder)
            .ok_or("Dataset is no longer available".into())
    } else {
        google
            .create_dataset(metadata)
            .await
            .map_err(SyncFailure::from)
    }
}

pub(crate) async fn bootstrap_empty_dataset<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
) -> Result<Option<storage::SyncReport>, SyncFailure>
where
    R::Error: Into<SyncFailure>,
{
    storage::bootstrap_empty_sync_dataset(db, remote)
        .await
        .map_err(|e| retain_sync_error(db, e))
}

pub(super) fn retain_authorized_account(
    db: &mut Connection,
    email: &str,
) -> Result<(), SyncFailure> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let previous: Option<String> = tx
        .query_row(
            "SELECT value FROM app_metadata WHERE key=?1",
            [super::ACCOUNT_EMAIL],
            |r| r.get(0),
        )
        .optional()?;
    if previous.as_deref() != Some(email) {
        super::commands::unbind_dataset(&tx, SyncState::NeedsFirstConnect)?;
    }
    set_metadata(&tx, super::ACCOUNT_EMAIL, email)?;
    tx.commit()?;
    Ok(())
}

pub(super) fn authorization_state(
    db: &mut Connection,
    datasets: &[DatasetRoot],
) -> Result<SyncState, SyncFailure> {
    let view = read_view(db, false)?;
    if let Some(folder) = view.folder_id {
        if let Some(root) = datasets
            .iter()
            .find(|root| root.folder_id == folder && root.dataset_id == view.dataset_id)
        {
            let state = if view.pending > 0 {
                SyncState::PendingUpload
            } else {
                SyncState::Synced
            };
            db.execute(
                "UPDATE sync_state SET remote_root_name=?1,status=?2 WHERE id=1",
                params![root.name, state.as_str()],
            )?;
            return Ok(state);
        }
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        super::commands::unbind_dataset(&tx, SyncState::NeedsFirstConnect)?;
        tx.commit()?;
    }
    Ok(
        if datasets.len() == 1 && storage::sync_local_is_empty(db)? {
            SyncState::Syncing
        } else {
            SyncState::NeedsFirstConnect
        },
    )
}

pub(super) struct Backend {
    pub(super) db: Connection,
    pub(super) database: PathBuf,
    pub(super) app: tauri::AppHandle,
    pub(super) maintenance: MaintenanceCoordinator,
    pub(super) credentials: Arc<dyn CredentialStore + Send + Sync>,
    pub(super) oauth: Option<NativeOAuth>,
    pub(super) view: Arc<Mutex<SyncView>>,
}

impl Backend {
    pub(super) fn cloud(&mut self) -> Result<NativeCloud, SyncFailure> {
        if self.oauth.is_none() {
            self.oauth = Some(match read_view(&self.db, false)?.provider {
                wire::SyncProvider::GoogleDrive => {
                    let byo = read_oauth_config(self.credentials.as_ref())?;
                    let config = OAuthConfig::resolve(byo).map_err(SyncFailure::from)?;
                    NativeOAuth::Google(Arc::new(OAuth::new(config, self.credentials.clone())?))
                }
                wire::SyncProvider::OneDrive => {
                    let id = super::credentials::read_onedrive_client(self.credentials.as_ref())?
                        .ok_or_else(|| {
                        SyncFailure::from(crate::cloud_error::CloudError::ConfigurationNeeded)
                    })?;
                    NativeOAuth::OneDrive(Arc::new(crate::onedrive::OAuth::new(
                        id,
                        self.credentials.clone(),
                    )?))
                }
            });
        }
        Ok(self.oauth.as_ref().ok_or("OAuth unavailable")?.store())
    }

    pub(super) fn refresh(&self) -> Result<(), SyncFailure> {
        let fresh = read_view(&self.db, false)?;
        publish(&self.app, &self.view, |v| v.refresh(fresh));
        Ok(())
    }

    pub(super) fn bound(&mut self) -> Result<DurableCloud, SyncFailure> {
        let folder: Option<String> = self
            .db
            .query_row(
                "SELECT remote_root_id FROM sync_state WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(SyncFailure::from)?;
        let folder = folder.ok_or("Cloud dataset is not connected")?;
        Ok(self
            .cloud()?
            .bind(&folder)?
            .durable(folder, self.database.clone()))
    }

    pub(super) async fn authorize(&mut self, cancelled: &AtomicBool) -> Result<(), SyncFailure> {
        let metadata = initial_dataset_metadata(&self.db)?;
        {
            let _admission = self.maintenance.admit()?;
            self.db.execute("UPDATE sync_state SET status='reauthorization_needed' WHERE id=1 AND remote_root_id IS NOT NULL", [])?;
        }
        self.cloud()?;
        self.oauth
            .as_ref()
            .ok_or("OAuth unavailable")?
            .authorize()
            .await?;
        let google = self.cloud()?;
        let email = google.account_email().await.map_err(SyncFailure::from)?;
        {
            let _admission = self.maintenance.admit()?;
            retain_authorized_account(&mut self.db, &email)?;
        }
        let fresh = read_view(&self.db, false)?;
        publish(&self.app, &self.view, |v| {
            v.refresh(fresh);
            v.state = SyncState::Authorizing;
            v.datasets.clear();
            v.created_folder_id = None;
            v.report = None;
        });
        let (datasets, created) = match google
            .discover_or_create(metadata.as_ref())
            .await
            .map_err(SyncFailure::from)?
        {
            DatasetDiscovery::Selected { root, created } => {
                let id = created.then(|| root.folder_id.clone());
                (vec![root], id)
            }
            DatasetDiscovery::Choose(roots) => (roots, None),
        };
        let state = {
            let _admission = self.maintenance.admit()?;
            let state = authorization_state(&mut self.db, &datasets)?;
            if created.is_some() {
                SyncState::Syncing
            } else {
                state
            }
        };
        let fresh = read_view(&self.db, false)?;
        publish(&self.app, &self.view, |v| {
            v.refresh(fresh);
            v.account_email = Some(email);
            v.datasets = datasets.clone();
            v.created_folder_id = created.clone();
            v.state = state;
            v.error = None;
        });
        if state != SyncState::Syncing {
            return Ok(());
        }
        if let [root] = datasets.as_slice() {
            if created.is_some() {
                self.connect(
                    Some(root.folder_id.clone()),
                    storage::FirstConnectChoice::NewDataset,
                    cancelled,
                )
                .await?;
            } else {
                let _admission = self.maintenance.admit()?;
                let remote = google.bind(&root.folder_id).map_err(SyncFailure::from)?;
                if let Some(report) = bootstrap_empty_dataset(&mut self.db, &remote).await? {
                    if report.status == storage::SyncStatus::UpToDate {
                        self.db.execute("UPDATE sync_state SET remote_root_id=?1,remote_root_name=?2 WHERE id=1",params![root.folder_id,root.name]).map_err(SyncFailure::from)?;
                    }
                    self.refresh()?;
                    publish(&self.app, &self.view, |v| {
                        v.state = status_name(report.status);
                        v.report = Some(report);
                    });
                }
            }
        }
        Ok(())
    }

    pub(super) async fn connect(
        &mut self,
        folder: Option<String>,
        choice: storage::FirstConnectChoice,
        cancelled: &AtomicBool,
    ) -> Result<SyncResponse, SyncFailure> {
        let google = self.cloud()?;
        let created_folder = self
            .view
            .lock()
            .map_err(|_| "Sync status unavailable")?
            .created_folder_id
            .clone();
        let root = connection_root(
            &google,
            folder,
            choice,
            created_folder.as_deref(),
            &new_dataset_metadata(&self.db)?,
        )
        .await?;
        let created = self
            .view
            .lock()
            .map_err(|_| "Sync status unavailable")?
            .created_folder_id
            .as_ref()
            == Some(&root.folder_id);
        let choice = if created {
            storage::FirstConnectChoice::NewDataset
        } else {
            choice
        };
        let remote = google
            .bind(&root.folder_id)?
            .durable(root.folder_id.clone(), self.database.clone());
        let installation: Option<String> = self
            .db
            .query_row(
                "SELECT installation_id FROM sync_state WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(SyncFailure::from)?;
        let database = DatabasePath(self.database.clone());
        let backup_directory = self
            .database
            .parent()
            .and_then(Path::parent)
            .ok_or("Backup directory unavailable")?
            .join("backups");
        let backup = backup_directory.join(format!("pre-sync-{}.lexique-backup", random_id()?));
        let report = if storage::sync_reconfiguration(&self.db)?.is_some() {
            let maintenance = self.maintenance.begin(cancelled)?;
            let workers = self.app.state::<crate::speech_tasks::SpeechTasks>();
            let _pause = workers.pause(cancelled)?;
            maintenance.close_readers(cancelled)?;
            std::fs::create_dir_all(&backup_directory).map_err(SyncFailure::from)?;
            storage::connect_sync_dataset(&mut self.db, &remote, choice, |_| {
                crate::backup::export_paused(&database, &backup, cancelled)
                    .map(|_| ())
                    .map_err(storage::StorageError::Invalid)
            })
            .await
            .map_err(|e| retain_sync_error(&self.db, e))?
        } else if choice == storage::FirstConnectChoice::ReplaceLocal {
            let prepared = {
                let _admission = self.maintenance.admit()?;
                storage::prepare_sync_replacement(&remote)
                    .await
                    .map_err(|e| retain_sync_error(&self.db, e))?
            };
            if let Some(checkpoint) = prepared.checkpoint {
                let maintenance = self.maintenance.begin(cancelled)?;
                let workers = self.app.state::<crate::speech_tasks::SpeechTasks>();
                let _pause = workers.pause(cancelled)?;
                maintenance.close_readers(cancelled)?;
                std::fs::create_dir_all(&backup_directory).map_err(SyncFailure::from)?;
                storage::replace_sync_checkpoint(&mut self.db, checkpoint, |_| {
                    crate::backup::export_paused(&database, &backup, cancelled)
                        .map(|_| ())
                        .map_err(storage::StorageError::Invalid)
                })
                .map_err(SyncFailure::from)?;
            }
            prepared.report
        } else {
            let _admission = self.maintenance.admit()?;
            storage::connect_sync_dataset(&mut self.db, &remote, choice, |_| {
                Err(storage::StorageError::Invalid(
                    "Replacement backup is unavailable".into(),
                ))
            })
            .await
            .map_err(|e| retain_sync_error(&self.db, e))?
        };
        let _admission = self.maintenance.admit()?;
        if report.status == storage::SyncStatus::UpToDate {
            self.db.execute("UPDATE sync_state SET remote_root_id=?1,remote_root_name=?2,installation_id=?3 WHERE id=1", params![root.folder_id,root.name,installation]).map_err(SyncFailure::from)?;
            self.db
                .execute("DELETE FROM sync_media_anomalies", [])
                .map_err(SyncFailure::from)?;
        }
        self.refresh()?;
        publish(&self.app, &self.view, |v| {
            v.state = status_name(report.status);
            v.report = Some(report);
            v.error = None;
        });
        self.app
            .state::<crate::speech_tasks::SpeechTasks>()
            .wake()?;
        self.status_response()
    }
}

pub(super) fn new_dataset_metadata(db: &Connection) -> Result<wire::DatasetMetadata, SyncFailure> {
    let mut metadata = storage::sync_dataset_metadata(db)?;
    metadata.dataset_id = random_id()?;
    metadata.epoch = 1;
    metadata.created_by_replica = storage::sync_state(db)?.replica_id;
    Ok(metadata)
}

pub(super) fn initial_dataset_metadata(
    db: &Connection,
) -> Result<Option<wire::DatasetMetadata>, SyncFailure> {
    let view = read_view(db, false)?;
    if view.folder_id.is_none() && view.account_email.is_none() {
        new_dataset_metadata(db).map(Some)
    } else {
        Ok(None)
    }
}
