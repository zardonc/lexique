use crate::sync::invalid;
use crate::{StorageError, sync};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord, ProtocolRecord};

pub(crate) mod conflict;
mod merge;
use conflict::{
    apply_resolution, deleted_conflict, deletion_conflict, detect_conflict, same_content,
};
pub(crate) use conflict::{conflicts, create_conflict, deleted_rating_conflict, journal};
pub use conflict::{resolve_sync_conflict, resolve_sync_conflict_branch, sync_conflicts};

pub fn sync_local_id(
    db: &Connection,
    kind: EntityKind,
    id: &str,
) -> Result<Option<i64>, StorageError> {
    let id = canonical_sync_id(db, kind, id)?;
    Ok(db
        .query_row(
            "SELECT local_id FROM sync_entity_identities WHERE entity_kind=?1 AND sync_id=?2",
            params![sync::kind_key(kind), id],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn bind_sync_dataset(
    db: &mut Connection,
    dataset_id: &str,
    epoch: u32,
) -> Result<(), StorageError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    bind_dataset_in_transaction(&tx, dataset_id, epoch)?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn bind_dataset_in_transaction(
    tx: &Connection,
    dataset_id: &str,
    epoch: u32,
) -> Result<(), StorageError> {
    let metadata = wire::DatasetMetadata {
        protocol_version: 1,
        dataset_id: dataset_id.into(),
        epoch,
        encryption: "none".into(),
        created_at: "2026-12-01T00:00:00Z".into(),
        created_by_replica: sync::sync_state(tx)?.replica_id,
    };
    metadata.validate().map_err(sync::protocol_error)?;
    let published_dataset = tx
        .prepare("SELECT 1 FROM sync_batches LIMIT 1")?
        .exists([])?;
    if published_dataset {
        if tx
            .prepare("SELECT 1 FROM sync_state WHERE remote_root_id IS NOT NULL")?
            .exists([])?
        {
            return Err(invalid("Disconnect before binding another dataset"));
        }
        let batches = tx
            .prepare("SELECT batch_id FROM sync_batches WHERE snapshot_jsonl IS NULL")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for id in batches {
            let bytes = tx
                .prepare("SELECT payload_json FROM sync_outbox WHERE batch_id=?1 ORDER BY seq")?
                .query_map([&id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
                .concat()
                .into_bytes();
            tx.execute(
                "UPDATE sync_batches SET snapshot_jsonl=?1 WHERE batch_id=?2",
                params![bytes, id],
            )?;
        }
        reset_remote_tracking(tx)?;
        tx.execute(
            "UPDATE sync_state SET replica_id=lower(hex(randomblob(16))),next_seq=1 WHERE id=1",
            [],
        )?;
        tx.execute(
            "UPDATE sync_state SET last_checkpoint_id=NULL,remote_cursor=NULL WHERE id=1",
            [],
        )?;
    }
    let mut records = sync::sync_outbox(tx)?;
    let replica = sync::sync_state(tx)?.replica_id;
    for (index, op) in records.iter_mut().enumerate() {
        op.dataset_id = dataset_id.into();
        op.epoch = epoch;
        if published_dataset {
            op.replica_id = replica.clone();
            op.seq = wire::Counter(index as u64 + 1);
        }
        let json = sync::encode_local_operation(op)?;
        tx.execute("UPDATE sync_outbox SET payload_json=?1,replica_id=?2,seq=?3,batch_id=NULL,published_at=NULL WHERE op_id=?4",params![json,op.replica_id,sync::sql_counter(op.seq.0)?,op.op_id])?;
        tx.execute(
            "UPDATE sync_operation_records SET record_json=?1 WHERE op_id=?2",
            params![json, op.op_id],
        )?;
        if published_dataset {
            tx.execute("UPDATE sync_review_history SET record_json=json_set(record_json,'$.payload.replica_id',?1,'$.payload.seq',?2) WHERE op_id=?3",params![op.replica_id,op.seq.0.to_string(),op.op_id])?;
        }
    }
    if published_dataset {
        tx.execute(
            "UPDATE sync_state SET next_seq=?1 WHERE id=1",
            [records.len() as i64 + 1],
        )?;
    }
    tx.execute(
        "UPDATE sync_state SET dataset_id=?1,epoch=?2 WHERE id=1",
        params![dataset_id, epoch],
    )?;
    Ok(())
}

pub(crate) fn reset_remote_tracking(tx: &Connection) -> Result<(), StorageError> {
    for table in [
        "sync_verified_commits",
        "sync_applied_ops",
        "sync_remote_frontiers",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
    }
    tx.execute(
        "UPDATE sync_batches SET state='quarantined' WHERE state!='published'",
        [],
    )?;
    Ok(())
}

pub fn apply_sync_operations(
    db: &mut Connection,
    records: &[OplogRecord],
    commit_id: &str,
) -> Result<usize, StorageError> {
    apply_operations(db, records, commit_id, None)
}

pub(crate) fn apply_verified_operations(
    db: &mut Connection,
    records: &[OplogRecord],
    manifest: &wire::CommitManifest,
) -> Result<usize, StorageError> {
    apply_operations(db, records, &manifest.commit_id, Some(manifest))
}

fn apply_operations(
    db: &mut Connection,
    records: &[OplogRecord],
    commit_id: &str,
    manifest: Option<&wire::CommitManifest>,
) -> Result<usize, StorageError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute("UPDATE sync_state SET write_group_id=NULL WHERE id=1", [])?;
    let state = sync::sync_state(&tx)?;
    let mut applied = 0;
    for op in records {
        op.validate().map_err(sync::protocol_error)?;
        if op.dataset_id != state.dataset_id || op.epoch != state.epoch {
            return Err(invalid("Operation belongs to another dataset or epoch"));
        }
        let bytes = wire::encode_json(op).map_err(sync::protocol_error)?;
        let hash = wire::sha256(&bytes);
        tx.execute(
            "UPDATE sync_outbox SET published_at=COALESCE(published_at,strftime('%Y-%m-%dT%H:%M:%fZ','now')) WHERE op_id=?1 AND replica_id=?2 AND seq=?3",
            params![op.op_id, op.replica_id, sync::sql_counter(op.seq.0)?],
        )?;
        let existing: Option<String> = tx
            .query_row(
                "SELECT content_sha256 FROM sync_applied_ops WHERE op_id=?1",
                [&op.op_id],
                |r| r.get(0),
            )
            .optional()?;
        if wire::merge::known_operation(existing.as_deref(), &hash).map_err(invalid)? {
            continue;
        }
        let frontier: i64 = if op.replica_id == state.replica_id {
            let local: Option<String> = tx
                .query_row(
                    "SELECT payload_json FROM sync_outbox WHERE replica_id=?1 AND seq=?2",
                    params![op.replica_id, sync::sql_counter(op.seq.0)?],
                    |r| r.get(0),
                )
                .optional()?;
            wire::merge::validate_sequence_hash(
                local
                    .as_deref()
                    .map(|j| wire::sha256(j.as_bytes()))
                    .as_deref(),
                &hash,
            )
            .map_err(invalid)?;
            sync::sql_counter(state.next_seq - 1)?
        } else {
            tx.query_row(
                "SELECT max_contiguous_seq FROM sync_remote_frontiers WHERE replica_id=?1",
                [&op.replica_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0)
        };
        let is_new = wire::merge::sequence_is_new(op.seq, wire::Counter(frontier as u64))
            .map_err(invalid)?;
        let json = String::from_utf8(bytes).expect("JSON is UTF-8");
        let mut changed = false;
        let journal_hash = journal(&tx, &op.op_id)?
            .as_ref()
            .map(|local| {
                wire::encode_json(local)
                    .map(|bytes| wire::sha256(&bytes))
                    .map_err(sync::protocol_error)
            })
            .transpose()?;
        if !wire::merge::known_operation(journal_hash.as_deref(), &hash).map_err(invalid)? {
            if is_new {
                apply_operation(&tx, op)?;
                changed = true;
            }
            tx.execute("INSERT INTO sync_operation_records(op_id,record_json) VALUES(?1,?2) ON CONFLICT(op_id) DO UPDATE SET record_json=excluded.record_json",params![op.op_id,json])?;
        }
        tx.execute("INSERT INTO sync_applied_ops(op_id,replica_id,seq,content_sha256,applied_at) VALUES(?1,?2,?3,?4,strftime('%Y-%m-%dT%H:%M:%fZ','now'))",params![op.op_id,op.replica_id,sync::sql_counter(op.seq.0)?,hash])?;
        tx.execute("INSERT INTO sync_remote_frontiers(replica_id,max_contiguous_seq,commit_id) VALUES(?1,?2,?3) ON CONFLICT(replica_id) DO UPDATE SET max_contiguous_seq=MAX(max_contiguous_seq,excluded.max_contiguous_seq),commit_id=excluded.commit_id",params![op.replica_id,sync::sql_counter(op.seq.0)?,commit_id])?;
        applied += usize::from(changed);
    }
    tx.execute(
        "UPDATE sync_state SET ops_since_checkpoint=ops_since_checkpoint+?1 WHERE id=1",
        [applied as i64],
    )?;
    if let Some(m) = manifest {
        tx.execute("INSERT INTO sync_verified_commits(commit_id,manifest_json) VALUES(?1,?2) ON CONFLICT DO NOTHING",params![m.commit_id,String::from_utf8(wire::encode_json(m).map_err(sync::protocol_error)?).expect("JSON is UTF-8")])?;
    }
    tx.commit()?;
    Ok(applied)
}

pub(crate) fn set_identity(
    db: &Connection,
    id: i64,
    e: &EntityIdentity,
    op_id: &str,
) -> Result<(), StorageError> {
    let canonical = canonical_sync_id(db, e.entity_kind, &e.sync_id)?;
    db.execute("UPDATE sync_entity_identities SET sync_id=?1,generation=?2,parent_op_id=?3 WHERE entity_kind=?4 AND local_id=?5",params![canonical,sync::sql_counter(e.generation.0)?,op_id,sync::kind_key(e.entity_kind),id])?;
    Ok(())
}

pub(crate) fn apply_operation(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    if let Operation::SettingsSetScheduling(c) = &op.operation {
        return crate::sync_apply::setting(db, c);
    }
    let e = op
        .entity
        .as_ref()
        .ok_or_else(|| invalid("Operation requires an entity"))?;
    if let Operation::ConflictResolve(result) = &op.operation {
        return apply_resolution(db, op, result);
    }
    crate::sync_apply::receive_history(db, op)?;
    if crate::sync_apply::is_deleted(db, e)? {
        if e.entity_kind != EntityKind::Category {
            deleted_conflict(db, op)?;
        }
        if e.entity_kind == EntityKind::Card {
            if let Operation::CardRate(rating) = &op.operation {
                crate::sync_history::retain_rating(db, &op.op_id, rating)?;
                crate::sync_apply::project_usage(db)?;
            }
            if let Operation::CardUndo(undo) = &op.operation {
                db.execute(
                    "DELETE FROM sync_retained_usage WHERE json_extract(record_json,?2)=?1",
                    params![undo.rating_op_id, sync::JSON_SOURCE_OP_ID],
                )?;
                crate::sync_apply::set_history_active(db, &undo.rating_op_id, false)?;
                crate::sync_apply::project_usage(db)?;
            }
            crate::sync_apply::set_history_active(db, &op.op_id, false)?;
        }
        return Ok(());
    }
    if matches!(
        op.operation,
        Operation::GrammarDelete(_) | Operation::VocabDelete(_)
    ) {
        deletion_conflict(db, op)?;
    }
    if detect_conflict(db, op)? {
        return Ok(());
    }
    match &op.operation {
        Operation::GrammarUpsert(content) => {
            crate::grammar::validate_title(&content.title)?;
            crate::sync_checkpoint_import::validate_record_time(
                content.created_at.0,
                content.updated_at.0,
            )?;
            if content.body.chars().count() > 20_000 {
                return Err(invalid("Grammar body is too long"));
            }
            let facts = wire::merge::ApplyFacts {
                local: sync_local_id(db, e.entity_kind, &e.sync_id)?,
                ..Default::default()
            };
            match wire::merge::plan_operation(&op.operation, &facts).map_err(invalid)? {
                wire::merge::ApplyPlan::Record(wire::merge::RecordWrite::Update(id)) => {
                    db.execute("UPDATE vocabulary SET headword=?1,notes=?2,updated_at=?3,revision=revision+1 WHERE id=?4",params![content.title,content.body,content.updated_at.0,id])?;
                    set_identity(db, id, e, &op.op_id)?;
                }
                wire::merge::ApplyPlan::Record(wire::merge::RecordWrite::Insert) => {
                    db.execute("INSERT INTO vocabulary(headword,notes,snapshot,record_kind,created_at,updated_at) VALUES(?1,?2,NULL,'grammar',?3,?4)",params![content.title,content.body,content.created_at.0,content.updated_at.0])?;
                    let id = db.last_insert_rowid();
                    db.execute(
                        "UPDATE grammar_exchange_identities SET exchange_id=?1 WHERE record_id=?2",
                        params![e.sync_id, id],
                    )?;
                    set_identity(db, id, e, &op.op_id)?;
                }
                _ => return Err(invalid("Unexpected core grammar plan")),
            }
        }
        _ => return crate::sync_apply::apply(db, op),
    }
    Ok(())
}

pub fn sync_card_history(
    db: &Connection,
    sync_id: &str,
) -> Result<Vec<wire::SnapshotRecord>, StorageError> {
    let id = canonical_sync_id(db, EntityKind::Card, sync_id)?;
    let rows = db
        .prepare("SELECT record_json FROM sync_review_history ORDER BY rowid")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut history = Vec::new();
    for row in rows {
        let record: wire::SnapshotRecord = serde_json::from_str(&row)?;
        let card = match &record {
            wire::SnapshotRecord::Rating(r) => &r.card_sync_id,
            wire::SnapshotRecord::Undo(r) => &r.card_sync_id,
            _ => continue,
        };
        if canonical_sync_id(db, EntityKind::Card, card)? == id {
            history.push(record);
        }
    }
    Ok(history)
}

pub(crate) fn canonical_sync_id(
    db: &Connection,
    kind: EntityKind,
    id: &str,
) -> Result<String, StorageError> {
    let aliases = db.prepare("WITH RECURSIVE chain AS (SELECT alias_sync_id,canonical_sync_id,generation FROM sync_identity_aliases WHERE entity_kind=?1 AND alias_sync_id=?2 UNION SELECT a.alias_sync_id,a.canonical_sync_id,a.generation FROM sync_identity_aliases a JOIN chain c ON a.alias_sync_id=c.canonical_sync_id WHERE a.entity_kind=?1) SELECT alias_sync_id,canonical_sync_id,generation FROM chain")?
        .query_map(params![sync::kind_key(kind),id], |r| Ok(wire::IdentityAlias {
            entity_kind: kind, alias_sync_id: r.get(0)?, canonical_sync_id: r.get(1)?,
            generation: wire::Counter(r.get::<_, i64>(2)? as u64),
        }))?.collect::<Result<Vec<_>, _>>()?;
    wire::merge::canonical_identity(kind, id, &aliases).map_err(invalid)
}

fn baseline_values(db: &Connection, id: &str) -> Result<Vec<wire::ConflictValue>, StorageError> {
    let json = db
        .query_row(
            "SELECT baseline_json FROM sync_operation_records WHERE op_id=?1",
            [id],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten();
    match json {
        Some(json) if json.starts_with('[') => Ok(serde_json::from_str(&json)?),
        Some(json) => Ok(vec![serde_json::from_str(&json)?]),
        None => Ok(vec![]),
    }
}

fn store_baseline(
    db: &Connection,
    id: &str,
    value: wire::ConflictValue,
) -> Result<(), StorageError> {
    let mut values = baseline_values(db, id)?;
    if !values.iter().any(|v| same_content(v, &value)) {
        values.push(value);
    }
    db.execute("INSERT INTO sync_operation_records(op_id,baseline_json) VALUES(?1,?2) ON CONFLICT(op_id) DO UPDATE SET baseline_json=excluded.baseline_json",params![id,serde_json::to_string(&values)?])?;
    Ok(())
}

pub(crate) fn seed_baselines(
    db: &Connection,
    records: &[wire::SnapshotRecord],
) -> Result<(), StorageError> {
    for row in records {
        if let wire::SnapshotRecord::Card(card) = row
            && let (Some(question), Some(answer)) = (&card.question, &card.answer)
            && let Some(parent) = records.iter().find_map(|r| match r {
                wire::SnapshotRecord::Grammar(r)
                    if r.entity.sync_id == card.record.record_sync_id =>
                {
                    r.entity.parent_op_id.as_deref()
                }
                _ => None,
            })
        {
            store_baseline(
                db,
                parent,
                wire::ConflictValue::GrammarCard(wire::GrammarCardContent {
                    card_sync_id: card.entity.sync_id.clone(),
                    question: question.clone(),
                    answer: answer.clone(),
                }),
            )?;
        }
        let (e, v) = match row {
            wire::SnapshotRecord::Vocabulary(r) => (
                &r.entity,
                wire::ConflictValue::Vocabulary(Box::new(r.content.clone())),
            ),
            wire::SnapshotRecord::Grammar(r) => {
                (&r.entity, wire::ConflictValue::Grammar(r.content.clone()))
            }
            wire::SnapshotRecord::Category(r) => {
                (&r.entity, wire::ConflictValue::Category(r.content.clone()))
            }
            wire::SnapshotRecord::Card(r) => {
                let Some(progress) = &r.progress else {
                    continue;
                };
                (
                    &r.entity,
                    wire::ConflictValue::CardProgress(progress.clone()),
                )
            }
            _ => continue,
        };
        if let Some(parent) = &e.parent_op_id {
            store_baseline(db, parent, v)?;
            if e.entity_kind == EntityKind::Card {
                let history = records
                    .iter()
                    .filter_map(|r| match r {
                        wire::SnapshotRecord::Rating(r)
                            if r.card_sync_id == e.sync_id && r.active =>
                        {
                            Some(&r.op_id)
                        }
                        wire::SnapshotRecord::Undo(r)
                            if r.card_sync_id == e.sync_id && r.active =>
                        {
                            Some(&r.op_id)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                // Checkpoints carry history but no resolution bodies; preserve the selected baseline ancestry.
                db.execute("UPDATE sync_operation_records SET history_json=COALESCE(history_json,?1) WHERE op_id=?2", params![serde_json::to_string(&history)?, parent])?;
            }
        }
    }
    Ok(())
}
