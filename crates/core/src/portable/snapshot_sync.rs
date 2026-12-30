use super::sync_checkpoint_import::{invalid, kind_key, protocol_error, sql_counter};
use super::{LearningError as StorageError, LearningSnapshot};
use lexique_sync::{self as wire, EntityKind, ProtocolRecord, SnapshotRecord};
use std::collections::{HashMap, HashSet};
pub fn validate(snapshot: &LearningSnapshot) -> Result<(), StorageError> {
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
        identity.entity.validate().map_err(protocol_error)?;
        sql_counter(identity.entity.generation.0)?;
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
            || !locals.insert((kind_key(kind), identity.local_id))
            || !identities.insert((kind_key(kind), identity.entity.sync_id.as_str()))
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
            .map_err(protocol_error)?;
        sql_counter(t.generation.0)?;
        super::grammar::validate_operation(&t.deleted_by_op)?;
        super::sync_checkpoint_import::validate_record_time(t.deleted_at.0, t.deleted_at.0)?;
        if let Some(context) = &t.context {
            validate_value(context, t.entity_kind)?;
        }
        if !tombstones.insert((kind_key(t.entity_kind), t.sync_id.as_str(), t.generation.0))
            || learning.identities.iter().any(|i| {
                i.entity.entity_kind == t.entity_kind
                    && i.entity.sync_id == t.sync_id
                    && i.entity.generation <= t.generation
            })
        {
            return Err(invalid("Invalid committed sync tombstone"));
        }
    }
    let known = |kind, id: &str| {
        identities.contains(&(kind_key(kind), id))
            || tombstones
                .iter()
                .any(|(k, i, _)| *k == kind_key(kind) && *i == id)
    };
    let mut aliases = HashMap::new();
    for a in &learning.aliases {
        SnapshotRecord::IdentityAlias(a.clone())
            .validate()
            .map_err(protocol_error)?;
        sql_counter(a.generation.0)?;
        if aliases
            .insert(
                (kind_key(a.entity_kind), a.alias_sync_id.as_str()),
                a.canonical_sync_id.as_str(),
            )
            .is_some()
            || !known(a.entity_kind, &a.canonical_sync_id)
        {
            return Err(invalid("Invalid committed identity alias"));
        }
    }
    let known = |kind, id: &str| known(kind, id) || aliases.contains_key(&(kind_key(kind), id));
    let canonical_card = |id| {
        aliases
            .get(&(kind_key(EntityKind::Card), id))
            .copied()
            .unwrap_or(id)
    };
    let mut history = HashSet::new();
    let mut ratings = HashMap::new();
    let mut local_operations = HashSet::new();
    for h in &learning.history {
        super::snapshot_validation::operation(&h.local_operation)?;
        h.record.validate().map_err(protocol_error)?;
        let (op, card) = match &h.record {
            SnapshotRecord::Rating(r) => {
                ratings.insert(r.op_id.as_str(), canonical_card(r.card_sync_id.as_str()));
                super::sync_checkpoint_import::local_card(&r.rating.before_state)?;
                super::sync_checkpoint_import::local_scheduled(&r.rating.result)?;
                if crate::scheduling::learning_day_for(r.rating.reviewed_at.0, &r.rating.timezone)
                    .map_err(StorageError::Invalid)?
                    != r.rating.learning_day
                {
                    return Err(invalid("Invalid committed rating learning day"));
                }
                (&r.op_id, &r.card_sync_id)
            }
            SnapshotRecord::Undo(u) => {
                super::sync_checkpoint_import::local_card(&u.undo.restored_state)?;
                (&u.op_id, &u.card_sync_id)
            }
            _ => {
                return Err(invalid(
                    "Committed review history requires a rating or undo",
                ));
            }
        };
        super::grammar::validate_operation(op)?;
        if !history.insert(op.as_str())
            || !local_operations.insert(h.local_operation.as_str())
            || !known(EntityKind::Card, card)
        {
            return Err(invalid("Invalid committed review history identity"));
        }
    }
    for h in &learning.history {
        if let SnapshotRecord::Undo(u) = &h.record
            && ratings.get(u.undo.rating_op_id.as_str())
                != Some(&canonical_card(u.card_sync_id.as_str()))
        {
            return Err(invalid(
                "Committed undo references a missing or different card rating",
            ));
        }
    }
    let mut conflicts = HashSet::new();
    for c in &learning.conflicts {
        if let Some(op) = &c.resolved_by_op {
            super::grammar::validate_operation(op)?;
        }
        let c = &c.conflict;
        validate_conflict(c)?;
        if !conflicts.insert(&c.conflict_id) || !known(c.entity.entity_kind, &c.entity.sync_id) {
            return Err(invalid("Invalid committed conflict identity"));
        }
    }
    let mut usage = HashSet::new();
    for u in &learning.retained_usage {
        super::grammar::validate_operation(&u.usage_id)?;
        super::grammar::validate_operation(&u.source_op_id)?;
        super::sync_checkpoint_import::validate_record_time(u.reviewed_at.0, u.reviewed_at.0)?;
        crate::scheduling::validate_learning_day(&u.learning_day).map_err(StorageError::Invalid)?;
        if !usage.insert(&u.usage_id) {
            return Err(invalid("Duplicate committed retained usage"));
        }
        sql_counter(u.new_cards.0)?;
        sql_counter(u.review_cards.0)?;
    }
    Ok(())
}

pub fn validate_conflict(c: &wire::SnapshotConflict) -> Result<(), StorageError> {
    c.validate().map_err(protocol_error)?;
    super::grammar::validate_operation(&c.conflict_id)?;
    for branch in [&c.branch_a, &c.branch_b] {
        for op in &branch.op_ids {
            super::grammar::validate_operation(op)?;
        }
        validate_value(&branch.value, c.entity.entity_kind)?;
    }
    if let Some(base) = &c.base {
        validate_value(base, c.entity.entity_kind)?;
    }
    Ok(())
}

pub(crate) fn validate_value(
    value: &wire::ConflictValue,
    kind: EntityKind,
) -> Result<(), StorageError> {
    if value.entity_kind() != kind {
        return Err(invalid("Committed conflict value kind mismatch"));
    }
    match value {
        wire::ConflictValue::Vocabulary(v) => {
            super::sync_checkpoint_import::validate_vocabulary(v)?;
        }
        wire::ConflictValue::Grammar(v) => {
            super::grammar::validate_title(&v.title)?;
            if v.body.chars().count() > 20_000 {
                return Err(invalid("Committed conflict grammar body is too long"));
            }
            super::sync_checkpoint_import::validate_record_time(v.created_at.0, v.updated_at.0)?;
        }
        wire::ConflictValue::GrammarCard(v) => {
            super::grammar::validate_grammar_card_request(&super::GrammarCardRequest {
                operation: "backup-conflict".into(),
                id: 1,
                revision: 1,
                question: v.question.clone(),
                answer: v.answer.clone(),
            })?;
        }
        wire::ConflictValue::CardProgress(v) => {
            super::sync_checkpoint_import::local_card(v)?;
        }
        wire::ConflictValue::Category(v) => {
            super::grammar::validate_title(&v.name)?;
            if super::categories::category_name_key(&v.name) != v.name_key {
                return Err(invalid("Committed conflict category key mismatch"));
            }
        }
        wire::ConflictValue::Deleted(_) => {}
    }
    Ok(())
}
