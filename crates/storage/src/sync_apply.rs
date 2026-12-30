use crate::sync::invalid;
use crate::{StorageError, sync, sync_engine};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use wire::merge::{ApplyPlan, RecordWrite};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord, SnapshotRecord};
mod input;

pub(crate) fn is_deleted(db: &Connection, e: &EntityIdentity) -> Result<bool, StorageError> {
    let id = sync_engine::canonical_sync_id(db, e.entity_kind, &e.sync_id)?;
    let generation: Option<i64> = db.query_row(
        "SELECT MAX(generation) FROM sync_tombstones WHERE entity_kind=?1 AND sync_id=?2",
        params![sync::kind_key(e.entity_kind), id],
        |r| r.get(0),
    )?;
    Ok(wire::merge::deletion_blocks(
        e.generation,
        generation.map(|g| wire::Counter(g as u64)),
    ))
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
    sync::sql_counter(c.clock.hlc_ms.0)?;
    sync::sql_counter(c.clock.hlc_counter.0)?;
    let current = wire::SettingsClock {
        hlc_ms: wire::Counter(current.0 as u64),
        hlc_counter: wire::Counter(current.1 as u64),
        replica_id: current.2,
    };
    if wire::merge::scheduling_wins(&c.clock, &current) {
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

pub(crate) use crate::sync_history::set_history_active;

pub(crate) fn project_history(db: &Connection, card: &str) -> Result<(), StorageError> {
    let Some(id) = sync_engine::sync_local_id(db, EntityKind::Card, card)? else {
        return Ok(());
    };
    let rows = sync_engine::sync_card_history(db, card)?;
    let projection = wire::merge::project_history(&rows);
    for id in projection.inactive_ratings {
        set_history_active(db, &id, false)?;
    }
    for projected in projection.ratings {
        let r = projected.rating;
        let local: String = db.query_row(
            "SELECT local_operation FROM sync_review_history WHERE op_id=?1",
            [&r.op_id],
            |r| r.get(0),
        )?;
        let undone = projected.undo_operation;
        let request = crate::RatingRequest {
            operation: local.clone(),
            card_id: id,
            expected_revision: 0,
            rating: sync::convert(&r.rating.rating)?,
            now: r.rating.reviewed_at.0,
            timezone: r.rating.timezone.clone(),
        };
        let result = crate::sync_checkpoint_import::local_scheduled(&r.rating.result)?;
        let quota = sync::local_review_quota(r.rating.quota);
        db.execute("INSERT INTO review_ratings(operation,card_id,request,before_state,result,reviewed_at,learning_day,quota,undo_operation) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(operation) DO UPDATE SET card_id=excluded.card_id,undo_operation=excluded.undo_operation",params![local,id,serde_json::to_string(&request)?,serde_json::to_string(&crate::sync_checkpoint_import::local_card(&r.rating.before_state)?)?,serde_json::to_string(&result)?,r.rating.reviewed_at.0,r.rating.learning_day,quota,undone])?;
    }
    Ok(())
}

pub(crate) fn activate_ancestors(db: &Connection, head: &str) -> Result<(), StorageError> {
    let context = input::history_context(db, head)?;
    for id in wire::merge::active_history(&context, head).map_err(invalid)? {
        set_history_active(db, &id, true)?;
    }
    Ok(())
}

pub(crate) fn apply(db: &Connection, op: &OplogRecord) -> Result<(), StorageError> {
    let e = op.entity.as_ref().unwrap();
    let facts = input::load(db, op)?;
    let plan = wire::merge::plan_operation(&op.operation, &facts).map_err(invalid)?;
    match (&op.operation, plan) {
        (Operation::VocabUpsert(c), ApplyPlan::Record(write)) => {
            let stored = crate::sync_checkpoint_import::validate_vocabulary(c)?;
            let headword = crate::normalize_headword(&c.headword);
            if let RecordWrite::Merge(id) = write {
                let existing = sync::sync_identity(db, EntityKind::Vocabulary, id)?;
                let current = sync::vocabulary_content(&crate::get(db, id)?)?;
                let canonical = merge_identity(db, id, e)?;
                let conflict = wire::merge::headword_conflict(&existing, &canonical, current, op)
                    .map_err(invalid)?;
                crate::sync_engine::conflict::persist_conflict(db, &conflict)?;
                return Ok(());
            }
            let snapshot = serde_json::to_string(&stored)?;
            let source = c
                .example_source
                .as_ref()
                .map(sync::convert::<crate::Reference>)
                .transpose()?
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
            let examples =
                serde_json::to_string(&sync::convert::<Vec<crate::Example>>(&c.more_examples)?)?;
            let id = match write {
                RecordWrite::Update(id) => {
                    db.execute("UPDATE vocabulary SET headword=?1,snapshot=?2,notes=?3,example_fr=?4,example_zh=?5,example_source=?6,example_sense=?7,more_examples=?8,updated_at=?9,revision=revision+1 WHERE id=?10",params![headword,snapshot,c.notes,c.example_fr,c.example_zh,source,c.example_sense,examples,c.updated_at.0,id])?;
                    id
                }
                RecordWrite::Insert => {
                    db.execute("INSERT INTO vocabulary(headword,snapshot,notes,example_fr,example_zh,example_source,example_sense,more_examples,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![headword,snapshot,c.notes,c.example_fr,c.example_zh,source,c.example_sense,examples,c.created_at.0,c.updated_at.0])?;
                    db.last_insert_rowid()
                }
                RecordWrite::Merge(_) => unreachable!("Merge was applied above"),
            };
            identity(db, id, e, &op.op_id)?;
        }
        (Operation::VocabSetPaused(c) | Operation::GrammarSetPaused(c), ApplyPlan::Paused(id)) => {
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
        (
            Operation::CategoryCreate(c) | Operation::CategoryRename(c),
            ApplyPlan::Category { write, merge },
        ) => {
            crate::grammar::validate_title(&c.name)?;
            if crate::categories::category_name_key(&c.name) != c.name_key {
                return Err(invalid("Category name and normalization disagree"));
            }
            match write {
                RecordWrite::Update(id) => {
                    if let Some(other) = merge {
                        merge_category(db, id, other)?;
                    }
                    db.execute(
                        "UPDATE learning_categories SET name=?1,name_key=?2 WHERE id=?3",
                        params![c.name, c.name_key, id],
                    )?;
                    identity(db, id, e, &op.op_id)?;
                }
                RecordWrite::Merge(id) => {
                    merge_identity(db, id, e)?;
                }
                RecordWrite::Insert => {
                    db.execute(
                        "INSERT INTO learning_categories(name,name_key) VALUES(?1,?2)",
                        params![c.name, c.name_key],
                    )?;
                    identity(db, db.last_insert_rowid(), e, &op.op_id)?;
                }
            }
        }
        (Operation::CategorySetMembership(c), ApplyPlan::Membership { record, category }) => {
            let changed = if c.present {
                db.execute("INSERT INTO record_categories(record_id,category_id) VALUES(?1,?2) ON CONFLICT DO NOTHING",params![record,category])?
            } else {
                db.execute(
                    "DELETE FROM record_categories WHERE record_id=?1 AND category_id=?2",
                    params![record, category],
                )?
            };
            if changed > 0 {
                db.execute("UPDATE vocabulary SET revision=revision+1,updated_at=MAX(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE id=?1", [record])?;
            }
        }
        (Operation::CategorySetMembership(_), ApplyPlan::Ignore) => {}
        (Operation::CategoryDelete(c), ApplyPlan::DeleteCategory(local)) => {
            tombstone(db, e, &op.op_id, c.deleted_at.0)?;
            if let Some(id) = local {
                db.execute("UPDATE vocabulary SET revision=revision+1,updated_at=MAX(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE id IN (SELECT record_id FROM record_categories WHERE category_id=?1)", [id])?;
                db.execute("DELETE FROM learning_categories WHERE id=?1", [id])?;
            }
            db.execute("UPDATE sync_conflicts SET status='resolved',resolved_by_op=?1 WHERE entity_kind='category' AND entity_sync_id=?2",params![op.op_id,sync_engine::canonical_sync_id(db,EntityKind::Category,&e.sync_id)?])?;
        }
        (
            Operation::VocabDelete(c) | Operation::GrammarDelete(c),
            ApplyPlan::DeleteRecord(local),
        ) => {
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
                    tombstone(db, &identity, &op.op_id, c.deleted_at.0)?;
                    for row in sync_engine::sync_card_history(db, &identity.sync_id)? {
                        if let SnapshotRecord::Rating(r) = row
                            && r.active
                        {
                            if !c
                                .retained_review_usage
                                .iter()
                                .any(|u| u.source_op_id == r.op_id)
                            {
                                sync_engine::deleted_rating_conflict(db, &identity, &r)?;
                            }
                            crate::sync_history::retain_rating(db, &r.op_id, &r.rating)?;
                            set_history_active(db, &r.op_id, false)?;
                        }
                    }
                }
                crate::review::delete_grammar_learning(db, id)?;
                db.execute("INSERT INTO deleted_grammar_operations SELECT operation FROM save_operations WHERE record_id=?1 ON CONFLICT DO NOTHING",[id])?;
                db.execute("DELETE FROM save_operations WHERE record_id=?1", [id])?;
                db.execute("DELETE FROM vocabulary WHERE id=?1", [id])?;
            }
            project_usage(db)?;
        }
        (Operation::CardEnsure(c), ApplyPlan::EnsureCard { owner, write }) => match write {
            RecordWrite::Merge(id) => {
                merge_identity(db, id, e)?;
            }
            RecordWrite::Insert => {
                db.execute(
                    "INSERT INTO review_cards(vocabulary_id,kind) VALUES(?1,?2)",
                    params![owner, input::card_key(c.card_kind)],
                )?;
                identity(db, db.last_insert_rowid(), e, &op.op_id)?;
            }
            RecordWrite::Update(_) => unreachable!("Card ensure retains existing identity"),
        },
        (Operation::CardEnsure(_), ApplyPlan::DeletedCard { operation, at }) => {
            tombstone(db, e, &operation, at)?;
        }
        (Operation::GrammarUpsertCard(c), ApplyPlan::GrammarCard { note: id, card }) => {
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
        (Operation::CardRate(c), ApplyPlan::Rate(id)) => {
            progress(db, id, &c.result.card)?;
            project_history(db, &e.sync_id)?;
            identity(db, id, e, &op.op_id)?;
        }
        (Operation::CardUndo(c), ApplyPlan::Undo(id)) => {
            set_history_active(db, &c.rating_op_id, false)?;
            progress(db, id, &c.restored_state)?;
            project_history(db, &e.sync_id)?;
            identity(db, id, e, &op.op_id)?;
        }
        _ => return Err(invalid("Unexpected core operation plan")),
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

fn merge_category(db: &Connection, retained: i64, removed: i64) -> Result<(), StorageError> {
    let other = sync::sync_identity(db, EntityKind::Category, removed)?;
    let mut scope = crate::review_scope(db)?;
    if let crate::ReviewScope::Vocabulary { category_ids, .. } = &mut scope
        && category_ids.contains(&removed)
    {
        for id in category_ids.iter_mut() {
            if *id == removed {
                *id = retained;
            }
        }
        category_ids.sort_unstable();
        category_ids.dedup();
        crate::review_scope::persist_review_scope(db, &scope)?;
    }
    db.execute("INSERT INTO record_categories(record_id,category_id) SELECT record_id,?1 FROM record_categories WHERE category_id=?2 ON CONFLICT DO NOTHING", params![retained,removed])?;
    db.execute("DELETE FROM learning_categories WHERE id=?1", [removed])?;
    merge_identity(db, retained, &other)?;
    Ok(())
}

pub(crate) fn merge_identity(
    db: &Connection,
    local: i64,
    incoming: &EntityIdentity,
) -> Result<String, StorageError> {
    let existing = sync::sync_identity(db, incoming.entity_kind, local)?;
    let incoming_id = sync_engine::canonical_sync_id(db, incoming.entity_kind, &incoming.sync_id)?;
    let plan = wire::merge::merge_identity(&existing, incoming, &incoming_id);
    let canonical = plan.canonical;
    for alias in &plan.aliases {
        db.execute("UPDATE sync_identity_aliases SET canonical_sync_id=?1 WHERE entity_kind=?2 AND canonical_sync_id=?3",params![canonical,sync::kind_key(incoming.entity_kind),alias])?;
        db.execute("INSERT INTO sync_identity_aliases(entity_kind,alias_sync_id,canonical_sync_id,generation) VALUES(?1,?2,?3,?4) ON CONFLICT(entity_kind,alias_sync_id) DO UPDATE SET canonical_sync_id=excluded.canonical_sync_id",params![sync::kind_key(incoming.entity_kind),alias,canonical,sync::sql_counter(incoming.generation.0)?])?;
    }
    db.execute(
        "UPDATE sync_entity_identities SET sync_id=?1 WHERE entity_kind=?2 AND local_id=?3",
        params![canonical, sync::kind_key(incoming.entity_kind), local],
    )?;
    db.execute("UPDATE sync_conflicts SET entity_sync_id=?1,entity_json=json_set(entity_json,'$.sync_id',?1) WHERE entity_kind=?2 AND entity_sync_id IN (SELECT alias_sync_id FROM sync_identity_aliases WHERE entity_kind=?2 AND canonical_sync_id=?1)",params![canonical,sync::kind_key(incoming.entity_kind)])?;
    Ok(canonical)
}
