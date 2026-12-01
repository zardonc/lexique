use crate::{StorageError, sync, sync_engine};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord, SnapshotRecord};

fn invalid(message: &str) -> StorageError {
    StorageError::Invalid(message.into())
}

pub(crate) fn is_deleted(db: &Connection, e: &EntityIdentity) -> Result<bool, StorageError> {
    let id = sync_engine::canonical_sync_id(db, e.entity_kind, &e.sync_id)?;
    Ok(db
        .prepare(
            "SELECT 1 FROM sync_tombstones WHERE entity_kind=?1 AND sync_id=?2 AND generation>=?3",
        )?
        .exists(params![
            sync::kind_key(e.entity_kind),
            id,
            sync::sql_counter(e.generation.0)?
        ])?)
}

fn identity(db: &Connection, id: i64, e: &EntityIdentity, op: &str) -> Result<(), StorageError> {
    let canonical = sync_engine::canonical_sync_id(db, e.entity_kind, &e.sync_id)?;
    db.execute("UPDATE sync_entity_identities SET sync_id=?1,generation=?2,parent_op_id=?3 WHERE entity_kind=?4 AND local_id=?5",params![canonical,sync::sql_counter(e.generation.0)?,op,sync::kind_key(e.entity_kind),id])?;
    Ok(())
}

pub(crate) fn progress(
    db: &Connection,
    id: i64,
    state: &wire::CardState,
) -> Result<(), StorageError> {
    let card = crate::sync_checkpoint_import::local_card(state)?;
    db.execute("INSERT INTO review_progress(card_id,revision,state) VALUES(?1,1,?2) ON CONFLICT(card_id) DO UPDATE SET revision=revision+1,state=excluded.state",params![id,serde_json::to_string(&card)?])?;
    Ok(())
}

pub(crate) fn setting(db: &Connection, c: &wire::SetScheduling) -> Result<(), StorageError> {
    let current: (i64, i64, String) = db.query_row(
        "SELECT hlc_ms,hlc_counter,replica_id FROM sync_settings_clock WHERE setting_key=?1",
        [c.setting.key()],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let incoming = (
        sync::sql_counter(c.clock.hlc_ms.0)?,
        sync::sql_counter(c.clock.hlc_counter.0)?,
        c.clock.replica_id.clone(),
    );
    if incoming > current {
        crate::sync_checkpoint_import::install_setting(db, c)?;
    }
    Ok(())
}

pub(crate) fn receive_history(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let e = op.entity.as_ref().unwrap();
    let card = sync_engine::canonical_sync_id(db, EntityKind::Card, &e.sync_id)?;
    let row = match &op.operation {
        Operation::CardRate(r) => {
            if lexique_core::scheduling::learning_day_for(r.reviewed_at.0, &r.timezone)
                .map_err(StorageError::Invalid)?
                != r.learning_day
            {
                return Err(invalid(
                    "Rating learning day differs from original timezone",
                ));
            }
            crate::sync_checkpoint_import::local_card(&r.before_state)?;
            crate::sync_checkpoint_import::local_scheduled(&r.result)?;
            SnapshotRecord::Rating(wire::SnapshotRating {
                op_id: op.op_id.clone(),
                replica_id: op.replica_id.clone(),
                seq: op.seq,
                card_sync_id: card,
                parent_op_id: e.parent_op_id.clone(),
                active: true,
                rating: r.clone(),
            })
        }
        Operation::CardUndo(u) => {
            crate::sync_checkpoint_import::local_card(&u.restored_state)?;
            SnapshotRecord::Undo(wire::SnapshotUndo {
                op_id: op.op_id.clone(),
                replica_id: op.replica_id.clone(),
                seq: op.seq,
                card_sync_id: card,
                parent_op_id: e.parent_op_id.clone(),
                active: true,
                undo: u.clone(),
            })
        }
        _ => return Ok(()),
    };
    crate::sync_history::store(db, &op.op_id, &row)
}

pub(crate) fn set_history_active(
    db: &Connection,
    id: &str,
    active: bool,
) -> Result<(), StorageError> {
    let json: Option<String> = db
        .query_row(
            "SELECT record_json FROM sync_review_history WHERE op_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(json) = json else {
        return Ok(());
    };
    let mut row: SnapshotRecord = serde_json::from_str(&json)?;
    match &mut row {
        SnapshotRecord::Rating(r) => r.active = active,
        SnapshotRecord::Undo(r) => r.active = active,
        _ => return Err(invalid("Invalid review history")),
    }
    db.execute(
        "UPDATE sync_review_history SET record_json=?1 WHERE op_id=?2",
        params![serde_json::to_string(&row)?, id],
    )?;
    Ok(())
}

pub(crate) fn project_history(db: &Connection, card: &str) -> Result<(), StorageError> {
    let Some(id) = sync_engine::sync_local_id(db, EntityKind::Card, card)? else {
        return Ok(());
    };
    let rows = sync_engine::sync_card_history(db, card)?;
    let undos: std::collections::HashMap<_, _> = rows
        .iter()
        .filter_map(|r| match r {
            SnapshotRecord::Undo(u) if u.active => {
                Some((u.undo.rating_op_id.clone(), u.op_id.clone()))
            }
            _ => None,
        })
        .collect();
    for id in undos.keys() {
        set_history_active(db, id, false)?;
    }
    for row in &rows {
        let SnapshotRecord::Rating(r) = row else {
            continue;
        };
        let local: String = db.query_row(
            "SELECT local_operation FROM sync_review_history WHERE op_id=?1",
            [&r.op_id],
            |r| r.get(0),
        )?;
        let undone = if let Some(undo) = undos.get(&r.op_id) {
            Some(undo.clone())
        } else if !r.active {
            Some(format!("sync-inactive:{}", r.op_id))
        } else {
            None
        };
        let request = crate::RatingRequest {
            operation: local.clone(),
            card_id: id,
            expected_revision: 0,
            rating: sync::convert(&r.rating.rating)?,
            now: r.rating.reviewed_at.0,
            timezone: r.rating.timezone.clone(),
        };
        let result = crate::sync_checkpoint_import::local_scheduled(&r.rating.result)?;
        let quota = if r.rating.quota == wire::Quota::New {
            "new"
        } else {
            "review"
        };
        db.execute("INSERT INTO review_ratings(operation,card_id,request,before_state,result,reviewed_at,learning_day,quota,undo_operation) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(operation) DO UPDATE SET card_id=excluded.card_id,undo_operation=excluded.undo_operation",params![local,id,serde_json::to_string(&request)?,serde_json::to_string(&crate::sync_checkpoint_import::local_card(&r.rating.before_state)?)?,serde_json::to_string(&result)?,r.rating.reviewed_at.0,r.rating.learning_day,quota,undone])?;
    }
    Ok(())
}

pub(crate) fn activate_ancestors(db: &Connection, head: &str) -> Result<(), StorageError> {
    let mut next = Some(head.to_owned());
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = next {
        if !seen.insert(id.clone()) {
            return Err(invalid("Review history ancestry cycle"));
        }
        set_history_active(db, &id, true)?;
        let json: Option<String> = db
            .query_row(
                "SELECT record_json FROM sync_review_history WHERE op_id=?1",
                [&id],
                |r| r.get(0),
            )
            .optional()?;
        next = if let Some(json) = json {
            match serde_json::from_str::<SnapshotRecord>(&json)? {
                SnapshotRecord::Rating(r) => r.parent_op_id,
                SnapshotRecord::Undo(r) => r.parent_op_id,
                _ => None,
            }
        } else {
            let json = db
                .query_row(
                    "SELECT record_json FROM sync_operation_records WHERE op_id=?1 AND record_json IS NOT NULL UNION ALL SELECT payload_json FROM sync_outbox WHERE op_id=?1 LIMIT 1",
                    [&id],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten();
            if let Some(json) = json {
                let record: OplogRecord =
                    wire::decode_json(json.as_bytes()).map_err(sync::protocol_error)?;
                match record.operation {
                    Operation::ConflictResolve(r) => r.selected_branch,
                    _ => record.entity.and_then(|e| e.parent_op_id),
                }
            } else {
                let baseline: Option<String> = db
                    .query_row(
                        "SELECT history_json FROM sync_operation_records WHERE op_id=?1",
                        [&id],
                        |r| r.get(0),
                    )
                    .optional()?
                    .flatten();
                if let Some(baseline) = baseline {
                    for ancestor in serde_json::from_str::<Vec<String>>(&baseline)? {
                        set_history_active(db, &ancestor, true)?;
                    }
                }
                None
            }
        };
    }
    Ok(())
}

pub(crate) fn apply(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let e = op.entity.as_ref().unwrap();
    let local = sync_engine::sync_local_id(db, e.entity_kind, &e.sync_id)?;
    match &op.operation {
        Operation::VocabUpsert(c) => {
            let stored = crate::sync_checkpoint_import::validate_vocabulary(c)?;
            let headword = crate::normalize_headword(&c.headword);
            let same = crate::find(db, &headword)?.map(|r| r.id);
            if local.is_none() && same.is_some() {
                let id = same.unwrap();
                let existing = sync::sync_identity(db, EntityKind::Vocabulary, id)?;
                let current = sync::vocabulary_content(&crate::get(db, id)?)?;
                let canonical = merge_identity(db, id, e)?;
                let target = EntityIdentity {
                    sync_id: canonical,
                    ..existing.clone()
                };
                crate::sync_engine::create_conflict(
                    db,
                    &target,
                    wire::ConflictKind::HeadwordMerge,
                    None,
                    wire::ConflictBranch {
                        op_ids: vec![
                            existing
                                .parent_op_id
                                .unwrap_or_else(|| format!("baseline-{}", existing.sync_id)),
                        ],
                        value: wire::ConflictValue::Vocabulary(current),
                    },
                    wire::ConflictBranch {
                        op_ids: vec![op.op_id.clone()],
                        value: wire::ConflictValue::Vocabulary(c.clone()),
                    },
                )?;
                return Ok(());
            }
            let snapshot = serde_json::to_string(&stored)?;
            let source = c
                .example_source
                .as_ref()
                .map(|r| sync::convert::<crate::Reference>(r))
                .transpose()?
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
            let examples =
                serde_json::to_string(&sync::convert::<Vec<crate::Example>>(&c.more_examples)?)?;
            let id = if let Some(id) = local {
                if same.is_some_and(|other| other != id) {
                    return Err(invalid("Headword edit collides with another record"));
                }
                db.execute("UPDATE vocabulary SET headword=?1,snapshot=?2,notes=?3,example_fr=?4,example_zh=?5,example_source=?6,example_sense=?7,more_examples=?8,updated_at=?9,revision=revision+1 WHERE id=?10",params![headword,snapshot,c.notes,c.example_fr,c.example_zh,source,c.example_sense,examples,c.updated_at.0,id])?;
                id
            } else {
                db.execute("INSERT INTO vocabulary(headword,snapshot,notes,example_fr,example_zh,example_source,example_sense,more_examples,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![headword,snapshot,c.notes,c.example_fr,c.example_zh,source,c.example_sense,examples,c.created_at.0,c.updated_at.0])?;
                db.last_insert_rowid()
            };
            identity(db, id, e, &op.op_id)?;
        }
        Operation::VocabSetPaused(c) | Operation::GrammarSetPaused(c) => {
            let id = local.ok_or_else(|| invalid("Missing paused record"))?;
            if c.paused {
                db.execute(
                    "INSERT INTO review_paused(vocabulary_id) VALUES(?1) ON CONFLICT DO NOTHING",
                    [id],
                )?;
            } else {
                db.execute("DELETE FROM review_paused WHERE vocabulary_id=?1", [id])?;
            }
            identity(db, id, e, &op.op_id)?;
        }
        Operation::CategoryCreate(c) | Operation::CategoryRename(c) => {
            crate::grammar::validate_title(&c.name)?;
            if crate::categories::category_name_key(&c.name) != c.name_key {
                return Err(invalid("Category name and normalization disagree"));
            }
            let same: Option<i64> = db
                .query_row(
                    "SELECT id FROM learning_categories WHERE name_key=?1",
                    [&c.name_key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = local {
                if same.is_some_and(|other| other != id) {
                    return Err(invalid("Category rename collides with another category"));
                }
                db.execute(
                    "UPDATE learning_categories SET name=?1,name_key=?2 WHERE id=?3",
                    params![c.name, c.name_key, id],
                )?;
                identity(db, id, e, &op.op_id)?;
            } else if let Some(id) = same {
                merge_identity(db, id, e)?;
            } else {
                db.execute(
                    "INSERT INTO learning_categories(name,name_key) VALUES(?1,?2)",
                    params![c.name, c.name_key],
                )?;
                identity(db, db.last_insert_rowid(), e, &op.op_id)?;
            }
        }
        Operation::CategorySetMembership(c) => {
            let kind = if c.record_kind == wire::RecordKind::Grammar {
                EntityKind::Grammar
            } else {
                EntityKind::Vocabulary
            };
            let record = sync_engine::sync_local_id(db, kind, &c.record_sync_id)?;
            let category =
                sync_engine::sync_local_id(db, EntityKind::Category, &c.category_sync_id)?;
            if let (Some(record), Some(category)) = (record, category) {
                if c.present {
                    db.execute("INSERT INTO record_categories(record_id,category_id) VALUES(?1,?2) ON CONFLICT DO NOTHING",params![record,category])?;
                } else {
                    db.execute(
                        "DELETE FROM record_categories WHERE record_id=?1 AND category_id=?2",
                        params![record, category],
                    )?;
                }
            } else if !deleted_reference(db, kind, &c.record_sync_id)?
                && !deleted_reference(db, EntityKind::Category, &c.category_sync_id)?
            {
                return Err(invalid("Membership references a missing entity"));
            }
        }
        Operation::CategoryDelete(c) => {
            tombstone(db, e, &op.op_id, c.deleted_at.0)?;
            if let Some(id) = local {
                db.execute("DELETE FROM learning_categories WHERE id=?1", [id])?;
            }
            db.execute("UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE entity_kind='category' AND entity_sync_id=?2",params![op.op_id,sync_engine::canonical_sync_id(db,EntityKind::Category,&e.sync_id)?])?;
        }
        Operation::VocabDelete(c) | Operation::GrammarDelete(c) => {
            for usage in &c.retained_review_usage {
                crate::sync_history::store_usage(db, usage)?;
            }
            for operation in &c.deleted_grammar_operations {
                crate::grammar::validate_operation(operation)?;
                db.execute("INSERT INTO deleted_grammar_operations(operation) VALUES(?1) ON CONFLICT DO NOTHING",[operation])?;
            }
            tombstone(db, e, &op.op_id, c.deleted_at.0)?;
            if let Some(id) = local {
                let cards = crate::review_cards(db, id)?;
                for card in &cards {
                    let identity = sync::sync_identity(db, EntityKind::Card, card.id)?;
                    for row in sync_engine::sync_card_history(db, &identity.sync_id)? {
                        if let SnapshotRecord::Rating(r) = row {
                            if r.active {
                                let request = crate::RatingRequest {
                                    operation: r.op_id.clone(),
                                    card_id: card.id,
                                    expected_revision: 0,
                                    rating: sync::convert(&r.rating.rating)?,
                                    now: r.rating.reviewed_at.0,
                                    timezone: r.rating.timezone.clone(),
                                };
                                let quota = if r.rating.quota == wire::Quota::New {
                                    "new"
                                } else {
                                    "review"
                                };
                                let (new, review) = crate::review::rating_usage(
                                    quota,
                                    &serde_json::to_string(
                                        &crate::sync_checkpoint_import::local_card(
                                            &r.rating.before_state,
                                        )?,
                                    )?,
                                    &serde_json::to_string(&request)?,
                                    &r.rating.learning_day,
                                )?;
                                crate::sync_history::store_usage(
                                    db,
                                    &wire::RetainedReviewUsage {
                                        usage_id: format!("usage-{}", r.op_id),
                                        source_op_id: r.op_id,
                                        learning_day: r.rating.learning_day,
                                        reviewed_at: r.rating.reviewed_at,
                                        new_cards: wire::Counter(new as u64),
                                        review_cards: wire::Counter(review as u64),
                                    },
                                )?;
                            }
                        }
                    }
                    tombstone(db, &identity, &op.op_id, c.deleted_at.0)?;
                }
                crate::review::delete_grammar_learning(db, id)?;
                db.execute("INSERT INTO deleted_grammar_operations SELECT operation FROM save_operations WHERE record_id=?1 ON CONFLICT DO NOTHING",[id])?;
                db.execute("DELETE FROM save_operations WHERE record_id=?1", [id])?;
                db.execute("DELETE FROM vocabulary WHERE id=?1", [id])?;
            }
            project_usage(db)?;
        }
        Operation::CardEnsure(c) => {
            let kind = if c.record_kind == wire::RecordKind::Grammar {
                EntityKind::Grammar
            } else {
                EntityKind::Vocabulary
            };
            let id = sync_engine::sync_local_id(db, kind, &c.record_sync_id)?
                .ok_or_else(|| invalid("Card references a missing record"))?;
            let key = match c.card_kind {
                wire::CardKind::Grammar => "grammar",
                wire::CardKind::Recognition => "recognition",
                wire::CardKind::Listening => "listening",
            };
            let existing: Option<i64> = db
                .query_row(
                    "SELECT id FROM review_cards WHERE vocabulary_id=?1 AND kind=?2",
                    params![id, key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(existing) = existing {
                merge_identity(db, existing, e)?;
            } else {
                db.execute(
                    "INSERT INTO review_cards(vocabulary_id,kind) VALUES(?1,?2)",
                    params![id, key],
                )?;
                identity(db, db.last_insert_rowid(), e, &op.op_id)?;
            }
        }
        Operation::GrammarUpsertCard(c) => {
            let id = local.ok_or_else(|| invalid("Missing grammar note"))?;
            let card = sync_engine::sync_local_id(db, EntityKind::Card, &c.card_sync_id)?
                .ok_or_else(|| invalid("Missing grammar card"))?;
            let owner: i64 = db.query_row(
                "SELECT vocabulary_id FROM review_cards WHERE id=?1",
                [card],
                |r| r.get(0),
            )?;
            if owner != id {
                return Err(invalid("Grammar card belongs to another note"));
            }
            crate::grammar::validate_grammar_card_request(&crate::GrammarCardRequest {
                operation: "remote-card".into(),
                id,
                revision: 1,
                question: c.question.clone(),
                answer: c.answer.clone(),
            })?;
            db.execute("INSERT INTO grammar_cards(card_id,question,answer) VALUES(?1,?2,?3) ON CONFLICT(card_id) DO UPDATE SET question=excluded.question,answer=excluded.answer",params![card,c.question,c.answer])?;
            identity(db, id, e, &op.op_id)?;
        }
        Operation::CardRate(c) => {
            let id = local.ok_or_else(|| invalid("Missing rated card"))?;
            let actual = crate::sync_history::card_state(&crate::review_progress(db, id)?.card)?;
            if actual != c.before_state {
                return Err(invalid("Rating does not descend from current card state"));
            }
            progress(db, id, &c.result.card)?;
            project_history(db, &e.sync_id)?;
            identity(db, id, e, &op.op_id)?;
        }
        Operation::CardUndo(c) => {
            let id = local.ok_or_else(|| invalid("Missing undone card"))?;
            let history = sync_engine::sync_card_history(db, &e.sync_id)?;
            if !history
                .iter()
                .any(|r| matches!(r,SnapshotRecord::Rating(r) if r.op_id==c.rating_op_id))
            {
                return Err(invalid("Undo references a missing rating"));
            }
            set_history_active(db, &c.rating_op_id, false)?;
            progress(db, id, &c.restored_state)?;
            project_history(db, &e.sync_id)?;
            identity(db, id, e, &op.op_id)?;
        }
        _ => return Err(invalid("Unsupported operation family")),
    }
    Ok(())
}

fn deleted_reference(db: &Connection, kind: EntityKind, id: &str) -> Result<bool, StorageError> {
    let id = sync_engine::canonical_sync_id(db, kind, id)?;
    Ok(db
        .prepare("SELECT 1 FROM sync_tombstones WHERE entity_kind=?1 AND sync_id=?2")?
        .exists(params![sync::kind_key(kind), id])?)
}

pub(crate) fn tombstone(
    db: &Connection,
    e: &EntityIdentity,
    op: &str,
    at: i64,
) -> Result<(), StorageError> {
    let id = sync_engine::canonical_sync_id(db, e.entity_kind, &e.sync_id)?;
    db.execute("INSERT INTO sync_tombstones(entity_kind,sync_id,generation,deleted_by_op,deleted_at) VALUES(?1,?2,?3,?4,?5) ON CONFLICT DO NOTHING",params![sync::kind_key(e.entity_kind),id,sync::sql_counter(e.generation.0)?,op,at])?;
    Ok(())
}

pub(crate) fn project_usage(db: &Connection) -> Result<(), StorageError> {
    let rows = db
        .prepare("SELECT record_json FROM sync_retained_usage ORDER BY usage_id")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    db.execute("DELETE FROM retained_review_usage", [])?;
    for row in rows {
        let u: wire::RetainedReviewUsage = serde_json::from_str(&row)?;
        lexique_core::scheduling::validate_learning_day(&u.learning_day)
            .map_err(StorageError::Invalid)?;
        db.execute("INSERT INTO retained_review_usage(learning_day,reviewed_at,new_cards,review_cards) VALUES(?1,?2,?3,?4) ON CONFLICT(learning_day,reviewed_at) DO UPDATE SET new_cards=new_cards+excluded.new_cards,review_cards=review_cards+excluded.review_cards",params![u.learning_day,u.reviewed_at.0,sync::sql_counter(u.new_cards.0)?,sync::sql_counter(u.review_cards.0)?])?;
    }
    Ok(())
}

pub(crate) fn merge_identity(
    db: &Connection,
    local: i64,
    incoming: &EntityIdentity,
) -> Result<String, StorageError> {
    let existing = sync::sync_identity(db, incoming.entity_kind, local)?;
    let incoming_id = sync_engine::canonical_sync_id(db, incoming.entity_kind, &incoming.sync_id)?;
    let canonical = existing.sync_id.min(incoming_id.clone());
    for alias in [
        &incoming.sync_id,
        &incoming_id,
        &sync::sync_identity(db, incoming.entity_kind, local)?.sync_id,
    ] {
        if *alias != canonical {
            db.execute("UPDATE sync_identity_aliases SET canonical_sync_id=?1 WHERE entity_kind=?2 AND canonical_sync_id=?3",params![canonical,sync::kind_key(incoming.entity_kind),alias])?;
            db.execute("INSERT INTO sync_identity_aliases(entity_kind,alias_sync_id,canonical_sync_id,generation) VALUES(?1,?2,?3,?4) ON CONFLICT(entity_kind,alias_sync_id) DO UPDATE SET canonical_sync_id=excluded.canonical_sync_id",params![sync::kind_key(incoming.entity_kind),alias,canonical,sync::sql_counter(incoming.generation.0)?])?;
        }
    }
    db.execute(
        "UPDATE sync_entity_identities SET sync_id=?1 WHERE entity_kind=?2 AND local_id=?3",
        params![canonical, sync::kind_key(incoming.entity_kind), local],
    )?;
    db.execute("UPDATE sync_conflicts SET entity_sync_id=?1,entity_json=json_set(entity_json,'$.sync_id',?1) WHERE entity_kind=?2 AND entity_sync_id IN (SELECT alias_sync_id FROM sync_identity_aliases WHERE entity_kind=?2 AND canonical_sync_id=?1)",params![canonical,sync::kind_key(incoming.entity_kind)])?;
    Ok(canonical)
}
