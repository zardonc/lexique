use crate::{StorageError, sync};
use lexique_core::scheduling::{Card, Scheduled};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};
use wire::{EntityIdentity, EntityKind, SnapshotRecord};

fn invalid(message: &str) -> StorageError {
    StorageError::Invalid(message.into())
}

fn local_id(connection: &Connection, kind: EntityKind, id: &str) -> Result<i64, StorageError> {
    Ok(connection.query_row(
        "SELECT local_id FROM sync_entity_identities WHERE entity_kind=?1 AND sync_id=?2",
        params![sync::kind_key(kind), id],
        |r| r.get(0),
    )?)
}

fn identity(connection: &Connection, id: i64, entity: &EntityIdentity) -> Result<(), StorageError> {
    connection.execute("UPDATE sync_entity_identities SET sync_id=?3,generation=?4,parent_op_id=?5 WHERE entity_kind=?1 AND local_id=?2",params![sync::kind_key(entity.entity_kind),id,entity.sync_id,sync::sql_counter(entity.generation.0)?,entity.parent_op_id])?;
    Ok(())
}

fn pause(connection: &Connection, id: i64, paused: bool) -> Result<(), StorageError> {
    if paused {
        connection.execute(
            "INSERT INTO review_paused(vocabulary_id) VALUES(?1) ON CONFLICT DO NOTHING",
            [id],
        )?;
    }
    Ok(())
}

pub(crate) fn local_card(card: &wire::CardState) -> Result<Card, StorageError> {
    let card = Card {
        phase: sync::convert(&card.phase)?,
        memory: sync::convert(&card.memory)?,
        last_review_at: card.last_review_at.map(|t| t.0),
        due_at: card.due_at.map(|t| t.0),
    };
    lexique_core::scheduling::validate_card(&card).map_err(StorageError::Invalid)?;
    Ok(card)
}

pub(crate) fn local_scheduled(result: &wire::Scheduled) -> Result<Scheduled, StorageError> {
    Ok(Scheduled {
        card: local_card(&result.card)?,
        elapsed_days: result.elapsed_days,
        step_seconds: result.step_seconds,
        interval_days: result.interval_days,
        model: sync::convert(&result.model)?,
        retention_percent: result.retention_percent,
        timezone_database: result.timezone_database.clone(),
    })
}

pub(crate) fn validate_vocabulary(
    content: &wire::VocabularyContent,
) -> Result<crate::vocabulary::StoredSnapshot, StorageError> {
    let stored = crate::vocabulary::StoredSnapshot {
        reference: sync::convert(&content.reference)?,
        digest: sync::convert(&content.digest)?,
        import_source: sync::convert(&content.import_source)?,
    };
    let headword = crate::normalize_headword(&content.headword);
    crate::validate(&crate::SaveRequest {
        operation: "checkpoint-import".into(),
        headword: headword.clone(),
        notes: content.notes.clone(),
        example_fr: content.example_fr.clone(),
        example_zh: content.example_zh.clone(),
        example_source: sync::convert(&content.example_source)?,
        example_sense: content.example_sense,
        more_examples: sync::convert(&content.more_examples)?,
        id: None,
        revision: None,
        category_ids: vec![],
    })?;
    if let Some(reference) = &stored.reference {
        crate::vocabulary::validate_core_digest(&headword, reference, &stored.digest)?;
        if stored.digest.is_empty() {
            return Err(invalid("Checkpoint dictionary digest is empty"));
        }
    } else if stored.import_source.is_none() || !stored.digest.is_empty() {
        return Err(invalid(
            "Checkpoint record needs a dictionary reference or import source",
        ));
    }
    if let Some(source) = &stored.import_source {
        source.validate()?;
    }
    if content
        .example_sense
        .is_some_and(|v| v as usize >= stored.digest.len())
        || content
            .more_examples
            .iter()
            .any(|e| e.sense.is_some_and(|v| v as usize >= stored.digest.len()))
    {
        return Err(invalid("Checkpoint example sense is outside its digest"));
    }
    validate_record_time(content.created_at.0, content.updated_at.0)?;
    Ok(stored)
}

fn insert_vocabulary(
    connection: &Connection,
    record: &wire::LearningRecord<wire::VocabularyContent>,
) -> Result<(), StorageError> {
    let content = &record.content;
    let stored = validate_vocabulary(content)?;
    let headword = crate::normalize_headword(&content.headword);
    connection.execute("INSERT INTO vocabulary(headword,snapshot,notes,example_fr,example_zh,example_source,example_sense,more_examples,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![headword,serde_json::to_string(&stored)?,content.notes,content.example_fr,content.example_zh,content.example_source.as_ref().map(|r|sync::convert::<crate::Reference>(r)).transpose()?.as_ref().map(serde_json::to_string).transpose()?,content.example_sense,serde_json::to_string(&sync::convert::<Vec<crate::Example>>(&content.more_examples)?)?,content.created_at.0,content.updated_at.0])?;
    let id = connection.last_insert_rowid();
    identity(connection, id, &record.entity)?;
    pause(connection, id, record.review_paused)
}

pub(crate) fn validate_record_time(created: i64, updated: i64) -> Result<(), StorageError> {
    if !(0..=9_007_199_254_740_991).contains(&created)
        || !(created..=9_007_199_254_740_991).contains(&updated)
    {
        return Err(invalid("Invalid checkpoint record timestamps"));
    }
    Ok(())
}

pub(crate) fn install_records(
    connection: &Connection,
    records: &[SnapshotRecord],
) -> Result<(), StorageError> {
    let Some(SnapshotRecord::Header(header)) = records.first() else {
        return Err(invalid("Checkpoint has no header"));
    };
    for record in records {
        match record {
            SnapshotRecord::Vocabulary(record) => insert_vocabulary(connection, record)?,
            SnapshotRecord::Grammar(record) => {
                crate::grammar::validate_title(&record.content.title)?;
                if record.content.body.chars().count() > 20_000 {
                    return Err(invalid("Checkpoint grammar body is too long"));
                }
                validate_record_time(record.content.created_at.0, record.content.updated_at.0)?;
                crate::grammar::validate_exchange_id(&record.entity.sync_id)?;
                connection.execute("INSERT INTO vocabulary(headword,notes,snapshot,record_kind,created_at,updated_at) VALUES(?1,?2,NULL,'grammar',?3,?4)",params![record.content.title,record.content.body,record.content.created_at.0,record.content.updated_at.0])?;
                let id = connection.last_insert_rowid();
                connection.execute(
                    "UPDATE grammar_exchange_identities SET exchange_id=?1 WHERE record_id=?2",
                    params![record.entity.sync_id, id],
                )?;
                identity(connection, id, &record.entity)?;
                pause(connection, id, record.review_paused)?;
            }
            SnapshotRecord::Category(record) => {
                crate::grammar::validate_title(&record.content.name)?;
                if crate::categories::category_name_key(&record.content.name)
                    != record.content.name_key
                {
                    return Err(invalid(
                        "Checkpoint category name key disagrees with its name",
                    ));
                }
                connection.execute(
                    "INSERT INTO learning_categories(name,name_key) VALUES(?1,?2)",
                    params![record.content.name, record.content.name_key],
                )?;
                identity(connection, connection.last_insert_rowid(), &record.entity)?;
            }
            _ => {}
        }
    }
    for record in records {
        match record {
            SnapshotRecord::Membership(edge) => {
                let kind = if edge.record_kind == wire::RecordKind::Grammar {
                    EntityKind::Grammar
                } else {
                    EntityKind::Vocabulary
                };
                let id = local_id(connection, kind, &edge.record_sync_id)?;
                let category = local_id(connection, EntityKind::Category, &edge.category_sync_id)?;
                if edge.present {
                    connection.execute(
                        "INSERT INTO record_categories(record_id,category_id) VALUES(?1,?2)",
                        params![id, category],
                    )?;
                }
            }
            SnapshotRecord::Card(card) => {
                let kind = if card.record.record_kind == wire::RecordKind::Grammar {
                    EntityKind::Grammar
                } else {
                    EntityKind::Vocabulary
                };
                let id = local_id(connection, kind, &card.record.record_sync_id)?;
                let card_kind = match card.record.card_kind {
                    wire::CardKind::Recognition => "recognition",
                    wire::CardKind::Listening => "listening",
                    wire::CardKind::Grammar => "grammar",
                };
                connection.execute(
                    "INSERT INTO review_cards(vocabulary_id,kind) VALUES(?1,?2)",
                    params![id, card_kind],
                )?;
                let card_id = connection.last_insert_rowid();
                identity(connection, card_id, &card.entity)?;
                if card.record.card_kind == wire::CardKind::Grammar {
                    let (Some(question), Some(answer)) = (&card.question, &card.answer) else {
                        return Err(invalid("Checkpoint grammar card has no question/answer"));
                    };
                    crate::grammar::validate_grammar_card_request(&crate::GrammarCardRequest {
                        operation: "checkpoint-card".into(),
                        id,
                        revision: 1,
                        question: question.clone(),
                        answer: answer.clone(),
                    })?;
                    connection.execute(
                        "INSERT INTO grammar_cards(card_id,question,answer) VALUES(?1,?2,?3)",
                        params![card_id, question, answer],
                    )?;
                } else if card.question.is_some() || card.answer.is_some() {
                    return Err(invalid(
                        "Vocabulary card cannot contain grammar question/answer",
                    ));
                }
                if let Some(progress) = &card.progress {
                    connection.execute(
                        "INSERT INTO review_progress(card_id,revision,state) VALUES(?1,1,?2)",
                        params![card_id, serde_json::to_string(&local_card(progress)?)?],
                    )?;
                }
                let conflict_paused=records.iter().any(|r|matches!(r,SnapshotRecord::Conflict(c) if c.entity.entity_kind==EntityKind::Card && c.entity.sync_id==card.entity.sync_id && c.conflict_kind==wire::ConflictKind::CardProgress));
                if card.paused != (crate::review_paused(connection, id)? || conflict_paused) {
                    return Err(invalid(
                        "Checkpoint card pause disagrees with its record or conflict",
                    ));
                }
            }
            SnapshotRecord::SyncTombstone(row) => {
                if connection.prepare("SELECT 1 FROM sync_entity_identities WHERE entity_kind=?1 AND sync_id=?2 AND generation<=?3")?.exists(params![sync::kind_key(row.entity_kind),row.sync_id,sync::sql_counter(row.generation.0)?])? {return Err(invalid("Checkpoint tombstone overlaps a live generation"));}
                connection.execute("INSERT INTO sync_tombstones(entity_kind,sync_id,generation,deleted_by_op,deleted_at,context_json) VALUES(?1,?2,?3,?4,?5,?6)",params![sync::kind_key(row.entity_kind),row.sync_id,sync::sql_counter(row.generation.0)?,row.deleted_by_op,row.deleted_at.0,row.context.as_ref().map(serde_json::to_string).transpose()?])?;
            }
            SnapshotRecord::RetainedReviewUsage(row) => {
                lexique_core::scheduling::validate_learning_day(&row.learning_day)
                    .map_err(StorageError::Invalid)?;
                lexique_core::scheduling::learning_day_for(row.reviewed_at.0, "UTC")
                    .map_err(StorageError::Invalid)?;
                if connection
                    .prepare("SELECT 1 FROM sync_retained_usage WHERE usage_id=?1")?
                    .exists([&row.usage_id])?
                {
                    return Err(invalid("Duplicate checkpoint retained usage"));
                }
                crate::sync_history::store_usage(connection, row)?;
                connection.execute("INSERT INTO retained_review_usage(learning_day,reviewed_at,new_cards,review_cards) VALUES(?1,?2,?3,?4) ON CONFLICT(learning_day,reviewed_at) DO UPDATE SET new_cards=new_cards+excluded.new_cards,review_cards=review_cards+excluded.review_cards",params![row.learning_day,row.reviewed_at.0,sync::sql_counter(row.new_cards.0)?,sync::sql_counter(row.review_cards.0)?])?;
            }
            SnapshotRecord::DeletedGrammarOperation(operation) => {
                crate::grammar::validate_operation(operation)?;
                connection.execute(
                    "INSERT INTO deleted_grammar_operations(operation) VALUES(?1)",
                    [operation],
                )?;
            }
            SnapshotRecord::Settings(row) => install_setting(connection, row)?,
            SnapshotRecord::Conflict(row) => {
                connection.execute("INSERT INTO sync_conflicts(conflict_id,conflict_kind,entity_kind,entity_sync_id,base_json,branch_a_json,branch_b_json,entity_json,status) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'open')",params![row.conflict_id,serde_json::to_value(row.conflict_kind)?.as_str(),sync::kind_key(row.entity.entity_kind),row.entity.sync_id,row.base.as_ref().map(serde_json::to_string).transpose()?,serde_json::to_string(&row.branch_a)?,serde_json::to_string(&row.branch_b)?,serde_json::to_string(&row.entity)?])?;
            }
            SnapshotRecord::IdentityAlias(row) => {
                connection.execute("INSERT INTO sync_identity_aliases(entity_kind,alias_sync_id,canonical_sync_id,generation) VALUES(?1,?2,?3,?4)",params![sync::kind_key(row.entity_kind),row.alias_sync_id,row.canonical_sync_id,sync::sql_counter(row.generation.0)?])?;
            }
            _ => {}
        }
    }
    install_history(connection, records)?;
    for (replica, seq) in &header.covered_frontier {
        connection.execute("INSERT INTO sync_remote_frontiers(replica_id,max_contiguous_seq,commit_id) VALUES(?1,?2,?3) ON CONFLICT(replica_id) DO UPDATE SET max_contiguous_seq=MAX(max_contiguous_seq,excluded.max_contiguous_seq),commit_id=excluded.commit_id",params![replica,sync::sql_counter(seq.0)?,header.checkpoint_id])?;
    }
    connection.execute("UPDATE sync_state SET dataset_id=?1,epoch=?2,last_checkpoint_id=?3,created_at=?4,created_by_replica=?5 WHERE id=1",params![header.metadata.dataset_id,header.metadata.epoch,header.checkpoint_id,header.metadata.created_at,header.metadata.created_by_replica])?;
    crate::validate_learning_database(connection)?;
    crate::sync_engine::seed_baselines(connection, records)?;
    Ok(())
}

pub(crate) fn install_setting(
    connection: &Connection,
    row: &wire::SetScheduling,
) -> Result<(), StorageError> {
    use wire::SchedulingSetting::*;
    match row.setting {
        RetentionPercent(value) => {
            connection.execute(
                "UPDATE review_settings SET retention_percent=?1 WHERE id=1",
                [value],
            )?;
        }
        NewLimit(value) => {
            if value > 1_000_000 {
                return Err(invalid("Checkpoint new limit is too large"));
            }
            connection.execute(
                "UPDATE review_settings SET new_limit=?1 WHERE id=1",
                [value],
            )?;
        }
        ReviewLimit(value) => {
            if value > 1_000_000 {
                return Err(invalid("Checkpoint review limit is too large"));
            }
            connection.execute(
                "UPDATE review_settings SET review_limit=?1 WHERE id=1",
                [value],
            )?;
        }
        NewCardsIgnoreReviewLimit(value) | ReviewAutoEnroll(value) => {
            let key = if matches!(row.setting, ReviewAutoEnroll(_)) {
                "review-auto-enroll"
            } else {
                "new-cards-ignore-review-limit"
            };
            connection.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value.to_string()])?;
        }
    }
    connection.execute("UPDATE sync_settings_clock SET hlc_ms=?1,hlc_counter=?2,replica_id=?3 WHERE setting_key=?4",params![sync::sql_counter(row.clock.hlc_ms.0)?,sync::sql_counter(row.clock.hlc_counter.0)?,row.clock.replica_id,row.setting.key()])?;
    Ok(())
}

fn install_history(
    connection: &Connection,
    records: &[SnapshotRecord],
) -> Result<(), StorageError> {
    let undos: HashMap<_, _> = records
        .iter()
        .filter_map(|r| {
            if let SnapshotRecord::Undo(u) = r {
                u.active.then_some((u.undo.rating_op_id.as_str(), u))
            } else {
                None
            }
        })
        .collect();
    let mut revisions = HashMap::<i64, i64>::new();
    let tombstones: HashSet<_> = records
        .iter()
        .filter_map(|r| {
            if let SnapshotRecord::SyncTombstone(t) = r {
                (t.entity_kind == EntityKind::Card).then_some(t.sync_id.as_str())
            } else {
                None
            }
        })
        .collect();
    for record in records {
        let (op_id, card_sync_id) = match record {
            SnapshotRecord::Rating(row) => (&row.op_id, &row.card_sync_id),
            SnapshotRecord::Undo(row) => (&row.op_id, &row.card_sync_id),
            _ => continue,
        };
        connection.execute("INSERT INTO sync_review_history(op_id,local_kind,local_operation,record_json) VALUES(?1,?2,?1,?3)",params![op_id,if matches!(record,SnapshotRecord::Rating(_)){"rating"}else{"undo"},serde_json::to_string(record)?])?;
        let id=connection.query_row("SELECT local_id FROM sync_entity_identities WHERE entity_kind='card' AND sync_id=?1",[card_sync_id],|r|r.get::<_,i64>(0)).optional()?;
        let Some(id) = id else {
            if !tombstones.contains(card_sync_id.as_str()) {
                return Err(invalid("Checkpoint history references a missing card"));
            }
            continue;
        };
        match record {
            SnapshotRecord::Rating(row) if row.active || undos.contains_key(op_id.as_str()) => {
                let expected_revision = *revisions.entry(id).or_default();
                let request = crate::RatingRequest {
                    operation: row.op_id.clone(),
                    card_id: id,
                    expected_revision,
                    rating: sync::convert(&row.rating.rating)?,
                    now: row.rating.reviewed_at.0,
                    timezone: row.rating.timezone.clone(),
                };
                let day =
                    lexique_core::scheduling::learning_day_for(request.now, &request.timezone)
                        .map_err(StorageError::Invalid)?;
                if day != row.rating.learning_day {
                    return Err(invalid(
                        "Checkpoint rating learning day disagrees with its original timezone",
                    ));
                }
                let result = local_scheduled(&row.rating.result)?;
                let quota = serde_json::to_value(row.rating.quota)?;
                connection.execute("INSERT INTO review_ratings(operation,card_id,request,before_state,result,reviewed_at,learning_day,quota,undo_operation) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![row.op_id,id,serde_json::to_string(&request)?,serde_json::to_string(&local_card(&row.rating.before_state)?)?,serde_json::to_string(&result)?,request.now,row.rating.learning_day,quota.as_str(),undos.get(op_id.as_str()).map(|u|&u.op_id)])?;
                *revisions.entry(id).or_default() += 1;
            }
            SnapshotRecord::Undo(row) if row.active => {
                local_card(&row.undo.restored_state)?;
                *revisions.entry(id).or_default() += 1;
            }
            _ => {}
        }
    }
    for (id, revision) in revisions {
        connection.execute(
            "UPDATE review_progress SET revision=?1 WHERE card_id=?2",
            params![revision.max(1), id],
        )?;
    }
    Ok(())
}
