use crate::{RatingRequest, StorageError, sync};
use lexique_core::scheduling::{Card, Scheduled};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use wire::{Counter, EntityKind, Operation, SnapshotRecord, Timestamp};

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
        _ => return Err(StorageError::Invalid("Invalid review history".into())),
    }
    db.execute(
        "UPDATE sync_review_history SET record_json=?1 WHERE op_id=?2",
        params![serde_json::to_string(&row)?, id],
    )?;
    Ok(())
}

pub(crate) fn card_state(card: &Card) -> Result<wire::CardState, StorageError> {
    Ok(wire::CardState {
        phase: sync::convert(&card.phase)?,
        memory: sync::convert(&card.memory)?,
        last_review_at: card.last_review_at.map(Timestamp),
        due_at: card.due_at.map(Timestamp),
    })
}

pub(crate) fn scheduled(result: &Scheduled) -> Result<wire::Scheduled, StorageError> {
    Ok(wire::Scheduled {
        card: card_state(&result.card)?,
        elapsed_days: result.elapsed_days,
        step_seconds: result.step_seconds,
        interval_days: result.interval_days,
        model: sync::convert(&result.model)?,
        retention_percent: result.retention_percent,
        timezone_database: result.timezone_database.clone(),
    })
}

pub(crate) fn rating_payload(
    connection: &Connection,
    operation: &str,
) -> Result<(i64, wire::RateCard), StorageError> {
    let (id,request,before,result,day,quota):(i64,String,String,String,String,String)=connection.query_row("SELECT card_id,request,before_state,result,learning_day,quota FROM review_ratings WHERE operation=?1",[operation],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
    let request: RatingRequest = serde_json::from_str(&request)?;
    Ok((
        id,
        wire::RateCard {
            rating: sync::convert(&request.rating)?,
            reviewed_at: Timestamp(request.now),
            timezone: request.timezone,
            learning_day: day,
            quota: sync::convert(&quota)?,
            before_state: card_state(&serde_json::from_str(&before)?)?,
            result: scheduled(&serde_json::from_str(&result)?)?,
        },
    ))
}

pub(crate) fn store(
    connection: &Connection,
    local: &str,
    record: &SnapshotRecord,
) -> Result<(), StorageError> {
    let (op, kind) = match record {
        SnapshotRecord::Rating(r) => (&r.op_id, "rating"),
        SnapshotRecord::Undo(r) => (&r.op_id, "undo"),
        _ => {
            return Err(StorageError::Invalid(
                "Invalid review history record".into(),
            ));
        }
    };
    connection.execute("INSERT INTO sync_review_history(op_id,local_kind,local_operation,record_json) VALUES(?1,?2,?3,?4) ON CONFLICT(op_id) DO UPDATE SET record_json=excluded.record_json",params![op,kind,local,serde_json::to_string(record)?])?;
    Ok(())
}

pub(crate) fn rate(connection: &Connection, local: &str) -> Result<(), StorageError> {
    let (id, payload) = rating_payload(connection, local)?;
    let op = sync::enqueue(connection, Some(id), Operation::CardRate(payload.clone()))?;
    let entity = op.entity.unwrap();
    store(
        connection,
        local,
        &SnapshotRecord::Rating(wire::SnapshotRating {
            op_id: op.op_id,
            replica_id: op.replica_id,
            seq: op.seq,
            card_sync_id: entity.sync_id,
            parent_op_id: entity.parent_op_id,
            active: true,
            rating: payload,
        }),
    )
}

pub(crate) fn undo(
    connection: &Connection,
    local: &str,
    rating: &str,
    id: i64,
    at: i64,
) -> Result<(), StorageError> {
    let original:String=connection.query_row("SELECT record_json FROM sync_review_history WHERE local_kind='rating' AND local_operation=?1",[rating],|r|r.get(0))?;
    let SnapshotRecord::Rating(mut original) = serde_json::from_str(&original)? else {
        return Err(StorageError::Invalid("Invalid original rating".into()));
    };
    let restored = card_state(&crate::review_progress(connection, id)?.card)?;
    let payload = wire::UndoCard {
        rating_op_id: original.op_id.clone(),
        restored_state: restored,
        undone_at: Timestamp(at),
    };
    let op = sync::enqueue(connection, Some(id), Operation::CardUndo(payload.clone()))?;
    original.active = false;
    store(connection, rating, &SnapshotRecord::Rating(original))?;
    let entity = op.entity.unwrap();
    store(
        connection,
        local,
        &SnapshotRecord::Undo(wire::SnapshotUndo {
            op_id: op.op_id,
            replica_id: op.replica_id,
            seq: op.seq,
            card_sync_id: entity.sync_id,
            parent_op_id: entity.parent_op_id,
            active: true,
            undo: payload,
        }),
    )
}

pub(crate) fn seed(connection: &Connection) -> Result<(), StorageError> {
    let state = sync::sync_state(connection)?;
    let ratings = connection
        .prepare("SELECT operation,undo_operation FROM review_ratings ORDER BY rowid")?
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (operation, undo) in ratings {
        if connection.prepare("SELECT 1 FROM sync_review_history WHERE local_kind='rating' AND local_operation=?1")?.exists([&operation])? {continue;}
        let (id, payload) = rating_payload(connection, &operation)?;
        let identity = sync::ensure_identity(connection, EntityKind::Card, id)?;
        let op_id: String =
            connection.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        let rating = wire::SnapshotRating {
            op_id: op_id.clone(),
            replica_id: state.replica_id.clone(),
            seq: Counter(0),
            card_sync_id: identity.sync_id.clone(),
            parent_op_id: None,
            active: undo.is_none(),
            rating: payload.clone(),
        };
        store(connection, &operation, &SnapshotRecord::Rating(rating))?;
        if let Some(undo) = undo {
            let undo_id: String =
                connection.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
            // Legacy history has no undo timestamp; retain its original review time.
            store(
                connection,
                &undo,
                &SnapshotRecord::Undo(wire::SnapshotUndo {
                    op_id: undo_id,
                    replica_id: state.replica_id.clone(),
                    seq: Counter(0),
                    card_sync_id: identity.sync_id,
                    parent_op_id: Some(op_id.clone()),
                    active: true,
                    undo: wire::UndoCard {
                        rating_op_id: op_id,
                        restored_state: payload.before_state,
                        undone_at: payload.reviewed_at,
                    },
                }),
            )?;
        }
    }
    if !connection
        .prepare("SELECT 1 FROM sync_retained_usage")?
        .exists([])?
    {
        let usage = connection
            .prepare(
                "SELECT learning_day,reviewed_at,new_cards,review_cards FROM retained_review_usage",
            )?
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for (day, at, new, review) in usage {
            let id: String =
                connection.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
            store_usage(
                connection,
                &wire::RetainedReviewUsage {
                    usage_id: id.clone(),
                    learning_day: day,
                    reviewed_at: Timestamp(at),
                    new_cards: Counter(new as u64),
                    review_cards: Counter(review as u64),
                    source_op_id: id,
                },
            )?;
        }
    }
    Ok(())
}

pub(crate) fn store_usage(
    connection: &Connection,
    usage: &wire::RetainedReviewUsage,
) -> Result<(), StorageError> {
    // A deletion received after a selected undo must not restore its consumed quota.
    connection.execute("INSERT INTO sync_retained_usage(usage_id,record_json) SELECT ?1,?2 WHERE NOT EXISTS (SELECT 1 FROM sync_review_history WHERE local_kind='undo' AND json_extract(record_json,'$.payload.active')=1 AND json_extract(record_json,'$.payload.undo.rating_op_id')=?3) ON CONFLICT DO NOTHING",params![usage.usage_id,serde_json::to_string(usage)?,usage.source_op_id])?;
    Ok(())
}

pub(crate) fn retain_rating(
    connection: &Connection,
    op_id: &str,
    rating: &wire::RateCard,
) -> Result<(), StorageError> {
    let quota = if rating.quota == wire::Quota::New {
        "new"
    } else {
        "review"
    };
    let request = RatingRequest {
        operation: op_id.into(),
        card_id: 1,
        expected_revision: 0,
        rating: sync::convert(&rating.rating)?,
        now: rating.reviewed_at.0,
        timezone: rating.timezone.clone(),
    };
    let (new, review) = crate::review::rating_usage(
        quota,
        &serde_json::to_string(&local_card(&rating.before_state)?)?,
        &serde_json::to_string(&request)?,
        &rating.learning_day,
    )?;
    store_usage(
        connection,
        &wire::RetainedReviewUsage {
            usage_id: format!("usage-{op_id}"),
            source_op_id: op_id.into(),
            learning_day: rating.learning_day.clone(),
            reviewed_at: rating.reviewed_at,
            new_cards: Counter(new as u64),
            review_cards: Counter(review as u64),
        },
    )
}

pub(crate) fn delete_grammar(connection: &Connection, id: i64) -> Result<(), StorageError> {
    let rows=connection.prepare("SELECT operation,quota,before_state,request,learning_day,reviewed_at FROM review_ratings WHERE undo_operation IS NULL AND card_id IN (SELECT id FROM review_cards WHERE vocabulary_id=?1)")?.query_map([id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,i64>(5)?)))?.collect::<Result<Vec<_>,_>>()?;
    let mut usage = Vec::new();
    for (operation, quota, before, request, day, at) in rows {
        let source:String=connection.query_row("SELECT op_id FROM sync_review_history WHERE local_kind='rating' AND local_operation=?1",[operation],|r|r.get(0))?;
        let (new, review) = crate::review::rating_usage(&quota, &before, &request, &day)?;
        let row = wire::RetainedReviewUsage {
            usage_id: format!("usage-{source}"),
            learning_day: day,
            reviewed_at: Timestamp(at),
            new_cards: Counter(new as u64),
            review_cards: Counter(review as u64),
            source_op_id: source,
        };
        store_usage(connection, &row)?;
        set_history_active(connection, &row.source_op_id, false)?;
        usage.push(row);
    }
    let operations = connection
        .prepare("SELECT operation FROM save_operations WHERE record_id=?1 ORDER BY operation")?
        .query_map([id], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let at = connection.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let cards = crate::review_cards(connection, id)?;
    let op = sync::enqueue(
        connection,
        Some(id),
        Operation::GrammarDelete(wire::DeleteRecord {
            deleted_at: Timestamp(at),
            retained_review_usage: usage,
            deleted_grammar_operations: operations,
        }),
    )?;
    sync::tombstone(connection, op.entity.as_ref().unwrap(), &op.op_id, at)?;
    for card in cards {
        let identity = sync::ensure_identity(connection, EntityKind::Card, card.id)?;
        sync::tombstone(connection, &identity, &op.op_id, at)?;
    }
    Ok(())
}
