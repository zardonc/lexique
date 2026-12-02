use crate::{
    LearningSnapshot, SnapshotSyncHistory, SnapshotSyncIdentity, SnapshotSyncLearning,
    StorageError, sync,
};
use lexique_sync::{self as wire, EntityKind, ProtocolRecord, SnapshotRecord};
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};

fn invalid(message: &str) -> StorageError {
    StorageError::Invalid(message.into())
}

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
            Ok(SnapshotSyncIdentity {
                local_id: id,
                entity: sync::sync_identity(db, sync::convert(&kind)?, id)?,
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
        identities, history, conflicts: crate::sync_engine::conflicts(db,true)?.into_iter().map(|conflict| {
            let resolved_by_op = db.query_row("SELECT resolved_by_op FROM sync_conflicts WHERE conflict_id=?1",[&conflict.conflict_id],|r|r.get(0))?;
            Ok(crate::SnapshotSyncConflict { conflict, resolved_by_op })
        }).collect::<Result<_,StorageError>>()?,
        aliases: db.prepare("SELECT entity_kind,alias_sync_id,canonical_sync_id,generation FROM sync_identity_aliases ORDER BY entity_kind,alias_sync_id")?.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?)))?.map(|r| {let (kind,alias,canonical,generation)=r?; Ok(wire::IdentityAlias {entity_kind:sync::convert(&kind)?,alias_sync_id:alias,canonical_sync_id:canonical,generation:wire::Counter(generation as u64)})}).collect::<Result<_,StorageError>>()?,
        tombstones: db.prepare("SELECT entity_kind,sync_id,generation,deleted_by_op,deleted_at,context_json FROM sync_tombstones ORDER BY entity_kind,sync_id,generation")?.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?,r.get::<_,Option<String>>(5)?)))?.map(|r| {let (kind,id,generation,op,at,context)=r?; Ok(wire::SyncTombstone {entity_kind:sync::convert(&kind)?,sync_id:id,generation:wire::Counter(generation as u64),deleted_by_op:op,deleted_at:wire::Timestamp(at),context:context.map(|v|serde_json::from_str(&v)).transpose()?})}).collect::<Result<_,StorageError>>()?,
        retained_usage: json_rows(db,"SELECT record_json FROM sync_retained_usage ORDER BY usage_id")?,
    })
}

pub(crate) fn validate(snapshot: &LearningSnapshot) -> Result<(), StorageError> {
    let Some(learning) = &snapshot.sync_learning else {
        return if snapshot.snapshot_version < 6 {
            Ok(())
        } else {
            Err(invalid("Snapshot v6 requires committed sync learning"))
        };
    };
    if snapshot.snapshot_version < 6 {
        return Err(invalid("Committed sync learning requires snapshot v6"));
    }
    let mut locals = HashSet::new();
    let mut identities = HashSet::new();
    for identity in &learning.identities {
        identity.entity.validate().map_err(sync::protocol_error)?;
        sync::sql_counter(identity.entity.generation.0)?;
        let kind = identity.entity.entity_kind;
        let live = match kind {
            EntityKind::Vocabulary => snapshot.records.iter().any(|r| r.id == identity.local_id),
            EntityKind::Grammar => snapshot
                .grammar_records
                .iter()
                .any(|r| r.id == identity.local_id),
            EntityKind::Category => snapshot
                .categories
                .iter()
                .any(|r| r.id == identity.local_id),
            EntityKind::Card => snapshot.cards.iter().any(|r| r.id == identity.local_id),
        };
        if !live
            || !locals.insert((sync::kind_key(kind), identity.local_id))
            || !identities.insert((sync::kind_key(kind), identity.entity.sync_id.as_str()))
        {
            return Err(invalid("Invalid committed sync identity mapping"));
        }
    }
    if locals.len()
        != snapshot.records.len()
            + snapshot.grammar_records.len()
            + snapshot.categories.len()
            + snapshot.cards.len()
    {
        return Err(invalid("Incomplete committed sync identity mapping"));
    }
    let mut tombstones = HashSet::new();
    for t in &learning.tombstones {
        SnapshotRecord::SyncTombstone(t.clone())
            .validate()
            .map_err(sync::protocol_error)?;
        sync::sql_counter(t.generation.0)?;
        crate::grammar::validate_operation(&t.deleted_by_op)?;
        crate::sync_checkpoint_import::validate_record_time(t.deleted_at.0, t.deleted_at.0)?;
        if let Some(context) = &t.context {
            validate_value(context, t.entity_kind)?;
        }
        if !tombstones.insert((
            sync::kind_key(t.entity_kind),
            t.sync_id.as_str(),
            t.generation.0,
        )) || learning.identities.iter().any(|i| {
            i.entity.entity_kind == t.entity_kind
                && i.entity.sync_id == t.sync_id
                && i.entity.generation <= t.generation
        }) {
            return Err(invalid("Invalid committed sync tombstone"));
        }
    }
    let known = |kind, id: &str| {
        identities.contains(&(sync::kind_key(kind), id))
            || tombstones
                .iter()
                .any(|(k, i, _)| *k == sync::kind_key(kind) && *i == id)
    };
    let mut history = HashSet::new();
    let mut ratings = HashMap::new();
    let mut local_operations = HashSet::new();
    for h in &learning.history {
        crate::snapshot_validation::operation(&h.local_operation)?;
        h.record.validate().map_err(sync::protocol_error)?;
        let (op, card) = match &h.record {
            SnapshotRecord::Rating(r) => {
                ratings.insert(r.op_id.as_str(), r.card_sync_id.as_str());
                crate::sync_checkpoint_import::local_card(&r.rating.before_state)?;
                crate::sync_checkpoint_import::local_scheduled(&r.rating.result)?;
                if lexique_core::scheduling::learning_day_for(
                    r.rating.reviewed_at.0,
                    &r.rating.timezone,
                )
                .map_err(StorageError::Invalid)?
                    != r.rating.learning_day
                {
                    return Err(invalid("Invalid committed rating learning day"));
                }
                (&r.op_id, &r.card_sync_id)
            }
            SnapshotRecord::Undo(u) => {
                crate::sync_checkpoint_import::local_card(&u.undo.restored_state)?;
                (&u.op_id, &u.card_sync_id)
            }
            _ => {
                return Err(invalid(
                    "Committed review history requires a rating or undo",
                ));
            }
        };
        crate::grammar::validate_operation(op)?;
        if !history.insert(op.as_str())
            || !local_operations.insert(h.local_operation.as_str())
            || !known(EntityKind::Card, card)
        {
            return Err(invalid("Invalid committed review history identity"));
        }
    }
    for h in &learning.history {
        if let SnapshotRecord::Undo(u) = &h.record
            && ratings.get(u.undo.rating_op_id.as_str()) != Some(&u.card_sync_id.as_str())
        {
            return Err(invalid(
                "Committed undo references a missing or different card rating",
            ));
        }
    }
    let mut conflicts = HashSet::new();
    for c in &learning.conflicts {
        if let Some(op) = &c.resolved_by_op {
            crate::grammar::validate_operation(op)?;
        }
        let c = &c.conflict;
        SnapshotRecord::Conflict(c.clone())
            .validate()
            .map_err(sync::protocol_error)?;
        crate::grammar::validate_operation(&c.conflict_id)?;
        for branch in [&c.branch_a, &c.branch_b] {
            if branch.op_ids.is_empty() {
                return Err(invalid("Committed conflict branch is empty"));
            }
            for op in &branch.op_ids {
                crate::grammar::validate_operation(op)?;
            }
            validate_value(&branch.value, c.entity.entity_kind)?;
        }
        if let Some(base) = &c.base {
            validate_value(base, c.entity.entity_kind)?;
        }
        if !conflicts.insert(&c.conflict_id) || !known(c.entity.entity_kind, &c.entity.sync_id) {
            return Err(invalid("Invalid committed conflict identity"));
        }
    }
    let mut aliases = HashSet::new();
    for a in &learning.aliases {
        SnapshotRecord::IdentityAlias(a.clone())
            .validate()
            .map_err(sync::protocol_error)?;
        sync::sql_counter(a.generation.0)?;
        if !aliases.insert((sync::kind_key(a.entity_kind), &a.alias_sync_id))
            || !known(a.entity_kind, &a.canonical_sync_id)
        {
            return Err(invalid("Invalid committed identity alias"));
        }
    }
    let mut usage = HashSet::new();
    for u in &learning.retained_usage {
        crate::grammar::validate_operation(&u.usage_id)?;
        crate::grammar::validate_operation(&u.source_op_id)?;
        crate::sync_checkpoint_import::validate_record_time(u.reviewed_at.0, u.reviewed_at.0)?;
        lexique_core::scheduling::validate_learning_day(&u.learning_day)
            .map_err(StorageError::Invalid)?;
        if !usage.insert(&u.usage_id) {
            return Err(invalid("Duplicate committed retained usage"));
        }
        sync::sql_counter(u.new_cards.0)?;
        sync::sql_counter(u.review_cards.0)?;
    }
    Ok(())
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

fn validate_value(value: &wire::ConflictValue, kind: EntityKind) -> Result<(), StorageError> {
    if value.entity_kind() != kind {
        return Err(invalid("Committed conflict value kind mismatch"));
    }
    match value {
        wire::ConflictValue::Vocabulary(v) => {
            crate::sync_checkpoint_import::validate_vocabulary(v)?;
        }
        wire::ConflictValue::Grammar(v) => {
            crate::grammar::validate_title(&v.title)?;
            if v.body.chars().count() > 20_000 {
                return Err(invalid("Committed conflict grammar body is too long"));
            }
            crate::sync_checkpoint_import::validate_record_time(v.created_at.0, v.updated_at.0)?;
        }
        wire::ConflictValue::GrammarCard(v) => {
            crate::grammar::validate_grammar_card_request(&crate::GrammarCardRequest {
                operation: "backup-conflict".into(),
                id: 1,
                revision: 1,
                question: v.question.clone(),
                answer: v.answer.clone(),
            })?;
        }
        wire::ConflictValue::CardProgress(v) => {
            crate::sync_checkpoint_import::local_card(v)?;
        }
        wire::ConflictValue::Category(v) => {
            crate::grammar::validate_title(&v.name)?;
            if crate::categories::category_name_key(&v.name) != v.name_key {
                return Err(invalid("Committed conflict category key mismatch"));
            }
        }
        wire::ConflictValue::Deleted(_) => {}
    }
    Ok(())
}
