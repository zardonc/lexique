use crate::{SnapshotSyncHistory, SnapshotSyncIdentity, SnapshotSyncLearning, StorageError, sync};
use lexique_sync::{self as wire, EntityKind};
use rusqlite::{Connection, params};

fn json_rows<T: serde::de::DeserializeOwned>(
    db: &Connection,
    sql: &str,
) -> Result<Vec<T>, StorageError> {
    db.prepare(sql)?
        .query_map([], |r| r.get::<_, String>(0))?
        .map(|r| Ok(serde_json::from_str(&r?)?))
        .collect()
}

pub(crate) fn capture(db: &Connection) -> Result<SnapshotSyncLearning, StorageError> {
    let identities = db
        .prepare(
            "SELECT entity_kind,local_id FROM sync_entity_identities ORDER BY entity_kind,local_id",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .map(|row| {
            let (kind, id) = row?;
            let kind = sync::convert(&kind)?;
            let entity = if kind == EntityKind::Category {
                crate::sync_checkpoint::category_identity(db, id)?
            } else {
                sync::sync_identity(db, kind, id)?
            };
            Ok(SnapshotSyncIdentity {
                local_id: id,
                entity,
            })
        })
        .collect::<Result<_, StorageError>>()?;
    let history = db
        .prepare("SELECT local_operation,record_json FROM sync_review_history ORDER BY rowid")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .map(|row| {
            let (local_operation, json) = row?;
            Ok(SnapshotSyncHistory {
                local_operation,
                record: serde_json::from_str(&json)?,
            })
        })
        .collect::<Result<_, StorageError>>()?;
    Ok(SnapshotSyncLearning {
        identities,
        history,
        conflicts: crate::sync_engine::conflicts(db, true)?
            .into_iter()
            .map(|conflict| {
                let resolved_by_op = db.query_row(
                    "SELECT resolved_by_op FROM sync_conflicts WHERE conflict_id=?1",
                    [&conflict.conflict_id],
                    |r| r.get(0),
                )?;
                Ok(crate::SnapshotSyncConflict {
                    conflict,
                    resolved_by_op,
                })
            })
            .collect::<Result<_, StorageError>>()?,
        aliases: sync::identity_aliases(db)?,
        tombstones: sync::tombstones(db)?,
        retained_usage: json_rows(
            db,
            "SELECT record_json FROM sync_retained_usage ORDER BY usage_id",
        )?,
    })
}

pub(crate) fn install(
    db: &Connection,
    learning: &SnapshotSyncLearning,
) -> Result<(), StorageError> {
    db.execute("DELETE FROM sync_entity_identities", [])?;
    for i in &learning.identities {
        db.execute("INSERT INTO sync_entity_identities(entity_kind,local_id,sync_id,generation,parent_op_id) VALUES(?1,?2,?3,?4,?5)",params![sync::kind_key(i.entity.entity_kind),i.local_id,i.entity.sync_id,sync::sql_counter(i.entity.generation.0)?,i.entity.parent_op_id])?;
    }
    for a in &learning.aliases {
        db.execute("INSERT INTO sync_identity_aliases(entity_kind,alias_sync_id,canonical_sync_id,generation) VALUES(?1,?2,?3,?4)",params![sync::kind_key(a.entity_kind),a.alias_sync_id,a.canonical_sync_id,sync::sql_counter(a.generation.0)?])?;
    }
    for t in &learning.tombstones {
        db.execute("INSERT INTO sync_tombstones(entity_kind,sync_id,generation,deleted_by_op,deleted_at,context_json) VALUES(?1,?2,?3,?4,?5,?6)",params![sync::kind_key(t.entity_kind),t.sync_id,sync::sql_counter(t.generation.0)?,t.deleted_by_op,t.deleted_at.0,t.context.as_ref().map(serde_json::to_string).transpose()?])?;
    }
    for c in &learning.conflicts {
        let resolved = &c.resolved_by_op;
        let c = &c.conflict;
        db.execute("INSERT INTO sync_conflicts(conflict_id,conflict_kind,entity_kind,entity_sync_id,entity_json,base_json,branch_a_json,branch_b_json,status,resolved_by_op) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![c.conflict_id,serde_json::to_value(c.conflict_kind)?.as_str(),sync::kind_key(c.entity.entity_kind),c.entity.sync_id,serde_json::to_string(&c.entity)?,c.base.as_ref().map(serde_json::to_string).transpose()?,serde_json::to_string(&c.branch_a)?,serde_json::to_string(&c.branch_b)?,if resolved.is_some(){"resolved"}else{"open"},resolved])?;
    }
    for h in &learning.history {
        crate::sync_history::store(db, &h.local_operation, &h.record)?;
    }
    for u in &learning.retained_usage {
        crate::sync_history::store_usage(db, u)?;
    }
    Ok(())
}

pub(crate) fn validate_conflict(c: &wire::SnapshotConflict) -> Result<(), StorageError> {
    lexique_core::portable::snapshot_sync::validate_conflict(c).map_err(Into::into)
}
