use crate::{StorageError, sync};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord, ProtocolRecord};

fn invalid(message: impl Into<String>) -> StorageError {
    StorageError::Invalid(message.into())
}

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
            .prepare("SELECT 1 FROM sync_state WHERE drive_folder_id IS NOT NULL")?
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
        tx.execute(
            "UPDATE sync_batches SET state='quarantined' WHERE state!='published'",
            [],
        )?;
        tx.execute(
            "UPDATE sync_state SET replica_id=lower(hex(randomblob(16))),next_seq=1 WHERE id=1",
            [],
        )?;
        for table in [
            "sync_verified_commits",
            "sync_applied_ops",
            "sync_remote_frontiers",
        ] {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        tx.execute("UPDATE sync_state SET last_checkpoint_id=NULL,drive_changes_page_token=NULL WHERE id=1", [])?;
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
        let existing: Option<String> = tx
            .query_row(
                "SELECT content_sha256 FROM sync_applied_ops WHERE op_id=?1",
                [&op.op_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(existing) = existing {
            if existing != hash {
                return Err(invalid(
                    "Operation ID collision: replica clone or changed remote operation",
                ));
            }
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
            if local.is_some_and(|j| wire::sha256(j.as_bytes()) != hash) {
                return Err(invalid("Replica sequence collision"));
            }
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
        if op.seq.0 > frontier as u64 + 1 {
            return Err(invalid("Waiting for complete sync batch: sequence gap"));
        }
        let json = String::from_utf8(bytes).expect("JSON is UTF-8");
        let mut changed = false;
        if let Some(local) = journal(&tx, &op.op_id)? {
            if wire::sha256(&wire::encode_json(&local).map_err(sync::protocol_error)?) != hash {
                return Err(invalid(
                    "Operation ID collision: replica clone or changed remote operation",
                ));
            }
        } else {
            if op.seq.0 > frontier as u64 {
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
                db.execute("DELETE FROM sync_retained_usage WHERE json_extract(record_json,'$.source_op_id')=?1",[&undo.rating_op_id])?;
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
            if let Some(id) = sync_local_id(db, e.entity_kind, &e.sync_id)? {
                db.execute("UPDATE vocabulary SET headword=?1,notes=?2,updated_at=?3,revision=revision+1 WHERE id=?4",params![content.title,content.body,content.updated_at.0,id])?;
                set_identity(db, id, e, &op.op_id)?;
            } else {
                db.execute("INSERT INTO vocabulary(headword,notes,snapshot,record_kind,created_at,updated_at) VALUES(?1,?2,NULL,'grammar',?3,?4)",params![content.title,content.body,content.created_at.0,content.updated_at.0])?;
                let id = db.last_insert_rowid();
                db.execute(
                    "UPDATE grammar_exchange_identities SET exchange_id=?1 WHERE record_id=?2",
                    params![e.sync_id, id],
                )?;
                set_identity(db, id, e, &op.op_id)?;
            }
        }
        _ => return crate::sync_apply::apply(db, op),
    }
    Ok(())
}

fn journal(db: &Connection, op_id: &str) -> Result<Option<OplogRecord>, StorageError> {
    let json: Option<String> = db
        .query_row(
            "SELECT record_json FROM sync_operation_records WHERE op_id=?1 AND record_json IS NOT NULL UNION ALL SELECT payload_json FROM sync_outbox WHERE op_id=?1 LIMIT 1",
            [op_id],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten();
    json.map(|j| sync::decode_local_operation(&j)).transpose()
}

fn value(op: &Operation) -> Option<wire::ConflictValue> {
    use wire::ConflictValue as V;
    match op {
        Operation::VocabUpsert(c) => Some(V::Vocabulary(c.clone())),
        Operation::GrammarUpsert(c) => Some(V::Grammar(c.clone())),
        Operation::GrammarUpsertCard(c) => Some(V::GrammarCard(c.clone())),
        Operation::CategoryCreate(c) | Operation::CategoryRename(c) => Some(V::Category(c.clone())),
        Operation::CardRate(c) => Some(V::CardProgress(c.result.card.clone())),
        Operation::CardUndo(c) => Some(V::CardProgress(c.restored_state.clone())),
        Operation::ConflictResolve(c) => Some(c.result.clone()),
        _ => None,
    }
}

fn same_content(a: &wire::ConflictValue, b: &wire::ConflictValue) -> bool {
    match (a, b) {
        (wire::ConflictValue::GrammarCard(a), wire::ConflictValue::GrammarCard(b)) => {
            a.card_sync_id == b.card_sync_id
        }
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

fn lineage(db: &Connection, head: Option<&str>) -> Result<Vec<OplogRecord>, StorageError> {
    let mut chain = Vec::new();
    let mut next = head.map(str::to_owned);
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = next {
        if !seen.insert(id.clone()) {
            return Err(invalid("Operation ancestry cycle"));
        }
        let Some(op) = journal(db, &id)? else {
            break;
        };
        next = match &op.operation {
            Operation::ConflictResolve(r)
                if matches!(r.result, wire::ConflictValue::CardProgress(_)) =>
            {
                r.selected_branch.clone()
            }
            _ => op.entity.as_ref().and_then(|e| e.parent_op_id.clone()),
        };
        chain.push(op);
    }
    Ok(chain)
}

fn detect_conflict(db: &Connection, op: &OplogRecord) -> Result<bool, StorageError> {
    let Some(incoming) = value(&op.operation) else {
        return Ok(false);
    };
    let e = op.entity.as_ref().unwrap();
    let Some(id) = sync_local_id(db, e.entity_kind, &e.sync_id)? else {
        return Ok(false);
    };
    let local = sync::sync_identity(db, e.entity_kind, id)?;
    let rows=db.prepare("SELECT record_json FROM (SELECT record_json FROM sync_operation_records WHERE record_json IS NOT NULL UNION ALL SELECT payload_json AS record_json FROM sync_outbox) WHERE json_extract(record_json,'$.entity.entity_kind')=?1 AND (json_extract(record_json,'$.entity.sync_id')=?2 OR json_extract(record_json,'$.entity.sync_id') IN (SELECT alias_sync_id FROM sync_identity_aliases WHERE entity_kind=?1 AND canonical_sync_id=?2))")?.query_map(params![sync::kind_key(e.entity_kind),local.sync_id],|r|r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?;
    let mut candidates = Vec::new();
    for json in rows {
        let candidate: OplogRecord = sync::decode_local_operation(&json)?;
        if let Some(identity) = &candidate.entity
            && identity.entity_kind == e.entity_kind
            && canonical_sync_id(db, e.entity_kind, &identity.sync_id)? == local.sync_id
            && value(&candidate.operation).is_some_and(|v| same_content(&v, &incoming))
        {
            candidates.push(candidate);
        }
    }
    let mut ancestors = std::collections::HashSet::new();
    for head in candidates.iter().chain(std::iter::once(op)) {
        for ancestor in lineage(
            db,
            head.entity.as_ref().and_then(|e| e.parent_op_id.as_deref()),
        )? {
            ancestors.extend(
                ancestor
                    .entity
                    .as_ref()
                    .and_then(|e| e.parent_op_id.clone()),
            );
            ancestors.insert(ancestor.op_id);
        }
        if let Operation::ConflictResolve(r) = &head.operation {
            ancestors.extend(r.branch_a_op_ids.iter().chain(&r.branch_b_op_ids).cloned());
        }
    }
    let mut conflict = false;
    let local_chain = lineage(db, local.parent_op_id.as_deref())?;
    let baseline_head = local_chain
        .last()
        .and_then(|o| o.entity.as_ref())
        .and_then(|e| e.parent_op_id.as_deref())
        .or(local.parent_op_id.as_deref());
    if !local_chain
        .iter()
        .any(|o| value(&o.operation).is_some_and(|v| same_content(&v, &incoming)))
        && let Some(head) = baseline_head
        && head != op.op_id
        && !ancestors.contains(head)
        && e.parent_op_id.as_deref() != Some(head)
        && let Some(current) = baseline_values(db, head)?
            .into_iter()
            .find(|v| same_content(v, &incoming))
    {
        let kind = match incoming {
            wire::ConflictValue::CardProgress(_) => wire::ConflictKind::CardProgress,
            wire::ConflictValue::Category(_) => wire::ConflictKind::CategoryRename,
            _ => wire::ConflictKind::NoteContent,
        };
        create_conflict(
            db,
            &local,
            kind,
            None,
            wire::ConflictBranch {
                op_ids: vec![head.into()],
                value: current,
            },
            wire::ConflictBranch {
                op_ids: std::iter::once(op.op_id.clone())
                    .chain(
                        lineage(db, e.parent_op_id.as_deref())?
                            .into_iter()
                            .map(|o| o.op_id),
                    )
                    .collect(),
                value: incoming,
            },
        )?;
        conflict = true;
    }
    for ancestor in lineage(db, e.parent_op_id.as_deref())? {
        db.execute("UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE status='open' AND entity_kind=?2 AND entity_sync_id=?3 AND (json_extract(branch_a_json,'$.op_ids[0]')=?4 OR json_extract(branch_b_json,'$.op_ids[0]')=?4)",params![op.op_id,sync::kind_key(e.entity_kind),local.sync_id,ancestor.op_id])?;
    }
    for current in candidates
        .iter()
        .filter(|head| !ancestors.contains(&head.op_id) && head.op_id != op.op_id)
    {
        conflict |= detect_pair(db, op, &local, current)?;
    }
    if conflict && e.entity_kind == EntityKind::Card {
        crate::sync_apply::set_history_active(db, &op.op_id, false)?;
    }
    Ok(conflict)
}

fn detect_pair(
    db: &Connection,
    op: &OplogRecord,
    local: &EntityIdentity,
    head: &OplogRecord,
) -> Result<bool, StorageError> {
    let incoming = value(&op.operation).unwrap();
    let e = op.entity.as_ref().unwrap();
    let local_chain = lineage(db, Some(&head.op_id))?;
    let remote_chain = lineage(db, e.parent_op_id.as_deref())?;
    let Some(current) = local_chain
        .iter()
        .find(|o| value(&o.operation).is_some_and(|v| same_content(&v, &incoming)))
    else {
        return Ok(false);
    };
    if remote_chain.iter().any(|o| o.op_id == current.op_id) {
        return Ok(false);
    }
    if local_chain.iter().any(|o| o.op_id == op.op_id) {
        return Ok(true);
    }
    let common = local_chain
        .iter()
        .find(|a| remote_chain.iter().any(|b| a.op_id == b.op_id));
    let branch = |head: &OplogRecord, chain: &[OplogRecord]| wire::ConflictBranch {
        op_ids: std::iter::once(head.op_id.clone())
            .chain(
                chain
                    .iter()
                    .take_while(|o| common.is_none_or(|c| o.op_id != c.op_id))
                    .map(|o| o.op_id.clone()),
            )
            .collect(),
        value: value(&head.operation).unwrap(),
    };
    let kind = match incoming {
        wire::ConflictValue::CardProgress(_) => wire::ConflictKind::CardProgress,
        wire::ConflictValue::Category(_) => wire::ConflictKind::CategoryRename,
        _ => wire::ConflictKind::NoteContent,
    };
    let a = branch(
        current,
        &local_chain[local_chain
            .iter()
            .position(|o| o.op_id == current.op_id)
            .unwrap()
            + 1..],
    );
    let b = branch(op, &remote_chain);
    let mut base = common
        .and_then(|c| value(&c.operation))
        .filter(|v| same_content(v, &incoming));
    if base.is_none() {
        let left = local_chain
            .last()
            .and_then(|o| o.entity.as_ref())
            .and_then(|e| e.parent_op_id.as_deref());
        let right = remote_chain
            .last()
            .and_then(|o| o.entity.as_ref())
            .and_then(|e| e.parent_op_id.as_deref())
            .or(e.parent_op_id.as_deref());
        if let Some(parent) = left.filter(|p| Some(*p) == right) {
            base = baseline_values(db, parent)?
                .into_iter()
                .find(|v| same_content(v, &incoming));
        }
    }
    create_conflict(db, local, kind, base, a, b)?;
    Ok(true)
}

pub(crate) fn create_conflict(
    db: &Connection,
    e: &EntityIdentity,
    kind: wire::ConflictKind,
    base: Option<wire::ConflictValue>,
    mut a: wire::ConflictBranch,
    mut b: wire::ConflictBranch,
) -> Result<(), StorageError> {
    if a.op_ids.is_empty() || b.op_ids.is_empty() {
        return Err(invalid("Conflict branch is empty"));
    }
    if a.op_ids[0] > b.op_ids[0] {
        std::mem::swap(&mut a, &mut b);
    }
    let id = wire::sha256(
        format!(
            "{}:{}:{}",
            sync::kind_key(e.entity_kind),
            a.op_ids[0],
            b.op_ids[0]
        )
        .as_bytes(),
    )[..32]
        .to_owned();
    db.execute("INSERT INTO sync_conflicts(conflict_id,conflict_kind,entity_kind,entity_sync_id,entity_json,base_json,branch_a_json,branch_b_json,status) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'open') ON CONFLICT(conflict_id) DO NOTHING",params![id,serde_json::to_value(kind)?.as_str(),sync::kind_key(e.entity_kind),e.sync_id,serde_json::to_string(e)?,base.as_ref().map(serde_json::to_string).transpose()?,serde_json::to_string(&a)?,serde_json::to_string(&b)?])?;
    Ok(())
}

pub fn sync_conflicts(db: &Connection) -> Result<Vec<wire::SnapshotConflict>, StorageError> {
    conflicts(db, false)
}

pub(crate) fn conflicts(
    db: &Connection,
    include_resolved: bool,
) -> Result<Vec<wire::SnapshotConflict>, StorageError> {
    let rows=db.prepare("SELECT conflict_id,conflict_kind,entity_json,base_json,branch_a_json,branch_b_json FROM sync_conflicts WHERE status='open' OR ?1 ORDER BY conflict_id")?.query_map([include_resolved],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?)))?.collect::<Result<Vec<_>,_>>()?;
    rows.into_iter()
        .map(|(id, kind, e, base, a, b)| {
            Ok(wire::SnapshotConflict {
                conflict_id: id,
                conflict_kind: serde_json::from_value(serde_json::Value::String(kind))?,
                entity: serde_json::from_str(&e)?,
                base: base.as_deref().map(serde_json::from_str).transpose()?,
                branch_a: serde_json::from_str(&a)?,
                branch_b: serde_json::from_str(&b)?,
            })
        })
        .collect()
}

pub fn resolve_sync_conflict(
    db: &mut Connection,
    conflict_id: &str,
    result: wire::ConflictValue,
) -> Result<OplogRecord, StorageError> {
    resolve(db, conflict_id, result, None)
}

pub fn resolve_sync_conflict_branch(
    db: &mut Connection,
    conflict_id: &str,
    selected_op_id: &str,
) -> Result<OplogRecord, StorageError> {
    let c = sync_conflicts(db)?
        .into_iter()
        .find(|c| c.conflict_id == conflict_id)
        .ok_or_else(|| invalid("Conflict is no longer open"))?;
    let value = if c
        .branch_a
        .op_ids
        .first()
        .is_some_and(|id| id == selected_op_id)
    {
        c.branch_a.value
    } else if c
        .branch_b
        .op_ids
        .first()
        .is_some_and(|id| id == selected_op_id)
    {
        c.branch_b.value
    } else {
        return Err(invalid("Selected operation is outside the target conflict"));
    };
    let selected_branch =
        matches!(value, wire::ConflictValue::CardProgress(_)).then(|| selected_op_id.into());
    resolve(db, conflict_id, value, selected_branch)
}

fn resolve(
    db: &mut Connection,
    conflict_id: &str,
    result: wire::ConflictValue,
    selected_branch: Option<String>,
) -> Result<OplogRecord, StorageError> {
    let tx = sync::begin_write(db)?;
    let c = sync_conflicts(&tx)?
        .into_iter()
        .find(|c| c.conflict_id == conflict_id)
        .ok_or_else(|| invalid("Conflict is no longer open"))?;
    let id = sync_local_id(&tx, c.entity.entity_kind, &c.entity.sync_id)?;
    if id.is_none() && result != wire::ConflictValue::Deleted(c.entity.entity_kind) {
        return Err(invalid("Confirm deletion of this entity"));
    }
    let selected_branch = selected_branch.or_else(|| {
        if !matches!(result, wire::ConflictValue::CardProgress(_))
            || c.branch_a.value == c.branch_b.value
        {
            None
        } else if result == c.branch_a.value {
            c.branch_a.op_ids.first().cloned()
        } else if result == c.branch_b.value {
            c.branch_b.op_ids.first().cloned()
        } else {
            None
        }
    });
    let result = wire::ResolveConflict {
        conflict_id: conflict_id.into(),
        branch_a_op_ids: c.branch_a.op_ids,
        branch_b_op_ids: c.branch_b.op_ids,
        result,
        selected_branch,
    };
    let op = sync::enqueue_identified(
        &tx,
        Some(c.entity),
        Operation::ConflictResolve(result.clone()),
    )?;
    tx.execute("UPDATE sync_state SET write_group_id=NULL WHERE id=1", [])?;
    apply_resolution(&tx, &op, &result)?;
    tx.commit()?;
    Ok(op)
}

fn apply_resolution(
    db: &Connection,
    op: &OplogRecord,
    result: &wire::ResolveConflict,
) -> Result<(), StorageError> {
    let mut conflict = conflicts(db, true)?
        .into_iter()
        .find(|c| c.conflict_id == result.conflict_id);
    // Undo-before-deletion can leave no local conflict row for a remote confirmation.
    if conflict.is_none()
        && let Some(entity) = &op.entity
        && result.result == wire::ConflictValue::Deleted(entity.entity_kind)
        && crate::sync_apply::is_deleted(db, entity)?
    {
        for id in [&result.branch_a_op_ids[0], &result.branch_b_op_ids[0]] {
            if let Some(branch) = journal(db, id)?
                && let Some(target) = &branch.entity
                && target.entity_kind == entity.entity_kind
                && target.generation == entity.generation
                && canonical_sync_id(db, target.entity_kind, &target.sync_id)?
                    == canonical_sync_id(db, entity.entity_kind, &entity.sync_id)?
            {
                deleted_conflict(db, &branch)?;
            }
        }
        conflict = conflicts(db, true)?
            .into_iter()
            .find(|c| c.conflict_id == result.conflict_id);
    }
    let c = conflict.ok_or_else(|| invalid("Waiting for conflict branches before resolution"))?;
    // Checkpoints retain branch heads while full peers can retain a longer ancestry.
    let matches_branch = |a: &[String], b: &[String]| {
        !a.is_empty() && !b.is_empty() && (a.starts_with(b) || b.starts_with(a))
    };
    if !matches_branch(&result.branch_a_op_ids, &c.branch_a.op_ids)
        || !matches_branch(&result.branch_b_op_ids, &c.branch_b.op_ids)
        || result.result.entity_kind() != c.entity.entity_kind
    {
        return Err(invalid("Resolution does not match the conflict branches"));
    }
    if matches!(result.result, wire::ConflictValue::Category(_))
        && result.result != c.branch_a.value
        && result.result != c.branch_b.value
    {
        return Err(invalid("Choose one saved category name branch"));
    }
    let entity = op
        .entity
        .as_ref()
        .ok_or_else(|| invalid("Resolution requires an entity"))?;
    if entity.entity_kind != c.entity.entity_kind
        || entity.generation != c.entity.generation
        || canonical_sync_id(db, entity.entity_kind, &entity.sync_id)? != c.entity.sync_id
    {
        return Err(invalid("Resolution does not match the conflict entity"));
    }
    let already_resolved: bool = db.query_row(
        "SELECT status='resolved' FROM sync_conflicts WHERE conflict_id=?1",
        [&result.conflict_id],
        |r| r.get(0),
    )?;
    // Concurrent decisions are themselves branches; neither device silently overrides the other.
    if already_resolved
        && !matches!(result.result, wire::ConflictValue::CardProgress(_))
        && detect_conflict(db, op)?
    {
        return Ok(());
    }
    let operation = match &result.result {
        wire::ConflictValue::Vocabulary(v) => Operation::VocabUpsert(v.clone()),
        wire::ConflictValue::Grammar(v) => Operation::GrammarUpsert(v.clone()),
        wire::ConflictValue::GrammarCard(v) => Operation::GrammarUpsertCard(v.clone()),
        wire::ConflictValue::Category(v) => Operation::CategoryRename(v.clone()),
        wire::ConflictValue::CardProgress(state) => {
            let selected = match result.selected_branch.as_ref() {
                Some(id)
                    if c.branch_a.op_ids.first() == Some(id)
                        && result.result == c.branch_a.value =>
                {
                    &c.branch_a
                }
                Some(id)
                    if c.branch_b.op_ids.first() == Some(id)
                        && result.result == c.branch_b.value =>
                {
                    &c.branch_b
                }
                None if result.result == c.branch_a.value && result.result != c.branch_b.value => {
                    &c.branch_a
                }
                None if result.result == c.branch_b.value && result.result != c.branch_a.value => {
                    &c.branch_b
                }
                _ => return Err(invalid("Choose one saved card schedule branch")),
            };
            if already_resolved && detect_conflict(db, op)? {
                return Ok(());
            }
            for row in sync_card_history(db, &c.entity.sync_id)? {
                let id = match row {
                    wire::SnapshotRecord::Rating(r) => r.op_id,
                    wire::SnapshotRecord::Undo(r) => r.op_id,
                    _ => continue,
                };
                crate::sync_apply::set_history_active(db, &id, false)?;
            }
            for id in &selected.op_ids {
                crate::sync_apply::set_history_active(db, id, true)?;
            }
            crate::sync_apply::activate_ancestors(db, selected.op_ids.first().unwrap())?;
            let id = sync_local_id(db, EntityKind::Card, &c.entity.sync_id)?
                .ok_or_else(|| invalid("Missing conflicted card"))?;
            crate::sync_apply::progress(db, id, state)?;
            crate::sync_apply::project_history(db, &c.entity.sync_id)?;
            db.execute("UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE conflict_id=?2",params![op.op_id,result.conflict_id])?;
            return set_identity(db, id, &c.entity, &op.op_id);
        }
        wire::ConflictValue::Deleted(kind) => {
            if !crate::sync_apply::is_deleted(db, &c.entity)? || *kind != c.entity.entity_kind {
                return Err(invalid("Entity is not deleted"));
            }
            if *kind == EntityKind::Card {
                for row in sync_card_history(db, &c.entity.sync_id)? {
                    let id = match row {
                        wire::SnapshotRecord::Rating(r) => r.op_id,
                        wire::SnapshotRecord::Undo(r) => r.op_id,
                        _ => continue,
                    };
                    crate::sync_apply::set_history_active(db, &id, false)?;
                }
            }
            db.execute("UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE conflict_id=?2",params![op.op_id,result.conflict_id])?;
            return Ok(());
        }
    };
    db.execute(
        "UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE conflict_id=?2",
        params![op.op_id, result.conflict_id],
    )?;
    let resolved = OplogRecord {
        operation,
        entity: Some(EntityIdentity {
            parent_op_id: None,
            ..c.entity
        }),
        ..op.clone()
    };
    apply_operation_value(db, &resolved)
}

fn deletion_conflict(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let e = op.entity.as_ref().unwrap();
    let Some(id) = sync_local_id(db, e.entity_kind, &e.sync_id)? else {
        return Ok(());
    };
    let current = sync::sync_identity(db, e.entity_kind, id)?;
    if current.parent_op_id == e.parent_op_id {
        return Ok(());
    }
    let Some(head) = current.parent_op_id.as_deref() else {
        return Ok(());
    };
    if lineage(db, e.parent_op_id.as_deref())?
        .iter()
        .any(|o| o.op_id == head)
    {
        return Ok(());
    }
    let content = journal(db, head)?
        .as_ref()
        .and_then(|o| value(&o.operation))
        .or(baseline_value(db, head)?);
    let Some(content) = content else {
        return Ok(());
    };
    create_conflict(
        db,
        &current,
        wire::ConflictKind::NoteContent,
        e.parent_op_id
            .as_deref()
            .map(|p| journal(db, p))
            .transpose()?
            .flatten()
            .and_then(|o| value(&o.operation)),
        wire::ConflictBranch {
            op_ids: vec![head.into()],
            value: content,
        },
        wire::ConflictBranch {
            op_ids: vec![op.op_id.clone()],
            value: wire::ConflictValue::Deleted(e.entity_kind),
        },
    )
}

fn deleted_conflict(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let Some(content) = value(&op.operation) else {
        return Ok(());
    };
    let e = op.entity.as_ref().unwrap();
    deleted_conflict_value(db, e, &op.op_id, content)
}

pub(crate) fn deleted_rating_conflict(
    db: &Connection,
    entity: &EntityIdentity,
    rating: &wire::SnapshotRating,
) -> Result<(), StorageError> {
    let entity = EntityIdentity {
        parent_op_id: rating.parent_op_id.clone(),
        ..entity.clone()
    };
    deleted_conflict_value(
        db,
        &entity,
        &rating.op_id,
        wire::ConflictValue::CardProgress(rating.rating.result.card.clone()),
    )
}

fn deleted_conflict_value(
    db: &Connection,
    e: &EntityIdentity,
    op_id: &str,
    content: wire::ConflictValue,
) -> Result<(), StorageError> {
    let canonical = canonical_sync_id(db, e.entity_kind, &e.sync_id)?;
    let deletion:String=db.query_row("SELECT deleted_by_op FROM sync_tombstones WHERE entity_kind=?1 AND sync_id=?2 ORDER BY generation DESC LIMIT 1",params![sync::kind_key(e.entity_kind),canonical],|r|r.get(0))?;
    let chain = lineage(db, Some(&deletion))?;
    if chain.iter().any(|o| o.op_id == op_id) {
        return Ok(());
    }
    create_conflict(
        db,
        &EntityIdentity {
            sync_id: canonical,
            ..e.clone()
        },
        if e.entity_kind == EntityKind::Card {
            wire::ConflictKind::CardProgress
        } else {
            wire::ConflictKind::NoteContent
        },
        e.parent_op_id
            .as_deref()
            .map(|p| journal(db, p))
            .transpose()?
            .flatten()
            .and_then(|o| value(&o.operation)),
        wire::ConflictBranch {
            op_ids: vec![deletion],
            value: wire::ConflictValue::Deleted(e.entity_kind),
        },
        wire::ConflictBranch {
            op_ids: vec![op_id.into()],
            value: content,
        },
    )
}

fn apply_operation_value(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let e = op.entity.as_ref().unwrap();
    let id = sync_local_id(db, e.entity_kind, &e.sync_id)?
        .ok_or_else(|| invalid("Missing resolved entity"))?;
    if let Operation::GrammarUpsert(c) = &op.operation {
        crate::grammar::validate_title(&c.title)?;
        if c.body.chars().count() > 20_000 {
            return Err(invalid("Grammar body is too long"));
        }
        db.execute("UPDATE vocabulary SET headword=?1,notes=?2,updated_at=?3,revision=revision+1 WHERE id=?4",params![c.title,c.body,c.updated_at.0,id])?;
        set_identity(db, id, e, &op.op_id)?;
        Ok(())
    } else {
        crate::sync_apply::apply(db, op)
    }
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
    let mut id = id.to_owned();
    let mut seen = std::collections::HashSet::new();
    while seen.insert(id.clone()) {
        let next:Option<String>=db.query_row("SELECT canonical_sync_id FROM sync_identity_aliases WHERE entity_kind=?1 AND alias_sync_id=?2",params![sync::kind_key(kind),id],|r|r.get(0)).optional()?;
        match next {
            Some(next) => id = next,
            None => return Ok(id),
        }
    }
    Err(invalid("Sync identity alias cycle"))
}

fn baseline_value(db: &Connection, id: &str) -> Result<Option<wire::ConflictValue>, StorageError> {
    let values = baseline_values(db, id)?;
    Ok(values
        .iter()
        .find(|v| !matches!(v, wire::ConflictValue::GrammarCard(_)))
        .cloned()
        .or_else(|| values.into_iter().next()))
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
