use super::{
    CycleHistory, MediaAnomaly, RepairChoice, SyncAction, SyncResponse,
    connection::Backend,
    credentials::save_client,
    publish,
    state::{ClientMode, SyncFailure, SyncState},
};
use lexique_storage as storage;
use std::sync::atomic::AtomicBool;
use tauri::Manager;

impl Backend {
    pub(super) async fn perform(
        &mut self,
        action: SyncAction,
        cancelled: &AtomicBool,
    ) -> Result<SyncResponse, SyncFailure> {
        match action {
            SyncAction::Disconnect {} => {
                let _admission = self.maintenance.admit()?;
                self.db
                    .execute(
                        "DELETE FROM app_metadata WHERE key='sync-account-email' OR key LIKE 'sync-drive-inventory:%'",
                        [],
                    )
                    .map_err(SyncFailure::from)?;
                self.db.execute("UPDATE sync_state SET drive_folder_id=NULL,drive_folder_name=NULL,drive_changes_page_token=NULL,status='disconnected' WHERE id=1", []).map_err(SyncFailure::from)?;
                let revoked = match self.google() {
                    Ok(_) => self
                        .oauth
                        .as_ref()
                        .ok_or("OAuth unavailable")?
                        .disconnect()
                        .await
                        .map_err(SyncFailure::from),
                    Err(error) => {
                        self.credentials
                            .clear("google_drive_oauth")
                            .map_err(|clear| SyncFailure {
                                state: error.state,
                                message: format!(
                                    "{error}; could not clear Google credentials: {clear}"
                                ),
                            })?;
                        Err(error)
                    }
                };
                self.oauth = None;
                self.refresh()?;
                publish(&self.app, &self.view, |v| {
                    v.state = SyncState::Disconnected;
                    v.account_email = None;
                    v.datasets.clear();
                });
                revoked?;
                Ok(SyncResponse::Status(
                    self.view
                        .lock()
                        .map_err(|_| "Sync status unavailable")?
                        .clone(),
                ))
            }
            SyncAction::Datasets {} => Ok(SyncResponse::Datasets(
                self.google()?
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
                    let google = self.google()?;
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
                Ok(SyncResponse::Status(
                    self.view
                        .lock()
                        .map_err(|_| "Sync status unavailable")?
                        .clone(),
                ))
            }
            SyncAction::Client { client_id } => {
                let _admission = self.maintenance.admit()?;
                if !save_client(self.credentials.as_ref(), client_id.as_deref())? {
                    return Ok(SyncResponse::Status(
                        self.view
                            .lock()
                            .map_err(|_| "Sync status unavailable")?
                            .clone(),
                    ));
                }
                self.db.execute("UPDATE sync_state SET drive_folder_id=NULL,drive_folder_name=NULL,drive_changes_page_token=NULL,status='reauthorization_needed' WHERE id=1", []).map_err(SyncFailure::from)?;
                self.db
                    .execute(
                        "DELETE FROM app_metadata WHERE key='sync-account-email' OR key LIKE 'sync-drive-inventory:%'",
                        [],
                    )
                    .map_err(SyncFailure::from)?;
                self.byo = client_id;
                self.oauth = None;
                self.refresh()?;
                publish(&self.app, &self.view, |v| {
                    v.client_mode = if self.byo.is_some() {
                        ClientMode::Byo
                    } else {
                        ClientMode::External
                    };
                    v.state = SyncState::ReauthorizationNeeded;
                    v.account_email = None;
                });
                Ok(SyncResponse::Status(
                    self.view
                        .lock()
                        .map_err(|_| "Sync status unavailable")?
                        .clone(),
                ))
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
