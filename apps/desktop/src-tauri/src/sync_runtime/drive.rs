use super::connection::{open_database, set_metadata};
use crate::cloud_error::CloudError;
use crate::google_drive::GoogleDriveStore;
use lexique_storage as storage;
use lexique_sync as wire;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const INVENTORY_PREFIX: &str = "sync-inventory:google_drive:";
pub(super) const INVENTORY_PATTERN: &str = "sync-inventory:google_drive:%";

pub(super) fn clear_inventory(db: &rusqlite::Connection) -> Result<(), rusqlite::Error> {
    db.execute(
        "DELETE FROM app_metadata WHERE key LIKE ?1",
        [INVENTORY_PATTERN],
    )?;
    db.execute(
        "DELETE FROM app_metadata WHERE key LIKE 'sync-inventory:onedrive:%'",
        [],
    )?;
    Ok(())
}

pub(super) struct DurableDrive {
    pub(super) store: GoogleDriveStore,
    pub(super) folder: String,
    pub(super) database: PathBuf,
}

#[derive(Deserialize, Serialize)]
struct DriveUploadSession {
    file_id: String,
}

#[derive(Deserialize, Serialize)]
pub(super) struct DriveInventory {
    pub(super) objects: Vec<wire::RemoteObject>,
    pub(super) token: String,
    #[serde(default)]
    pub(super) rescanned_at: Option<i64>,
}

pub(super) fn rescan_due(inventory: &DriveInventory, now: i64) -> bool {
    inventory
        .rescanned_at
        .is_none_or(|at| now < at || now.saturating_sub(at) >= 86_400)
}

pub(super) fn update_inventory(
    objects: &mut Vec<wire::RemoteObject>,
    page: &crate::google_drive::ChangePage,
) {
    if page.rescanned {
        objects.clear();
    }
    objects.retain(|object| {
        !page.removed_ids.contains(&object.object_id)
            && !page
                .objects
                .iter()
                .any(|changed| changed.object_id == object.object_id)
    });
    objects.extend(page.objects.iter().cloned());
}

pub(super) fn retain_anomaly(database: &Path, path: &str, reason: &str) -> Result<(), String> {
    let db = open_database(database)?;
    db.execute("INSERT INTO sync_media_anomalies(path,reason) VALUES(?1,?2) ON CONFLICT(path) DO UPDATE SET reason=excluded.reason", params![path,reason]).map_err(|e| e.to_string())?;
    Ok(())
}

impl wire::RemoteSyncStore for DurableDrive {
    type Error = DurableError;
    fn supports_delete(&self) -> bool {
        true
    }
    async fn delete(
        &self,
        object: &wire::ManagedDelete,
    ) -> Result<wire::DeleteOutcome, Self::Error> {
        self.store.delete(object).await.map_err(Into::into)
    }
    async fn list(
        &self,
        prefix: &str,
        _cursor: Option<&str>,
    ) -> Result<wire::RemotePage, Self::Error> {
        let key = format!("{INVENTORY_PREFIX}{}", self.folder);
        let json: Option<String> = {
            let db = open_database(&self.database).map_err(DurableError::Storage)?;
            db.query_row("SELECT value FROM app_metadata WHERE key=?1", [&key], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| DurableError::Storage(e.to_string()))?
        };
        let cache: Option<DriveInventory> = json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).timestamp();
        let (mut objects, mut cursor, mut rescanned_at) = match cache {
            Some(cache) if !rescan_due(&cache, now) => {
                (cache.objects, Some(cache.token), cache.rescanned_at)
            }
            _ => (Vec::new(), None, None),
        };
        let token = loop {
            let page = self.store.changes(cursor.as_deref()).await?;
            if page.rescanned {
                rescanned_at = Some(now);
            }
            update_inventory(&mut objects, &page);
            if let Some(token) = page.new_start_page_token {
                break token;
            }
            cursor = page.next_page_token;
        };
        let inventory = DriveInventory {
            objects,
            token,
            rescanned_at,
        };
        let json =
            serde_json::to_string(&inventory).map_err(|e| DurableError::Storage(e.to_string()))?;
        let mut db = open_database(&self.database).map_err(DurableError::Storage)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        set_metadata(&tx, &key, &json).map_err(|e| DurableError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE sync_state SET remote_cursor=?1 WHERE id=1 AND provider='google_drive' AND remote_root_id=?2",
            params![inventory.token, self.folder],
        )
        .map_err(|e| DurableError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        Ok(wire::RemotePage {
            objects: inventory
                .objects
                .into_iter()
                .filter(|object| object.path.starts_with(prefix))
                .collect(),
            next_cursor: None,
        })
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, Self::Error> {
        let result = self.store.get(path, max).await;
        if matches!(result, Err(CloudError::Conflict | CloudError::NotFound)) {
            retain_anomaly(
                &self.database,
                path,
                &result
                    .as_ref()
                    .err()
                    .expect("Error was matched")
                    .to_string(),
            )
            .map_err(|detail| DurableError::Retention {
                cause: result.as_ref().err().expect("Error was matched").clone(),
                detail,
            })?;
        }
        result.map_err(Into::into)
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, Self::Error> {
        let existing = {
            let db = open_database(&self.database).map_err(DurableError::Storage)?;
            storage::read_sync_upload_session(&db, "google_drive", &self.folder, path)
                .map_err(|e| DurableError::Storage(e.to_string()))?
        };
        let existing = existing
            .as_deref()
            .map(serde_json::from_str::<DriveUploadSession>)
            .transpose()
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        let id = if let Some(id) = existing {
            id.file_id
        } else {
            let id = self.store.generate_id().await?;
            let mut db = open_database(&self.database).map_err(DurableError::Storage)?;
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| DurableError::Storage(e.to_string()))?;
            let handle = serde_json::to_string(&DriveUploadSession {
                file_id: id.clone(),
            })
            .map_err(|e| DurableError::Storage(e.to_string()))?;
            storage::create_sync_upload_session(&tx, "google_drive", &self.folder, path, &handle)
                .map_err(|e| DurableError::Storage(e.to_string()))?;
            storage::retain_sync_batch_drive_id(&tx, path, &id)
                .map_err(|e| DurableError::Storage(e.to_string()))?;
            tx.commit()
                .map_err(|e| DurableError::Storage(e.to_string()))?;
            id
        };
        let result = self.store.put_reserved(path, bytes, &id).await;
        if matches!(result, Err(CloudError::Conflict)) {
            retain_anomaly(
                &self.database,
                path,
                "Google Drive immutable object differs",
            )
            .map_err(|detail| DurableError::Retention {
                cause: CloudError::Conflict,
                detail,
            })?;
        }
        result.map_err(Into::into)
    }
}

#[derive(Debug)]
pub(super) enum DurableError {
    Drive(CloudError),
    Storage(String),
    Retention { cause: CloudError, detail: String },
}
impl From<CloudError> for DurableError {
    fn from(e: CloudError) -> Self {
        Self::Drive(e)
    }
}
impl std::fmt::Display for DurableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Drive(e) => write!(f, "{e}"),
            Self::Storage(e) => write!(f, "Native sync storage failed: {e}"),
            Self::Retention { cause, detail } => {
                write!(f, "{cause}; could not retain media anomaly: {detail}")
            }
        }
    }
}
impl std::error::Error for DurableError {}
