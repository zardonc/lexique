use super::*;

pub(super) fn load(
    db: &Connection,
    op: &OplogRecord,
) -> Result<wire::merge::ApplyFacts, StorageError> {
    let e = op
        .entity
        .as_ref()
        .ok_or_else(|| invalid("Operation requires an entity"))?;
    let mut facts = wire::merge::ApplyFacts {
        local: sync_engine::sync_local_id(db, e.entity_kind, &e.sync_id)?,
        ..Default::default()
    };
    match &op.operation {
        Operation::VocabUpsert(c) => {
            facts.same = crate::find(db, &crate::normalize_headword(&c.headword))?.map(|r| r.id);
        }
        Operation::CategoryCreate(c) | Operation::CategoryRename(c) => {
            facts.same = db
                .query_row(
                    "SELECT id FROM learning_categories WHERE name_key=?1",
                    [&c.name_key],
                    |r| r.get(0),
                )
                .optional()?;
        }
        Operation::CategorySetMembership(c) => {
            let kind = record_kind(c.record_kind);
            facts.record = sync_engine::sync_local_id(db, kind, &c.record_sync_id)?;
            facts.category =
                sync_engine::sync_local_id(db, EntityKind::Category, &c.category_sync_id)?;
            facts.record_deleted = deleted_reference(db, kind, &c.record_sync_id)?;
            facts.category_deleted =
                deleted_reference(db, EntityKind::Category, &c.category_sync_id)?;
        }
        Operation::CardEnsure(c) => {
            let kind = record_kind(c.record_kind);
            facts.record = sync_engine::sync_local_id(db, kind, &c.record_sync_id)?;
            if let Some(owner) = facts.record {
                facts.same = db
                    .query_row(
                        "SELECT id FROM review_cards WHERE vocabulary_id=?1 AND kind=?2",
                        params![owner, card_key(c.card_kind)],
                        |r| r.get(0),
                    )
                    .optional()?;
            } else {
                let owner = sync_engine::canonical_sync_id(db, kind, &c.record_sync_id)?;
                facts.owner_deletion = db.query_row("SELECT deleted_by_op,deleted_at FROM sync_tombstones WHERE entity_kind=?1 AND sync_id=?2 ORDER BY generation DESC LIMIT 1", params![sync::kind_key(kind),owner], |r| Ok((r.get(0)?,r.get(1)?))).optional()?;
            }
        }
        Operation::GrammarUpsertCard(c) => {
            facts.card = sync_engine::sync_local_id(db, EntityKind::Card, &c.card_sync_id)?;
            if let Some(card) = facts.card {
                facts.card_owner = Some(db.query_row(
                    "SELECT vocabulary_id FROM review_cards WHERE id=?1",
                    [card],
                    |r| r.get(0),
                )?);
            }
        }
        Operation::CardRate(_) => {
            if let Some(id) = facts.local {
                facts.progress = Some(crate::sync_history::card_state(
                    &crate::review_progress(db, id)?.card,
                )?);
            }
        }
        Operation::CardUndo(_) => {
            facts.rating_ids = sync_engine::sync_card_history(db, &e.sync_id)?
                .into_iter()
                .filter_map(|r| match r {
                    SnapshotRecord::Rating(r) => Some(r.op_id),
                    _ => None,
                })
                .collect();
        }
        _ => {}
    }
    Ok(facts)
}

fn record_kind(kind: wire::RecordKind) -> EntityKind {
    match kind {
        wire::RecordKind::Grammar => EntityKind::Grammar,
        wire::RecordKind::Vocabulary => EntityKind::Vocabulary,
    }
}

pub(super) fn card_key(kind: wire::CardKind) -> &'static str {
    match kind {
        wire::CardKind::Grammar => "grammar",
        wire::CardKind::Recognition => "recognition",
        wire::CardKind::Listening => "listening",
    }
}

pub(super) fn history_context(
    db: &Connection,
    head: &str,
) -> Result<wire::merge::MergeContext, StorageError> {
    let mut context = wire::merge::MergeContext::default();
    let mut pending = vec![head.to_owned()];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let history: Option<String> = db
            .query_row(
                "SELECT record_json FROM sync_review_history WHERE op_id=?1",
                [&id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(json) = history {
            let row = serde_json::from_str::<SnapshotRecord>(&json)?;
            pending.extend(wire::merge::history_parent(&row));
            context.history.insert(id, row);
            continue;
        }
        let json = db.query_row("SELECT record_json FROM sync_operation_records WHERE op_id=?1 AND record_json IS NOT NULL UNION ALL SELECT payload_json FROM sync_outbox WHERE op_id=?1 LIMIT 1", [&id], |r| r.get::<_, Option<String>>(0)).optional()?.flatten();
        if let Some(json) = json {
            let op =
                wire::decode_json::<OplogRecord>(json.as_bytes()).map_err(sync::protocol_error)?;
            pending.extend(wire::merge::history_operation_parent(&op));
            context.operations.insert(id, op);
        } else {
            let baseline = db
                .query_row(
                    "SELECT history_json FROM sync_operation_records WHERE op_id=?1",
                    [&id],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten();
            if let Some(json) = baseline {
                context
                    .baseline_history
                    .insert(id, serde_json::from_str(&json)?);
            }
        }
    }
    Ok(context)
}
