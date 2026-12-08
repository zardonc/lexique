use super::{
    SyncResponse,
    credentials::{random_id, read_client},
    drive::DurableDrive,
    publish,
    state::{SyncFailure, SyncState, SyncView, read_view, retain_sync_error, status_name},
};
use crate::{
    google_drive::{DatasetDiscovery, DatasetRoot, GoogleDriveStore, OAuth, OAuthConfig},
    maintenance::MaintenanceCoordinator,
    translation_store::CredentialStore,
    vocabulary::DatabasePath,
};
use lexique_storage as storage;
use lexique_sync as wire;
use rusqlite::{Connection, params};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::AtomicBool},
};
use tauri::Manager;

pub(crate) async fn connection_root(
    google: &GoogleDriveStore,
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

pub(super) struct Backend {
    pub(super) db: Connection,
    pub(super) database: PathBuf,
    pub(super) app: tauri::AppHandle,
    pub(super) maintenance: MaintenanceCoordinator,
    pub(super) credentials: Arc<dyn CredentialStore + Send + Sync>,
    pub(super) oauth: Option<Arc<OAuth>>,
    pub(super) byo: Option<String>,
    pub(super) view: Arc<Mutex<SyncView>>,
}

impl Backend {
    pub(super) fn google(&mut self) -> Result<GoogleDriveStore, SyncFailure> {
        if self.oauth.is_none() {
            self.byo = read_client(self.credentials.as_ref()).map_err(|error| SyncFailure {
                state: SyncState::ReauthorizationNeeded,
                message: format!("Google Drive requires signing in again: {error}"),
            })?;
            let byo = self
                .byo
                .as_ref()
                .map(|id| OAuthConfig::byo(id.clone()))
                .transpose()
                .map_err(SyncFailure::from)?;
            let config = OAuthConfig::resolve(byo).map_err(SyncFailure::from)?;
            self.oauth = Some(Arc::new(
                OAuth::new(config, self.credentials.clone()).map_err(SyncFailure::from)?,
            ));
        }
        Ok(GoogleDriveStore::new(
            self.oauth.as_ref().ok_or("OAuth unavailable")?.clone(),
        ))
    }

    pub(super) fn refresh(&self) -> Result<(), SyncFailure> {
        let fresh = read_view(&self.db, false)?;
        publish(&self.app, &self.view, |v| v.refresh(fresh));
        Ok(())
    }

    pub(super) fn bound(&mut self) -> Result<DurableDrive, SyncFailure> {
        let folder: Option<String> = self
            .db
            .query_row(
                "SELECT drive_folder_id FROM sync_state WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(SyncFailure::from)?;
        let folder = folder.ok_or("Google Drive dataset is not connected")?;
        Ok(DurableDrive {
            store: self.google()?.bind(&folder).map_err(SyncFailure::from)?,
            folder,
            database: self.database.clone(),
        })
    }

    pub(super) async fn authorize(&mut self, cancelled: &AtomicBool) -> Result<(), SyncFailure> {
        self.google()?;
        let oauth = self.oauth.as_ref().ok_or("OAuth unavailable")?.clone();
        let pending = oauth.begin().await.map_err(SyncFailure::from)?;
        pending.open_browser().await.map_err(SyncFailure::from)?;
        oauth.finish(pending).await.map_err(SyncFailure::from)?;
        let google = self.google()?;
        let email = google.account_email().await.map_err(SyncFailure::from)?;
        {
            let _admission = self.maintenance.admit()?;
            self.db.execute("INSERT INTO app_metadata(key,value) VALUES('sync-account-email',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [&email]).map_err(SyncFailure::from)?;
        }
        let metadata = self.metadata(false)?;
        let (datasets, created) = match google
            .discover_or_create(&metadata)
            .await
            .map_err(SyncFailure::from)?
        {
            DatasetDiscovery::Selected { root, created } => {
                let id = created.then(|| root.folder_id.clone());
                (vec![root], id)
            }
            DatasetDiscovery::Choose(roots) => (roots, None),
        };
        let automatic = datasets.len() == 1
            && (created.is_some()
                || storage::sync_local_is_empty(&self.db).map_err(SyncFailure::from)?);
        publish(&self.app, &self.view, |v| {
            v.account_email = Some(email);
            v.datasets = datasets.clone();
            v.created_folder_id = created.clone();
            v.state = if automatic {
                SyncState::Syncing
            } else {
                SyncState::NeedsFirstConnect
            };
            v.error = None;
        });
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
                        self.db.execute("UPDATE sync_state SET drive_folder_id=?1,drive_folder_name=?2 WHERE id=1",params![root.folder_id,root.name]).map_err(SyncFailure::from)?;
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

    pub(super) fn metadata(&self, fresh: bool) -> Result<wire::DatasetMetadata, SyncFailure> {
        let state = storage::sync_state(&self.db).map_err(SyncFailure::from)?;
        let (created_at, created_by_replica) = self
            .db
            .query_row(
                "SELECT created_at,created_by_replica FROM sync_state WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(SyncFailure::from)?;
        Ok(wire::DatasetMetadata {
            protocol_version: 1,
            dataset_id: if fresh {
                random_id()?
            } else {
                state.dataset_id
            },
            epoch: if fresh { 1 } else { state.epoch },
            encryption: "none".into(),
            created_at,
            created_by_replica: if fresh {
                state.replica_id
            } else {
                created_by_replica
            },
        })
    }

    pub(super) async fn connect(
        &mut self,
        folder: Option<String>,
        choice: storage::FirstConnectChoice,
        cancelled: &AtomicBool,
    ) -> Result<SyncResponse, SyncFailure> {
        let google = self.google()?;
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
            &self.metadata(true)?,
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
        let remote = DurableDrive {
            store: google.bind(&root.folder_id).map_err(SyncFailure::from)?,
            folder: root.folder_id.clone(),
            database: self.database.clone(),
        };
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
        let report = if choice == storage::FirstConnectChoice::ReplaceLocal {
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
            self.db.execute("UPDATE sync_state SET drive_folder_id=?1,drive_folder_name=?2,installation_id=?3 WHERE id=1", params![root.folder_id,root.name,installation]).map_err(SyncFailure::from)?;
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
        Ok(SyncResponse::Status(
            self.view
                .lock()
                .map_err(|_| "Sync status unavailable")?
                .clone(),
        ))
    }
}
