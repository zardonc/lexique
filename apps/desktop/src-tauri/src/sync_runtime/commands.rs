use super::{
    CycleHistory, MediaAnomaly, RepairChoice, SyncAction, SyncResponse,
    connection::{Backend, set_metadata},
    credentials::save_provider_client,
    publish,
    state::{SyncFailure, SyncState},
};
use crate::google_drive::DriveError;
use lexique_storage as storage;
use std::sync::atomic::AtomicBool;
use tauri::Manager;

pub(super) fn reset_connection(
    db: &mut rusqlite::Connection,
    state: SyncState,
) -> Result<(), SyncFailure> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute(
        "DELETE FROM app_metadata WHERE key IN (?1,?2)",
        [super::ACCOUNT_EMAIL, super::DISCONNECT_PENDING],
    )?;
    storage::clear_sync_membership_state(&tx)?;
    unbind_dataset(&tx, state)?;
    tx.commit()?;
    Ok(())
}

pub(super) fn unbind_dataset(
    db: &rusqlite::Connection,
    state: SyncState,
) -> Result<(), SyncFailure> {
    db.execute(
        "DELETE FROM app_metadata WHERE key LIKE 'sync-inventory:'||(SELECT provider FROM sync_state WHERE id=1)||':%'",
        [],
    )?;
    db.execute("DELETE FROM sync_upload_sessions WHERE provider=(SELECT provider FROM sync_state WHERE id=1)", [])?;
    db.execute("UPDATE sync_state SET remote_root_id=NULL,remote_root_name=NULL,remote_cursor=NULL,status=?1 WHERE id=1", [state.as_str()])?;
    Ok(())
}

pub(super) fn reset_connection_after_disconnect(
    db: &mut rusqlite::Connection,
    result: &Result<(), DriveError>,
) -> Result<(), SyncFailure> {
    if let Err(error @ DriveError::DisconnectCleanup { .. }) = result {
        return Err(error.clone().into());
    }
    reset_connection(db, SyncState::Disconnected)
}

impl Backend {
    pub(super) fn status_response(&self) -> Result<SyncResponse, SyncFailure> {
        Ok(SyncResponse::Status(
            self.view
                .lock()
                .map_err(|_| "Sync status unavailable")?
                .clone(),
        ))
    }

    pub(super) async fn perform(
        &mut self,
        action: SyncAction,
        cancelled: &AtomicBool,
    ) -> Result<SyncResponse, SyncFailure> {
        match action {
            SyncAction::RetireReplica {
                replica_id,
                confirmed,
            } => {
                let _admission = self.maintenance.admit()?;
                let remote = self.bound()?;
                storage::retire_sync_replica(&mut self.db, &remote, &replica_id, confirmed)
                    .await
                    .map_err(|error| super::state::retain_sync_error(&self.db, error))?;
                self.refresh()?;
                self.status_response()
            }
            SyncAction::Provider { provider } => {
                let _admission = self.maintenance.admit()?;
                let tx = self
                    .db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let current = super::state::read_view(&tx, false)?;
                current.check_provider(provider)?;
                tx.execute(
                    "UPDATE sync_state SET status=CASE WHEN provider!=?1 THEN 'disconnected' ELSE status END,provider=?1 WHERE id=1",
                    [provider.as_str()],
                )?;
                tx.commit()?;
                if current.provider != provider {
                    self.oauth = None;
                }
                self.refresh()?;
                if current.provider != provider {
                    publish(&self.app, &self.view, |view| {
                        view.client_saved(false);
                        super::credentials::load_client(self.credentials.as_ref(), view);
                    });
                }
                self.status_response()
            }
            SyncAction::Disconnect {} => {
                let _admission = self.maintenance.admit()?;
                // Commit the intent before OAuth I/O so interruption cannot resume syncing.
                set_metadata(&self.db, super::DISCONNECT_PENDING, "true")?;
                self.refresh()?;
                let revoked = match self.cloud() {
                    Ok(_) => {
                        let result = self
                            .oauth
                            .as_ref()
                            .ok_or("OAuth unavailable")?
                            .disconnect()
                            .await;
                        reset_connection_after_disconnect(&mut self.db, &result)?;
                        result.map_err(SyncFailure::from)
                    }
                    Err(error) => {
                        let provider = super::state::read_view(&self.db, false)?.provider;
                        let clear = match provider {
                            lexique_sync::SyncProvider::GoogleDrive => {
                                crate::translation_store::clear_google_oauth(
                                    self.credentials.as_ref(),
                                )
                            }
                            lexique_sync::SyncProvider::OneDrive => self
                                .credentials
                                .clear(crate::translation_store::ONEDRIVE_OAUTH_SLOT),
                        };
                        clear.map_err(|clear| error.credential_cleanup_failed(clear))?;
                        reset_connection(&mut self.db, SyncState::Disconnected)?;
                        Err(error)
                    }
                };
                self.oauth = None;
                self.refresh()?;
                publish(&self.app, &self.view, |v| {
                    v.state = SyncState::Disconnected;
                    v.account_email = None;
                    v.datasets.clear();
                    v.created_folder_id = None;
                    v.report = None;
                    v.error = None;
                });
                revoked.map_err(|error| SyncFailure {
                    state: SyncState::Disconnected,
                    message: error.message,
                })?;
                self.status_response()
            }
            SyncAction::Datasets {} => Ok(SyncResponse::Datasets(
                self.cloud()?
                    .discover_datasets()
                    .await
                    .map_err(SyncFailure::from)?,
            )),
            SyncAction::Preview { folder_id } => {
                let local = {
                    let _reader = self.maintenance.admit_reader()?;
                    storage::sync_dataset_summary(&self.db).map_err(SyncFailure::from)?
                };
                let remote = if let Some(folder) = folder_id {
                    let google = self.cloud()?;
                    if !google
                        .discover_datasets()
                        .await
                        .map_err(SyncFailure::from)?
                        .iter()
                        .any(|root| root.folder_id == folder)
                    {
                        return Err("Dataset is no longer available".into());
                    }
                    let remote = google.bind(&folder).map_err(SyncFailure::from)?;
                    Some(
                        storage::preview_sync_dataset(&remote)
                            .await
                            .map_err(SyncFailure::from)?,
                    )
                } else {
                    None
                };
                let local_empty =
                    storage::sync_local_is_empty(&self.db).map_err(SyncFailure::from)?;
                Ok(SyncResponse::Preview {
                    local,
                    local_empty,
                    remote,
                })
            }
            SyncAction::CreateDataset {} => {
                self.connect(None, storage::FirstConnectChoice::NewDataset, cancelled)
                    .await
            }
            SyncAction::Connect { folder_id, choice } => {
                self.connect(folder_id, choice, cancelled).await
            }
            SyncAction::Interval { minutes } => {
                let _admission = self.maintenance.admit()?;
                self.db
                    .execute(
                        "UPDATE sync_state SET auto_sync_interval_min=?1 WHERE id=1",
                        [minutes],
                    )
                    .map_err(SyncFailure::from)?;
                self.refresh()?;
                self.status_response()
            }
            SyncAction::Client {
                client_id,
                client_secret,
            } => {
                let _admission = self.maintenance.admit()?;
                let saved = save_provider_client(
                    self.credentials.as_ref(),
                    super::state::read_view(&self.db, false)?.provider,
                    client_id.as_deref(),
                    client_secret.as_ref().map(|secret| secret.as_str()),
                );
                if saved.is_err() {
                    self.oauth = None;
                }
                if !saved? {
                    return self.status_response();
                }
                self.oauth = None;
                reset_connection(&mut self.db, SyncState::Disconnected)?;
                self.refresh()?;
                publish(&self.app, &self.view, |v| {
                    v.client_saved(client_id.is_some());
                });
                self.status_response()
            }
            SyncAction::History { limit } => {
                let rows = self.db.prepare("SELECT started_at,finished_at,status,applied,published,pending,error FROM sync_cycle_history ORDER BY id DESC LIMIT ?1").map_err(SyncFailure::from)?
                    .query_map([limit], |r| Ok(CycleHistory { started_at:r.get(0)?,finished_at:r.get(1)?,status:r.get(2)?,applied:r.get(3)?,published:r.get(4)?,pending:r.get(5)?,error:r.get(6)? })).map_err(SyncFailure::from)?
                    .collect::<Result<Vec<_>,_>>().map_err(SyncFailure::from)?;
                Ok(SyncResponse::History(rows))
            }
            SyncAction::Conflicts {} => Ok(SyncResponse::Conflicts(
                storage::sync_conflicts(&self.db).map_err(SyncFailure::from)?,
            )),
            SyncAction::CardHistory { card_sync_id } => Ok(SyncResponse::CardHistory(
                storage::sync_card_history(&self.db, &card_sync_id).map_err(SyncFailure::from)?,
            )),
            SyncAction::Resolve {
                conflict_id,
                selected_op_id,
                result,
            } => {
                let _admission = self.maintenance.admit()?;
                let op = if let Some(selected) = selected_op_id {
                    storage::resolve_sync_conflict_branch(&mut self.db, &conflict_id, &selected)
                } else {
                    storage::resolve_sync_conflict(
                        &mut self.db,
                        &conflict_id,
                        result.ok_or("Conflict result is required")?,
                    )
                }
                .map_err(SyncFailure::from)?;
                self.refresh()?;
                self.app
                    .state::<crate::speech_tasks::SpeechTasks>()
                    .wake()?;
                Ok(SyncResponse::Resolution(op))
            }
            SyncAction::MediaAnomalies {} => {
                let rows = self
                    .db
                    .prepare("SELECT path,reason FROM sync_media_anomalies ORDER BY path")
                    .map_err(SyncFailure::from)?
                    .query_map([], |r| {
                        Ok(MediaAnomaly {
                            path: r.get(0)?,
                            reason: r.get(1)?,
                        })
                    })
                    .map_err(SyncFailure::from)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(SyncFailure::from)?;
                Ok(SyncResponse::MediaAnomalies(rows))
            }
            SyncAction::Repair {
                choice: RepairChoice::NewDataset,
            } => {
                self.connect(None, storage::FirstConnectChoice::NewDataset, cancelled)
                    .await
            }
            SyncAction::Repair {
                choice: RepairChoice::Recheck,
            } => Err("Recheck must run through the cycle coordinator".into()),
            _ => Err("Invalid queued sync action".into()),
        }
    }
}
