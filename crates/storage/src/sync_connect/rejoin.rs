use super::*;

pub(super) async fn rejoin<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    choice: FirstConnectChoice,
    retain_backup: impl FnOnce(&crate::LearningSnapshot) -> Result<(), StorageError>,
) -> Result<crate::SyncReport, crate::SyncError<R::Error>> {
    if choice == FirstConnectChoice::NewDataset {
        return Err(invalid("Choose Merge or ReplaceLocal to reconfigure this dataset").into());
    }
    let prepared = prepare_sync_replacement(remote).await?;
    let Some(checkpoint) = prepared.checkpoint else {
        return Err(invalid(prepared.report.detail.as_deref().unwrap_or(
            "Cloud checkpoint is not ready. Local learning and pending operations were retained.",
        ))
        .into());
    };
    let old = sync::sync_state(db)?;
    let SnapshotRecord::Header(header) = &checkpoint.records()[0] else {
        return Err(invalid("Reconfiguration checkpoint has no header").into());
    };
    if header.metadata.dataset_id != old.dataset_id || header.metadata.epoch <= old.epoch {
        return Err(
            invalid("Reconfiguration requires the latest epoch of the bound dataset").into(),
        );
    }
    let at: i64 = db.query_row(
        "SELECT MAX(unixepoch(),COALESCE((SELECT MAX(reviewed_at) FROM review_ratings),0))",
        [],
        |r| r.get(0),
    )?;
    let backup = crate::export_learning_snapshot(db, at)?;
    let original = serde_json::to_string(&backup).map_err(StorageError::from)?;
    let pending = sync::sync_outbox(db)?;
    retain_backup(&backup)?;
    let mut staging = Connection::open_in_memory()?;
    rusqlite::backup::Backup::new(db, &mut staging)?.run_to_completion(
        128,
        std::time::Duration::ZERO,
        None,
    )?;
    if choice == FirstConnectChoice::ReplaceLocal {
        replace_sync_checkpoint(&mut staging, checkpoint, |_| Ok(()))?;
    } else {
        let tx = staging.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for table in [
            "sync_outbox",
            "sync_batches",
            "sync_remote_frontiers",
            "sync_applied_ops",
            "sync_verified_commits",
            "sync_upload_sessions",
        ] {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        tx.execute("UPDATE sync_state SET replica_id=lower(hex(randomblob(16))),epoch=?1,next_seq=1,last_checkpoint_id=NULL,write_group_id=NULL,remote_cursor=NULL,ops_since_checkpoint=0,segments_since_checkpoint=0 WHERE id=1", [header.metadata.epoch])?;
        tx.commit()?;
        reconcile_sync_checkpoint(&mut staging, checkpoint)?;
    }
    for manifest in prepared.manifests {
        staging.execute("INSERT INTO sync_verified_commits(commit_id,manifest_json) VALUES(?1,?2) ON CONFLICT(commit_id) DO UPDATE SET manifest_json=excluded.manifest_json",
            params![manifest.commit_id, String::from_utf8(wire::encode_json(&manifest)?).expect("JSON is UTF-8")])?;
    }
    staging.execute(
        "DELETE FROM app_metadata WHERE key=?1",
        [crate::sync_membership::RECONFIGURATION],
    )?;
    // The checkpoint carries preserved history and late content; no old-epoch operation is replayed.
    let batch = crate::sync_remote::freeze_checkpoint(&mut staging)?;
    let visible = crate::sync_membership::transitions(
        remote,
        &crate::sync_remote::list_all(remote, "").await?,
    )
    .await?;
    if wire::select_membership(&old.dataset_id, &visible)?.map(|m| m.epoch)
        != Some(batch.manifest.epoch)
    {
        return Err(invalid(
            "Cloud membership changed during reconfiguration; retry with the latest checkpoint",
        )
        .into());
    }
    crate::sync_remote::publish(&mut staging, remote, &batch).await?;
    staging.execute("DELETE FROM sync_outbox WHERE published_at IS NOT NULL", [])?;
    let current = crate::export_learning_snapshot(db, at)?;
    if serde_json::to_string(&current).map_err(StorageError::from)? != original
        || sync::sync_outbox(db)? != pending
        || sync::sync_state(db)?.replica_id != old.replica_id
    {
        return Err(invalid(
            "Local learning changed during reconfiguration; the old library was retained",
        )
        .into());
    }
    staging.execute("UPDATE sync_state SET status='synced' WHERE id=1", [])?;
    rusqlite::backup::Backup::new(&staging, db)?.run_to_completion(
        128,
        std::time::Duration::ZERO,
        None,
    )?;
    crate::sync_remote::report(
        db,
        crate::SyncStatus::UpToDate,
        prepared.report.applied,
        1,
        None,
    )
    .map_err(Into::into)
}
