use crate::{StagedSyncCheckpoint, StorageError, sync, sync_apply, sync_engine};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord, SnapshotRecord};

fn invalid(message: &str) -> StorageError {
    StorageError::Invalid(message.into())
}
fn checkpoint_op(
    header: &wire::SnapshotHeader,
    e: &EntityIdentity,
    operation: Operation,
) -> OplogRecord {
    OplogRecord {
        protocol_version: 1,
        dataset_id: header.metadata.dataset_id.clone(),
        epoch: header.metadata.epoch,
        replica_id: header.metadata.created_by_replica.clone(),
        seq: wire::Counter(1),
        op_id: e
            .parent_op_id
            .clone()
            .unwrap_or_else(|| format!("checkpoint-{}-{}", header.checkpoint_id, e.sync_id)),
        tx_group_id: header.checkpoint_id.clone(),
        entity: Some(EntityIdentity {
            parent_op_id: None,
            ..e.clone()
        }),
        created_at: header.metadata.created_at.clone(),
        operation,
    }
}

/// Reconciles the validated isolated checkpoint into the active SQLite transaction without removing local outbox.
pub fn reconcile_sync_checkpoint(
    db: &mut Connection,
    checkpoint: StagedSyncCheckpoint,
) -> Result<(), StorageError> {
    let rows = checkpoint.records();
    let SnapshotRecord::Header(header) = &rows[0] else {
        return Err(invalid("Checkpoint has no header"));
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let state = sync::sync_state(&tx)?;
    if state.dataset_id != header.metadata.dataset_id || state.epoch != header.metadata.epoch {
        sync_engine::bind_dataset_in_transaction(
            &tx,
            &header.metadata.dataset_id,
            header.metadata.epoch,
        )?;
    }
    tx.execute(
        "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
        [],
    )?;
    seed_local_records(&tx)?;
    for row in rows {
        if let SnapshotRecord::SyncTombstone(t) = row {
            let e = EntityIdentity {
                entity_kind: t.entity_kind,
                sync_id: t.sync_id.clone(),
                generation: t.generation,
                parent_op_id: None,
            };
            let operation = match t.entity_kind {
                EntityKind::Category => Operation::CategoryDelete(wire::DeleteCategory {
                    deleted_at: t.deleted_at,
                }),
                EntityKind::Grammar => Operation::GrammarDelete(wire::DeleteRecord {
                    deleted_at: t.deleted_at,
                    retained_review_usage: vec![],
                    deleted_grammar_operations: vec![],
                }),
                EntityKind::Vocabulary => Operation::VocabDelete(wire::DeleteRecord {
                    deleted_at: t.deleted_at,
                    retained_review_usage: vec![],
                    deleted_grammar_operations: vec![],
                }),
                EntityKind::Card => {
                    sync_apply::tombstone(&tx, &e, &t.deleted_by_op, t.deleted_at.0)?;
                    continue;
                }
            };
            sync_apply::apply(
                &tx,
                &OplogRecord {
                    op_id: t.deleted_by_op.clone(),
                    ..checkpoint_op(header, &e, operation)
                },
            )?;
        }
    }
    for row in rows {
        match row {
            SnapshotRecord::Vocabulary(r) => {
                sync_engine::apply_operation(
                    &tx,
                    &checkpoint_op(
                        header,
                        &r.entity,
                        Operation::VocabUpsert(Box::new(r.content.clone())),
                    ),
                )?;
                pause(&tx, &r.entity, r.review_paused)?;
            }
            SnapshotRecord::Grammar(r) => {
                sync_engine::apply_operation(
                    &tx,
                    &checkpoint_op(
                        header,
                        &r.entity,
                        Operation::GrammarUpsert(r.content.clone()),
                    ),
                )?;
                pause(&tx, &r.entity, r.review_paused)?;
            }
            SnapshotRecord::Category(r) => sync_engine::apply_operation(
                &tx,
                &checkpoint_op(
                    header,
                    &r.entity,
                    Operation::CategoryCreate(r.content.clone()),
                ),
            )?,
            SnapshotRecord::IdentityAlias(r) => {
                tx.execute("INSERT INTO sync_identity_aliases(entity_kind,alias_sync_id,canonical_sync_id,generation) VALUES(?1,?2,?3,?4) ON CONFLICT DO NOTHING",params![sync::kind_key(r.entity_kind),r.alias_sync_id,r.canonical_sync_id,sync::sql_counter(r.generation.0)?])?;
            }
            _ => {}
        }
    }
    let mut conflicted = std::collections::HashSet::new();
    for row in rows {
        match row {
            SnapshotRecord::Membership(c) => {
                let e = EntityIdentity {
                    entity_kind: EntityKind::Category,
                    sync_id: c.category_sync_id.clone(),
                    generation: wire::Counter(1),
                    parent_op_id: None,
                };
                sync_apply::apply(
                    &tx,
                    &checkpoint_op(header, &e, Operation::CategorySetMembership(c.clone())),
                )?;
            }
            SnapshotRecord::Card(c) => {
                if sync_apply::is_deleted(&tx, &c.entity)? {
                    continue;
                }
                sync_apply::apply(
                    &tx,
                    &checkpoint_op(header, &c.entity, Operation::CardEnsure(c.record.clone())),
                )?;
                let id = sync_engine::sync_local_id(&tx, EntityKind::Card, &c.entity.sync_id)?
                    .ok_or_else(|| invalid("Missing checkpoint card"))?;
                if let (Some(question), Some(answer)) = (&c.question, &c.answer) {
                    let record = sync_engine::sync_local_id(
                        &tx,
                        EntityKind::Grammar,
                        &c.record.record_sync_id,
                    )?
                    .ok_or_else(|| invalid("Missing grammar owner"))?;
                    let e = sync::sync_identity(&tx, EntityKind::Grammar, record)?;
                    sync_engine::apply_operation(
                        &tx,
                        &checkpoint_op(
                            header,
                            &e,
                            Operation::GrammarUpsertCard(wire::GrammarCardContent {
                                card_sync_id: c.entity.sync_id.clone(),
                                question: question.clone(),
                                answer: answer.clone(),
                            }),
                        ),
                    )?;
                }
                if let Some(incoming) = &c.progress {
                    let existing: Option<String> = tx
                        .query_row(
                            "SELECT state FROM review_progress WHERE card_id=?1",
                            [id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if let Some(existing) = existing {
                        let current =
                            crate::sync_history::card_state(&serde_json::from_str(&existing)?)?;
                        let identity = sync::sync_identity(&tx, EntityKind::Card, id)?;
                        let local_history = crate::sync_card_history(&tx, &identity.sync_id)?;
                        let mut local_heads = local_history
                            .iter()
                            .filter_map(|r| match r {
                                SnapshotRecord::Rating(r) if r.active => Some(r.op_id.clone()),
                                SnapshotRecord::Undo(r) if r.active => Some(r.op_id.clone()),
                                _ => None,
                            })
                            .collect::<Vec<_>>();
                        let mut remote_heads = rows
                            .iter()
                            .filter_map(|r| match r {
                                SnapshotRecord::Rating(r)
                                    if r.card_sync_id == c.entity.sync_id && r.active =>
                                {
                                    Some(r.op_id.clone())
                                }
                                SnapshotRecord::Undo(r)
                                    if r.card_sync_id == c.entity.sync_id && r.active =>
                                {
                                    Some(r.op_id.clone())
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>();
                        local_heads.sort();
                        remote_heads.sort();
                        if current != *incoming || local_heads != remote_heads {
                            let identity = sync::sync_identity(&tx, EntityKind::Card, id)?;
                            let mut ids = local_heads;
                            let mut remote = remote_heads;
                            if let Some(head) = &identity.parent_op_id {
                                ids.retain(|id| id != head);
                                ids.insert(0, head.clone());
                            }
                            if let Some(head) = &c.entity.parent_op_id {
                                remote.retain(|id| id != head);
                                remote.insert(0, head.clone());
                            }
                            sync_engine::create_conflict(
                                &tx,
                                &identity,
                                wire::ConflictKind::CardProgress,
                                None,
                                wire::ConflictBranch {
                                    op_ids: if ids.is_empty() {
                                        vec![identity.parent_op_id.clone().unwrap_or_else(|| {
                                            format!("baseline-{}", identity.sync_id)
                                        })]
                                    } else {
                                        ids
                                    },
                                    value: wire::ConflictValue::CardProgress(current),
                                },
                                wire::ConflictBranch {
                                    op_ids: if remote.is_empty() {
                                        vec![c.entity.parent_op_id.clone().unwrap_or_else(|| {
                                            format!("baseline-{}", c.entity.sync_id)
                                        })]
                                    } else {
                                        remote
                                    },
                                    value: wire::ConflictValue::CardProgress(incoming.clone()),
                                },
                            )?;
                            conflicted.insert(c.entity.sync_id.clone());
                        }
                    } else {
                        sync_apply::progress(&tx, id, incoming)?;
                        sync_engine::set_identity(
                            &tx,
                            id,
                            &c.entity,
                            c.entity
                                .parent_op_id
                                .as_deref()
                                .unwrap_or(&header.checkpoint_id),
                        )?;
                    }
                }
            }
            _ => {}
        }
    }
    for row in rows {
        match row {
            SnapshotRecord::Rating(r) => {
                if !tx
                    .prepare("SELECT 1 FROM sync_review_history WHERE op_id=?1")?
                    .exists([&r.op_id])?
                {
                    let mut row = r.clone();
                    if conflicted.contains(&r.card_sync_id) {
                        row.active = false;
                    }
                    crate::sync_history::store(&tx, &r.op_id, &SnapshotRecord::Rating(row))?;
                }
            }
            SnapshotRecord::Undo(r) => {
                if !tx
                    .prepare("SELECT 1 FROM sync_review_history WHERE op_id=?1")?
                    .exists([&r.op_id])?
                {
                    let mut row = r.clone();
                    if conflicted.contains(&r.card_sync_id) {
                        row.active = false;
                    }
                    crate::sync_history::store(&tx, &r.op_id, &SnapshotRecord::Undo(row))?;
                }
            }
            SnapshotRecord::RetainedReviewUsage(u) => crate::sync_history::store_usage(&tx, u)?,
            SnapshotRecord::DeletedGrammarOperation(o) => {
                tx.execute("INSERT INTO deleted_grammar_operations(operation) VALUES(?1) ON CONFLICT DO NOTHING",[o])?;
            }
            SnapshotRecord::Settings(s) => sync_apply::setting(&tx, s)?,
            SnapshotRecord::Conflict(c) => sync_engine::create_conflict(
                &tx,
                &c.entity,
                c.conflict_kind,
                c.base.clone(),
                c.branch_a.clone(),
                c.branch_b.clone(),
            )?,
            _ => {}
        }
    }
    for row in rows {
        if let SnapshotRecord::Card(c) = row {
            sync_apply::project_history(&tx, &c.entity.sync_id)?;
        }
    }
    sync_apply::project_usage(&tx)?;
    for (replica, seq) in &header.covered_frontier {
        tx.execute("INSERT INTO sync_remote_frontiers(replica_id,max_contiguous_seq,commit_id) VALUES(?1,?2,?3) ON CONFLICT(replica_id) DO UPDATE SET max_contiguous_seq=MAX(max_contiguous_seq,excluded.max_contiguous_seq),commit_id=excluded.commit_id",params![replica,sync::sql_counter(seq.0)?,header.checkpoint_id])?;
    }
    tx.execute("UPDATE sync_state SET last_checkpoint_id=?1,created_at=?2,created_by_replica=?3 WHERE id=1",params![header.checkpoint_id,header.metadata.created_at,header.metadata.created_by_replica])?;
    crate::validate_learning_database(&tx)?;
    sync_engine::seed_baselines(&tx, rows)?;
    tx.commit()?;
    Ok(())
}

fn seed_local_records(tx: &Connection) -> Result<(), StorageError> {
    let state = sync::sync_state(tx)?;
    let records = crate::sync_checkpoint::capture_sync_checkpoint(tx, &state.dataset_id)?;
    let journal = tx.prepare("SELECT record_json FROM sync_operation_records WHERE record_json IS NOT NULL UNION ALL SELECT payload_json FROM sync_outbox")?
        .query_map([], |r| r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?;
    let mut content = std::collections::HashSet::new();
    for json in journal {
        let op = sync::decode_local_operation(&json)?;
        if op.dataset_id == state.dataset_id
            && matches!(
                op.operation,
                Operation::VocabUpsert(_)
                    | Operation::GrammarUpsert(_)
                    | Operation::CategoryCreate(_)
                    | Operation::CategoryRename(_)
            )
            && let Some(entity) = op.entity
        {
            content.insert((sync::kind_key(entity.entity_kind), entity.sync_id));
        }
    }
    let mut seeded = std::collections::HashSet::new();
    for row in &records {
        let (entity, operation, paused) = match row {
            SnapshotRecord::Vocabulary(r) => (
                r.entity.clone(),
                Operation::VocabUpsert(Box::new(r.content.clone())),
                Some(Operation::VocabSetPaused(wire::Paused {
                    paused: r.review_paused,
                })),
            ),
            SnapshotRecord::Grammar(r) => (
                r.entity.clone(),
                Operation::GrammarUpsert(r.content.clone()),
                Some(Operation::GrammarSetPaused(wire::Paused {
                    paused: r.review_paused,
                })),
            ),
            SnapshotRecord::Category(r) => (
                r.entity.clone(),
                Operation::CategoryCreate(r.content.clone()),
                None,
            ),
            _ => continue,
        };
        if content.contains(&(sync::kind_key(entity.entity_kind), entity.sync_id.clone())) {
            continue;
        }
        tx.execute(
            "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
            [],
        )?;
        seeded.insert(entity.sync_id.clone());
        let op = sync::enqueue_identified(tx, Some(entity), operation)?;
        if let Some(paused) = paused {
            sync::enqueue_identified(
                tx,
                op.entity.map(|e| EntityIdentity {
                    parent_op_id: Some(op.op_id),
                    ..e
                }),
                paused,
            )?;
        }
    }
    for row in &records {
        match row {
            SnapshotRecord::Card(c)
                if seeded.contains(&c.record.record_sync_id)
                    || !known_local_operation(tx, c.entity.parent_op_id.as_deref())? =>
            {
                tx.execute(
                    "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
                    [],
                )?;
                sync::enqueue_identified(
                    tx,
                    Some(c.entity.clone()),
                    Operation::CardEnsure(c.record.clone()),
                )?;
                if let (Some(question), Some(answer)) = (&c.question, &c.answer) {
                    let id = sync_engine::sync_local_id(
                        tx,
                        EntityKind::Grammar,
                        &c.record.record_sync_id,
                    )?
                    .ok_or_else(|| invalid("Missing legacy card record"))?;
                    sync::enqueue(
                        tx,
                        Some(id),
                        Operation::GrammarUpsertCard(wire::GrammarCardContent {
                            card_sync_id: c.entity.sync_id.clone(),
                            question: question.clone(),
                            answer: answer.clone(),
                        }),
                    )?;
                }
            }
            SnapshotRecord::Membership(m)
                if seeded.contains(&m.record_sync_id) || seeded.contains(&m.category_sync_id) =>
            {
                tx.execute(
                    "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
                    [],
                )?;
                let id = sync_engine::sync_local_id(tx, EntityKind::Category, &m.category_sync_id)?
                    .ok_or_else(|| invalid("Missing legacy category"))?;
                sync::enqueue(tx, Some(id), Operation::CategorySetMembership(m.clone()))?;
            }
            _ => {}
        }
    }
    tx.execute("UPDATE sync_state SET write_group_id=NULL WHERE id=1", [])?;
    Ok(())
}

fn known_local_operation(tx: &Connection, op: Option<&str>) -> Result<bool, StorageError> {
    let Some(op) = op else {
        return Ok(false);
    };
    Ok(tx.prepare("SELECT 1 FROM sync_operation_records WHERE op_id=?1 AND record_json IS NOT NULL AND json_extract(record_json,'$.dataset_id')=(SELECT dataset_id FROM sync_state WHERE id=1) UNION ALL SELECT 1 FROM sync_outbox WHERE op_id=?1 AND json_extract(payload_json,'$.dataset_id')=(SELECT dataset_id FROM sync_state WHERE id=1)")?.exists([op])?)
}

fn pause(db: &Connection, e: &EntityIdentity, paused: bool) -> Result<(), StorageError> {
    if paused && let Some(id) = sync_engine::sync_local_id(db, e.entity_kind, &e.sync_id)? {
        db.execute(
            "INSERT INTO review_paused(vocabulary_id) VALUES(?1) ON CONFLICT DO NOTHING",
            [id],
        )?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FirstConnectChoice {
    Merge,
    ReplaceLocal,
    NewDataset,
}

/// The host pauses its learning/audio workers for replacement and retains a complete backup before this returns.
pub fn replace_sync_checkpoint(
    db: &mut Connection,
    checkpoint: StagedSyncCheckpoint,
    retain_backup: impl FnOnce(&crate::LearningSnapshot) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    let at: i64 = db.query_row(
        "SELECT MAX(unixepoch(),COALESCE((SELECT MAX(reviewed_at) FROM review_ratings),0))",
        [],
        |r| r.get(0),
    )?;
    // The native host holds maintenance and audio pauses; backup can open its own connection.
    let backup = crate::export_learning_snapshot(db, at)?;
    retain_backup(&backup)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Old requests can survive a crash; cloud objects must never acquire their local IDs.
    let checkpoint = crate::sync_checkpoint::stage_sync_records(
        checkpoint.records(),
        crate::learning_identities(&tx)?,
    )?;
    let interval: i64 = tx.query_row(
        "SELECT auto_sync_interval_min FROM sync_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    let prefs=tx.prepare("SELECT key,value FROM app_metadata WHERE key NOT IN ('new-cards-ignore-review-limit','review-auto-enroll','review-scope','review-undo-blocked','review-last-undo')")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<Result<Vec<_>,_>>()?;
    let staged = checkpoint.connection();
    crate::preserve_deleted_grammar_operations(staged, &crate::deleted_grammar_operations(&tx)?)?;
    let binding = tx.query_row(
        "SELECT installation_id,drive_folder_id,drive_folder_name FROM sync_state WHERE id=1",
        [],
        |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        },
    )?;
    staged.execute(
        "UPDATE sync_state SET auto_sync_interval_min=?1,installation_id=?2,drive_folder_id=?3,drive_folder_name=?4 WHERE id=1",
        params![interval,binding.0,binding.1,binding.2],
    )?;
    // Native binding and reserved IDs must survive cancellation at the next network await.
    for table in [
        "sync_upload_ids",
        "sync_cycle_history",
        "sync_media_anomalies",
    ] {
        let mut statement = tx.prepare(&format!("SELECT * FROM {table}"))?;
        let columns = statement.column_count();
        let rows = statement
            .query_map([], |r| {
                (0..columns)
                    .map(|i| r.get::<_, rusqlite::types::Value>(i))
                    .collect::<Result<Vec<_>, _>>()
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let placeholders = (1..=columns)
            .map(|i| format!("?{i}"))
            .collect::<Vec<_>>()
            .join(",");
        for row in rows {
            staged.execute(
                &format!("INSERT INTO {table} VALUES({placeholders})"),
                rusqlite::params_from_iter(row),
            )?;
        }
    }
    for (key, value) in prefs {
        staged.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
    }
    crate::write_dictionary_catalog(staged, &backup.dictionary_catalog)?;
    tx.commit()?;
    let copier = rusqlite::backup::Backup::new(staged, db)?;
    copier.run_to_completion(128, std::time::Duration::ZERO, None)?;
    Ok(())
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
    crate::synchronize_with_upload(db, remote, false)
        .await
        .map(Some)
}

pub async fn connect_sync_dataset<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    choice: FirstConnectChoice,
    retain_backup: impl FnOnce(&crate::LearningSnapshot) -> Result<(), StorageError>,
) -> Result<crate::SyncReport, crate::SyncError<R::Error>> {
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
        tx.execute("DELETE FROM sync_verified_commits", [])?;
        tx.execute("DELETE FROM sync_applied_ops", [])?;
        tx.execute("DELETE FROM sync_remote_frontiers", [])?;
        tx.execute(
            "UPDATE sync_batches SET state='quarantined' WHERE state!='published'",
            [],
        )?;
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

async fn download_sync_checkpoint<R: wire::RemoteSyncStore>(
    remote: &R,
) -> Result<Option<StagedSyncCheckpoint>, crate::SyncError<R::Error>> {
    let metadata: wire::DatasetMetadata = wire::decode_json(
        remote
            .get("dataset.json", wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(crate::SyncError::Remote)?
            .as_slice(),
    )?;
    let mut checkpoints = Vec::new();
    let discovered = crate::sync_remote::list_all(remote, "").await?;
    'commits: for object in discovered.iter().filter(|o| o.path.starts_with("commits/")) {
        let decoded = wire::decode_json::<wire::CommitManifest>(
            remote
                .get(&object.path, wire::MAX_LINE_BYTES + 1)
                .await
                .map_err(crate::SyncError::Remote)?
                .as_slice(),
        );
        let m = match decoded {
            Ok(m) => m,
            Err(wire::ProtocolError::Json(e)) if e.is_eof() => continue,
            Err(e) => return Err(e.into()),
        };
        if object.path != format!("commits/{}.json", m.commit_id)
            || m.dataset_id != metadata.dataset_id
            || m.epoch != metadata.epoch
        {
            return Err(invalid("Invalid checkpoint path, dataset or epoch").into());
        }
        if m.commit_type != wire::CommitType::Checkpoint {
            continue;
        }
        let mut objects = Vec::new();
        for o in &m.objects {
            if !discovered.iter().any(|listed| listed.path == o.path) {
                continue 'commits;
            }
            let bytes = remote
                .get(&o.path, wire::object_limit(o.role))
                .await
                .map_err(crate::SyncError::Remote)?;
            if bytes.len() < o.bytes as usize {
                continue 'commits;
            }
            objects.push(bytes);
        }
        checkpoints.push(wire::verify_checkpoint(
            &m,
            &objects.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        )?);
    }
    let Some(selected) = wire::select_checkpoint(&checkpoints.iter().collect::<Vec<_>>())? else {
        return Ok(None);
    };
    Ok(Some(crate::stage_sync_checkpoint(selected)?))
}

pub struct PreparedSyncReplacement {
    pub checkpoint: Option<StagedSyncCheckpoint>,
    pub report: crate::SyncReport,
}

pub async fn prepare_sync_replacement<R: wire::RemoteSyncStore>(
    remote: &R,
) -> Result<PreparedSyncReplacement, crate::SyncError<R::Error>> {
    if let Some(staged) = download_sync_checkpoint(remote).await? {
        return prepare_replacement(staged, remote).await;
    }
    let cloud = Connection::open_in_memory()?;
    crate::initialize(&cloud)?;
    Ok(PreparedSyncReplacement {
        checkpoint: None,
        report: crate::sync_remote::report(
            &cloud,
            crate::SyncStatus::WaitingForCompleteBatch,
            0,
            0,
            Some("Waiting for initial checkpoint".into()),
        )?,
    })
}

async fn prepare_replacement<R: wire::RemoteSyncStore>(
    staged: StagedSyncCheckpoint,
    remote: &R,
) -> Result<PreparedSyncReplacement, crate::SyncError<R::Error>> {
    let mut cloud = staged.into_connection();
    let report = crate::synchronize_with_upload(&mut cloud, remote, false).await?;
    let checkpoint = if report.status == crate::SyncStatus::UpToDate {
        let id: String = cloud.query_row(
            "SELECT last_checkpoint_id FROM sync_state WHERE id=1",
            [],
            |r| r.get(0),
        )?;
        let records = crate::export_sync_checkpoint(&mut cloud, &id)?;
        Some(crate::sync_checkpoint::stage_sync_records(
            &records,
            crate::SnapshotIdentities::default(),
        )?)
    } else {
        None
    };
    Ok(PreparedSyncReplacement { checkpoint, report })
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncDatasetSummary {
    pub vocabulary: i64,
    pub grammar: i64,
    pub categories: i64,
    pub recent_update: Option<String>,
}

pub fn sync_dataset_summary(db: &Connection) -> Result<SyncDatasetSummary, StorageError> {
    Ok(db.query_row("SELECT
        (SELECT count(*) FROM vocabulary WHERE record_kind='vocabulary'),
        (SELECT count(*) FROM vocabulary WHERE record_kind='grammar'),
        (SELECT count(*) FROM learning_categories),
        (SELECT MAX(at) FROM (
            SELECT strftime('%Y-%m-%dT%H:%M:%fZ', updated_at/1000.0,'unixepoch') AS at FROM vocabulary
            UNION ALL SELECT strftime('%Y-%m-%dT%H:%M:%fZ', reviewed_at,'unixepoch') FROM review_ratings
            UNION ALL SELECT created_at FROM sync_outbox
            UNION ALL SELECT json_extract(record_json,'$.created_at') FROM sync_operation_records
            UNION ALL SELECT json_extract(manifest_json,'$.created_at') FROM sync_verified_commits
        ))", [], |r| Ok(SyncDatasetSummary { vocabulary:r.get(0)?,grammar:r.get(1)?,categories:r.get(2)?,recent_update:r.get(3)? }))?)
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncDatasetPreview {
    pub summary: SyncDatasetSummary,
    pub ready: bool,
    pub report: crate::SyncReport,
}

/// Applies verified remote data only to an isolated temporary SQLite replica; never uploads.
pub async fn preview_sync_dataset<R: wire::RemoteSyncStore>(
    remote: &R,
) -> Result<SyncDatasetPreview, crate::SyncError<R::Error>> {
    let mut staged = Connection::open_in_memory()?;
    crate::initialize(&staged)?;
    let mut report = crate::synchronize_with_upload(&mut staged, remote, false).await?;
    let checkpoint: bool = staged.query_row(
        "SELECT last_checkpoint_id IS NOT NULL FROM sync_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    let ready = checkpoint && report.status == crate::SyncStatus::UpToDate;
    if !checkpoint && report.status == crate::SyncStatus::UpToDate {
        report.status = crate::SyncStatus::WaitingForCompleteBatch;
        report.detail = Some("Waiting for initial checkpoint".into());
    }
    Ok(SyncDatasetPreview {
        summary: sync_dataset_summary(&staged)?,
        ready,
        report,
    })
}
