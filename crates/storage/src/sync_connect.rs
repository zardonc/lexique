use crate::sync::invalid;
use crate::{StagedSyncCheckpoint, StorageError, sync, sync_apply, sync_engine};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord, SnapshotRecord};

mod reconcile;
mod rejoin;
mod remote;
mod replacement;
use remote::{download_sync_checkpoint, prepare_replacement};

pub(crate) use reconcile::reconcile_in_transaction;
pub use reconcile::reconcile_sync_checkpoint;
pub use remote::{
    PreparedSyncReplacement, SyncDatasetPreview, SyncDatasetSummary, prepare_sync_replacement,
    preview_sync_dataset, sync_dataset_summary,
};
pub use replacement::replace_sync_checkpoint;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FirstConnectChoice {
    Merge,
    ReplaceLocal,
    NewDataset,
}

/// Verifies an existing dataset in isolation before pulling into an empty local replica.
pub async fn bootstrap_empty_sync_dataset<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
) -> Result<Option<crate::SyncReport>, crate::SyncError<R::Error>> {
    if !crate::sync_local_is_empty(db)? {
        return Ok(None);
    }
    let preview = preview_sync_dataset(remote).await?;
    if !preview.ready {
        return Ok(Some(preview.report));
    }
    if !crate::sync_local_is_empty(db)? {
        return Ok(None);
    }
    let report = crate::synchronize_with_upload(db, remote, false).await?;
    if report.status == crate::SyncStatus::UpToDate {
        db.execute(
            "UPDATE sync_state SET last_sync_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),status='synced' WHERE id=1",
            [],
        )?;
    }
    Ok(Some(report))
}

pub async fn connect_sync_dataset<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    choice: FirstConnectChoice,
    retain_backup: impl FnOnce(&crate::LearningSnapshot) -> Result<(), StorageError>,
) -> Result<crate::SyncReport, crate::SyncError<R::Error>> {
    if crate::sync_membership::sync_reconfiguration(db)?.is_some() {
        return rejoin::rejoin(db, remote, choice, retain_backup).await;
    }
    if choice == FirstConnectChoice::NewDataset {
        let page = remote
            .list("", None)
            .await
            .map_err(crate::SyncError::Remote)?;
        let metadata_only = page.objects.len() == 1 && page.objects[0].path == "dataset.json";
        if (!page.objects.is_empty() && !metadata_only) || page.next_cursor.is_some() {
            return Err(invalid("New dataset needs a newly created remote dataset folder").into());
        }
        let metadata = if metadata_only {
            let metadata: wire::DatasetMetadata = wire::decode_json(
                remote
                    .get("dataset.json", wire::MAX_LINE_BYTES + 1)
                    .await
                    .map_err(crate::SyncError::Remote)?
                    .as_slice(),
            )?;
            if metadata.created_by_replica != sync::sync_state(db)?.replica_id {
                return Err(invalid("New dataset must originate from this replica").into());
            }
            Some(metadata)
        } else {
            None
        };
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("UPDATE sync_state SET dataset_id=lower(hex(randomblob(16))),epoch=1,last_checkpoint_id=NULL,status='disconnected',created_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),created_by_replica=replica_id WHERE id=1",[])?;
        if let Some(metadata) = metadata {
            tx.execute("UPDATE sync_state SET dataset_id=?1,epoch=?2,created_at=?3,created_by_replica=?4 WHERE id=1", params![metadata.dataset_id,metadata.epoch,metadata.created_at,metadata.created_by_replica])?;
        }
        sync_engine::reset_remote_tracking(&tx)?;
        tx.commit()?;
        return crate::synchronize(db, remote).await;
    }
    if choice == FirstConnectChoice::Merge
        && let Some(report) = bootstrap_empty_sync_dataset(db, remote).await?
    {
        return Ok(report);
    }
    let Some(staged) = download_sync_checkpoint(remote).await? else {
        return crate::sync_remote::report(
            db,
            crate::SyncStatus::WaitingForCompleteBatch,
            0,
            0,
            Some("Waiting for initial checkpoint".into()),
        )
        .map_err(Into::into);
    };
    if choice == FirstConnectChoice::ReplaceLocal {
        let prepared = prepare_replacement(staged, remote).await?;
        if let Some(checkpoint) = prepared.checkpoint {
            replace_sync_checkpoint(db, checkpoint, retain_backup)?;
        }
        return Ok(prepared.report);
    }
    reconcile_sync_checkpoint(db, staged)?;
    let pulled = crate::synchronize_with_upload(db, remote, false).await?;
    if !matches!(
        pulled.status,
        crate::SyncStatus::UpToDate | crate::SyncStatus::PendingUpload
    ) {
        return Ok(pulled);
    }
    let tx = sync::begin_write(db)?;
    for setting in sync::scheduling_settings(&tx)? {
        sync::enqueue_identified(&tx, None, Operation::SettingsSetScheduling(setting))?;
    }
    tx.commit()?;
    // A restored library can have pending ratings before its foundational operations.
    // Publish the reconciled snapshot before any incremental batch, preserving deletion/quota/settings too.
    let batch = crate::sync_remote::freeze_checkpoint(db)?;
    crate::sync_remote::publish(db, remote, &batch).await?;
    crate::synchronize(db, remote).await
}
