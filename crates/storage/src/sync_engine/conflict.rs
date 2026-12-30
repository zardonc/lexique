use super::{canonical_sync_id, invalid, set_identity, sync_card_history, sync_local_id};
use crate::{StorageError, sync};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord};

pub(crate) fn journal(db: &Connection, op_id: &str) -> Result<Option<OplogRecord>, StorageError> {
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

pub(super) use wire::merge::same_content;
use wire::merge::value;

fn entity(op: &OplogRecord) -> Result<&EntityIdentity, StorageError> {
    op.entity
        .as_ref()
        .ok_or_else(|| invalid("Sync operation needs an entity"))
}

pub(super) fn detect_conflict(db: &Connection, op: &OplogRecord) -> Result<bool, StorageError> {
    if value(&op.operation).is_none() {
        return Ok(false);
    }
    let e = entity(op)?;
    let local = sync_local_id(db, e.entity_kind, &e.sync_id)?
        .map(|id| sync::sync_identity(db, e.entity_kind, id))
        .transpose()?;
    let candidates = local
        .as_ref()
        .map(|e| super::merge::candidates(db, e))
        .transpose()?
        .unwrap_or_default();
    let roots = candidates
        .iter()
        .map(|o| o.op_id.clone())
        .chain(super::merge::operation_roots(op))
        .chain(local.as_ref().and_then(|e| e.parent_op_id.clone()));
    let context = super::merge::context(db, roots)?;
    let decision =
        wire::merge::detect_conflict(&context, op, local.as_ref(), &candidates).map_err(invalid)?;
    for conflict in decision.conflicts {
        persist_conflict(db, &conflict)?;
    }
    if let Some(local) = local {
        for head in decision.superseded_heads {
            db.execute("UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE status='open' AND entity_kind=?2 AND entity_sync_id=?3 AND (json_extract(branch_a_json,?5)=?4 OR json_extract(branch_b_json,?5)=?4)",params![op.op_id,sync::kind_key(e.entity_kind),local.sync_id,head,sync::JSON_FIRST_CONFLICT_OP_ID])?;
        }
    }
    if decision.deactivate_incoming {
        crate::sync_apply::set_history_active(db, &op.op_id, false)?;
    }
    Ok(decision.blocked)
}

pub(crate) fn create_conflict(
    db: &Connection,
    e: &EntityIdentity,
    kind: wire::ConflictKind,
    base: Option<wire::ConflictValue>,
    a: wire::ConflictBranch,
    b: wire::ConflictBranch,
) -> Result<(), StorageError> {
    let conflict = wire::merge::make_conflict(e, kind, base, a, b).map_err(invalid)?;
    persist_conflict(db, &conflict)
}

pub(crate) fn persist_conflict(
    db: &Connection,
    c: &wire::SnapshotConflict,
) -> Result<(), StorageError> {
    db.execute("INSERT INTO sync_conflicts(conflict_id,conflict_kind,entity_kind,entity_sync_id,entity_json,base_json,branch_a_json,branch_b_json,status) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'open') ON CONFLICT(conflict_id) DO NOTHING",params![c.conflict_id,serde_json::to_value(c.conflict_kind)?.as_str(),sync::kind_key(c.entity.entity_kind),c.entity.sync_id,serde_json::to_string(&c.entity)?,c.base.as_ref().map(serde_json::to_string).transpose()?,serde_json::to_string(&c.branch_a)?,serde_json::to_string(&c.branch_b)?])?;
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
    let value = wire::merge::branch_value(&c, selected_op_id).map_err(invalid)?;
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
    wire::merge::resolution_write_allowed(&c, &result, id.is_some()).map_err(invalid)?;
    let selected_branch = selected_branch.or_else(|| wire::merge::inferred_branch(&c, &result));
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

pub(super) fn apply_resolution(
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
        && wire::merge::recover_deleted_resolution(
            result,
            entity,
            crate::sync_apply::is_deleted(db, entity)?,
        )
    {
        for id in [&result.branch_a_op_ids[0], &result.branch_b_op_ids[0]] {
            if let Some(branch) = journal(db, id)?
                && let Some(target) = &branch.entity
            {
                let target = EntityIdentity {
                    sync_id: canonical_sync_id(db, target.entity_kind, &target.sync_id)?,
                    ..target.clone()
                };
                let entity = EntityIdentity {
                    sync_id: canonical_sync_id(db, entity.entity_kind, &entity.sync_id)?,
                    ..entity.clone()
                };
                if wire::merge::same_entity(&target, &entity) {
                    deleted_conflict(db, &branch)?;
                }
            }
        }
        conflict = conflicts(db, true)?
            .into_iter()
            .find(|c| c.conflict_id == result.conflict_id);
    }
    let c = conflict.ok_or_else(|| invalid("Waiting for conflict branches before resolution"))?;
    let e = op
        .entity
        .as_ref()
        .ok_or_else(|| invalid("Resolution requires an entity"))?;
    let entity = EntityIdentity {
        sync_id: canonical_sync_id(db, e.entity_kind, &e.sync_id)?,
        ..e.clone()
    };
    wire::merge::validate_resolution(&c, result, &entity).map_err(invalid)?;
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
    let decision =
        wire::merge::resolution(&c, result, crate::sync_apply::is_deleted(db, &c.entity)?)
            .map_err(invalid)?;
    let operation = match decision {
        wire::merge::Resolution::Apply(operation) => operation,
        wire::merge::Resolution::CardProgress {
            state,
            branch: selected,
        } => {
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
            let selected_head = selected
                .op_ids
                .first()
                .ok_or_else(|| invalid("Selected conflict branch is empty"))?;
            crate::sync_apply::activate_ancestors(db, selected_head)?;
            let id = sync_local_id(db, EntityKind::Card, &c.entity.sync_id)?
                .ok_or_else(|| invalid("Missing conflicted card"))?;
            crate::sync_apply::progress(db, id, &state)?;
            crate::sync_apply::project_history(db, &c.entity.sync_id)?;
            db.execute("UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE conflict_id=?2",params![op.op_id,result.conflict_id])?;
            return set_identity(db, id, &c.entity, &op.op_id);
        }
        wire::merge::Resolution::Deleted(kind) => {
            if kind == EntityKind::Card {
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

pub(super) fn deletion_conflict(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let e = entity(op)?;
    let current = sync_local_id(db, e.entity_kind, &e.sync_id)?
        .map(|id| sync::sync_identity(db, e.entity_kind, id))
        .transpose()?;
    let context = super::merge::context(
        db,
        super::merge::operation_roots(op)
            .into_iter()
            .chain(current.as_ref().and_then(|e| e.parent_op_id.clone())),
    )?;
    if let Some(c) =
        wire::merge::deletion_conflict(&context, op, current.as_ref()).map_err(invalid)?
    {
        persist_conflict(db, &c)?;
    }
    Ok(())
}

pub(super) fn deleted_conflict(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let Some(content) = value(&op.operation) else {
        return Ok(());
    };
    let e = entity(op)?;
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
    let context = super::merge::context(
        db,
        std::iter::once(deletion.clone()).chain(e.parent_op_id.clone()),
    )?;
    let canonical = EntityIdentity {
        sync_id: canonical,
        ..e.clone()
    };
    if let Some(c) = wire::merge::deleted_conflict(&context, &canonical, op_id, content, &deletion)
        .map_err(invalid)?
    {
        persist_conflict(db, &c)?;
    }
    Ok(())
}

fn apply_operation_value(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let e = entity(op)?;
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
