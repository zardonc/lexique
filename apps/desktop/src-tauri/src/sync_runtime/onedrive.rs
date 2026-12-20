use super::{
    connection::{open_database, set_metadata},
    drive::DurableError,
};
use crate::{
    google_drive::DriveError,
    onedrive::{DeltaEntry, OneDriveStore},
};
use lexique_sync as wire;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Deserialize, Serialize)]
struct Inventory {
    entries: BTreeMap<String, DeltaEntry>,
    token: String,
}

pub(super) async fn list(
    store: &OneDriveStore,
    folder: &str,
    database: &Path,
    prefix: &str,
) -> Result<wire::RemotePage, DurableError> {
    let key = format!("sync-inventory:onedrive:{folder}");
    let json: Option<String> = {
        let db = open_database(database).map_err(DurableError::Storage)?;
        db.query_row(
            "SELECT value FROM app_metadata WHERE key=?1",
            [&key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| DurableError::Storage(error.to_string()))?
    };
    let cache: Option<Inventory> = json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| DurableError::Storage("Invalid OneDrive inventory".into()))?;
    let (mut entries, mut cursor) = cache
        .map(|cache| (cache.entries, Some(cache.token)))
        .unwrap_or_default();
    let mut seen = BTreeSet::new();
    let mut rescanned = false;
    let mut reseed_ids = BTreeSet::new();
    let token = loop {
        if !seen.insert(cursor.clone()) {
            return Err(DriveError::InvalidResponse.into());
        }
        let page = match store.delta(cursor.as_deref()).await {
            Err(DriveError::Http(410)) if !rescanned => {
                entries = store.scan_entries().await?;
                cursor = None;
                seen.clear();
                rescanned = true;
                continue;
            }
            other => other?,
        };
        for entry in page.entries {
            if rescanned {
                reseed_ids.insert(entry.id.clone());
            }
            if entry.deleted {
                entries.remove(&entry.id);
            } else {
                entries.insert(entry.id.clone(), entry);
            }
        }
        if let Some(token) = page.token {
            break token;
        }
        cursor = page.next;
    };
    if rescanned {
        entries.retain(|id, _| reseed_ids.contains(id));
    }
    let objects = store.inventory_objects(&entries)?;
    let json = serde_json::to_string(&Inventory {
        entries,
        token: token.clone(),
    })
    .map_err(|_| DurableError::Storage("Could not encode OneDrive inventory".into()))?;
    let mut db = open_database(database).map_err(DurableError::Storage)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| DurableError::Storage(error.to_string()))?;
    set_metadata(&tx, &key, &json).map_err(|error| DurableError::Storage(error.to_string()))?;
    tx.execute("UPDATE sync_state SET remote_cursor=?1 WHERE id=1 AND provider='onedrive' AND remote_root_id=?2", params![token,folder]).map_err(|error| DurableError::Storage(error.to_string()))?;
    tx.commit()
        .map_err(|error| DurableError::Storage(error.to_string()))?;
    Ok(wire::RemotePage {
        objects: objects
            .into_iter()
            .filter(|object| object.path.starts_with(prefix))
            .collect(),
        next_cursor: None,
    })
}
