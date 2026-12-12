use lexique_sync as wire;
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use wire::{
    Counter, EntityIdentity, EntityKind, Operation, OplogRecord, ProtocolRecord, Timestamp,
};

use crate::StorageError;

pub(crate) const JSON_OBJECTS: &str = "$.objects";
pub(crate) const JSON_OBJECT_PATH: &str = "$.path";
pub(crate) const JSON_REPLICA_ID: &str = "$.replica_id";
pub(crate) const JSON_COVERED_FRONTIER_PREFIX: &str = "$.covered_frontier.";
pub(crate) const JSON_HISTORY_ACTIVE: &str = "$.payload.active";
pub(crate) const JSON_UNDO_RATING_OP_ID: &str = "$.payload.undo.rating_op_id";
pub(crate) const JSON_SOURCE_OP_ID: &str = "$.source_op_id";
pub(crate) const JSON_ENTITY_KIND: &str = "$.entity.entity_kind";
pub(crate) const JSON_ENTITY_SYNC_ID: &str = "$.entity.sync_id";
pub(crate) const JSON_FIRST_CONFLICT_OP_ID: &str = "$.op_ids[0]";
pub(crate) const JSON_CREATED_AT: &str = "$.created_at";
pub(crate) const JSON_DATASET_ID: &str = "$.dataset_id";

pub(crate) fn invalid(message: impl Into<String>) -> StorageError {
    StorageError::Invalid(message.into())
}

pub(crate) fn local_review_quota(quota: wire::Quota) -> &'static str {
    match quota {
        wire::Quota::New => "new",
        wire::Quota::Review | wire::Quota::None => "review",
    }
}

pub fn sync_dataset_metadata(db: &Connection) -> Result<wire::DatasetMetadata, StorageError> {
    let state = sync_state(db)?;
    let (created_at, created_by_replica) = db.query_row(
        "SELECT created_at,created_by_replica FROM sync_state WHERE id=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(wire::DatasetMetadata {
        protocol_version: 1,
        dataset_id: state.dataset_id,
        epoch: state.epoch,
        encryption: "none".into(),
        created_at,
        created_by_replica,
    })
}

pub(crate) fn identity_aliases(db: &Connection) -> Result<Vec<wire::IdentityAlias>, StorageError> {
    db.prepare("SELECT entity_kind,alias_sync_id,canonical_sync_id,generation FROM sync_identity_aliases ORDER BY entity_kind,alias_sync_id")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?
        .map(|row| {
            let (kind, alias, canonical, generation) = row?;
            Ok(wire::IdentityAlias { entity_kind: convert(&kind)?, alias_sync_id: alias,
                canonical_sync_id: canonical, generation: Counter(generation as u64) })
        }).collect()
}

pub(crate) fn tombstones(db: &Connection) -> Result<Vec<wire::SyncTombstone>, StorageError> {
    db.prepare("SELECT entity_kind,sync_id,generation,deleted_by_op,deleted_at,context_json FROM sync_tombstones ORDER BY entity_kind,sync_id,generation")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?, r.get::<_, Option<String>>(5)?)))?
        .map(|row| {
            let (kind, id, generation, op, at, context) = row?;
            Ok(wire::SyncTombstone { entity_kind: convert(&kind)?, sync_id: id,
                generation: Counter(generation as u64), deleted_by_op: op,
                deleted_at: Timestamp(at), context: context.map(|json| serde_json::from_str(&json)).transpose()? })
        }).collect()
}

pub(crate) fn seed_review_history(connection: &Connection) -> Result<(), StorageError> {
    crate::sync_history::seed(connection)
}

pub(crate) fn restored_replica(connection: &Connection) -> Result<(), StorageError> {
    connection.execute("UPDATE sync_state SET replica_id=lower(hex(randomblob(16))),next_seq=1,write_group_id=NULL WHERE id=1",[])?;
    connection.execute(
        "UPDATE sync_state SET created_by_replica=replica_id WHERE id=1",
        [],
    )?;
    connection.execute("UPDATE sync_settings_clock SET hlc_ms=0,hlc_counter=0,replica_id=(SELECT replica_id FROM sync_state WHERE id=1)",[])?;
    seed_review_history(connection)
}

pub(crate) fn begin_write(connection: &Connection) -> Result<Transaction<'_>, StorageError> {
    let tx = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)?;
    tx.execute(
        "UPDATE sync_state SET write_group_id = lower(hex(randomblob(16))) WHERE id = 1",
        [],
    )?;
    Ok(tx)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncState {
    pub dataset_id: String,
    pub replica_id: String,
    pub epoch: u32,
    pub next_seq: u64,
}

pub fn sync_state(connection: &Connection) -> Result<SyncState, StorageError> {
    Ok(connection
        .prepare_cached("SELECT dataset_id,replica_id,epoch,next_seq FROM sync_state WHERE id=1")?
        .query_row([], |r| {
            Ok(SyncState {
                dataset_id: r.get(0)?,
                replica_id: r.get(1)?,
                epoch: r.get(2)?,
                next_seq: r.get::<_, i64>(3)? as u64,
            })
        })?)
}

/// A portable clone retains original operation identities and sequences.
pub fn rotate_sync_replica(db: &mut Connection) -> Result<(), StorageError> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let state = sync_state(&tx)?;
    tx.execute("INSERT INTO sync_remote_frontiers(replica_id,max_contiguous_seq) VALUES(?1,?2) ON CONFLICT(replica_id) DO UPDATE SET max_contiguous_seq=MAX(max_contiguous_seq,excluded.max_contiguous_seq)", params![state.replica_id, sql_counter(state.next_seq - 1)?])?;
    tx.execute("UPDATE sync_state SET replica_id=lower(hex(randomblob(16))),next_seq=1,write_group_id=NULL WHERE id=1", [])?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn kind_key(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Vocabulary => "vocabulary",
        EntityKind::Grammar => "grammar",
        EntityKind::Category => "category",
        EntityKind::Card => "card",
    }
}

pub fn sync_identity(
    connection: &Connection,
    kind: EntityKind,
    id: i64,
) -> Result<EntityIdentity, StorageError> {
    Ok(connection.prepare_cached("SELECT sync_id,generation,parent_op_id FROM sync_entity_identities WHERE entity_kind=?1 AND local_id=?2")?.query_row(params![kind_key(kind), id], |r| Ok(EntityIdentity {
        entity_kind:kind, sync_id:r.get(0)?, generation:Counter(r.get::<_,i64>(1)? as u64), parent_op_id:r.get(2)?,
    }))?)
}

pub(crate) fn ensure_identity(
    connection: &Connection,
    kind: EntityKind,
    id: i64,
) -> Result<EntityIdentity, StorageError> {
    connection.prepare_cached("INSERT INTO sync_entity_identities(entity_kind,local_id,sync_id) VALUES(?1,?2,CASE WHEN ?1='grammar' THEN (SELECT exchange_id FROM grammar_exchange_identities WHERE record_id=?2) ELSE lower(hex(randomblob(16))) END) ON CONFLICT(entity_kind,local_id) DO NOTHING")?.execute(params![kind_key(kind),id])?;
    sync_identity(connection, kind, id)
}

pub(crate) fn protocol_error(error: wire::ProtocolError) -> StorageError {
    StorageError::Invalid(format!("Sync protocol: {error}"))
}

pub(crate) fn convert<T: DeserializeOwned>(value: &impl Serialize) -> Result<T, StorageError> {
    Ok(serde_json::from_value(serde_json::to_value(value)?)?)
}

// Local saves retain complete supported content; transport limits apply when publishing.
pub(crate) fn encode_local_operation(record: &OplogRecord) -> Result<String, StorageError> {
    record.validate().map_err(protocol_error)?;
    let mut value = serde_json::to_value(record)?;
    value.sort_all_objects();
    Ok(serde_json::to_string(&value)? + "\n")
}

pub(crate) fn decode_local_operation(json: &str) -> Result<OplogRecord, StorageError> {
    let record: OplogRecord = serde_json::from_str(json)?;
    record.validate().map_err(protocol_error)?;
    Ok(record)
}

pub(crate) fn enqueue(
    connection: &Connection,
    id: Option<i64>,
    operation: Operation,
) -> Result<OplogRecord, StorageError> {
    if connection.is_autocommit() {
        return Err(StorageError::Invalid(
            "Sync operation requires a business transaction".into(),
        ));
    }
    let entity = operation
        .entity_kind()
        .zip(id)
        .map(|(kind, id)| ensure_identity(connection, kind, id))
        .transpose()?;
    enqueue_identified(connection, entity, operation)
}

pub(crate) fn enqueue_identified(
    connection: &Connection,
    entity: Option<EntityIdentity>,
    operation: Operation,
) -> Result<OplogRecord, StorageError> {
    if connection.is_autocommit() {
        return Err(StorageError::Invalid(
            "Sync operation requires a business transaction".into(),
        ));
    }
    let state = sync_state(connection)?;
    let (op_id, group, at): (String, String, String) = connection.prepare_cached("SELECT lower(hex(randomblob(16))),write_group_id,strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM sync_state WHERE id=1")?.query_row([], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let record = OplogRecord {
        protocol_version: 1,
        dataset_id: state.dataset_id,
        epoch: state.epoch,
        replica_id: state.replica_id,
        seq: Counter(state.next_seq),
        op_id,
        tx_group_id: group,
        entity,
        created_at: at,
        operation,
    };
    let encoded = encode_local_operation(&record)?;
    let tag = serde_json::to_value(&record.operation)?;
    connection.prepare_cached("INSERT INTO sync_outbox(seq,replica_id,op_id,tx_group_id,op_type,entity_kind,entity_sync_id,payload_json,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)")?.execute(params![sql_counter(state.next_seq)?,record.replica_id,record.op_id,record.tx_group_id,tag["op_type"].as_str(),record.entity.as_ref().map(|e|kind_key(e.entity_kind)),record.entity.as_ref().map(|e|&e.sync_id),encoded,record.created_at])?;
    connection.prepare_cached("UPDATE sync_state SET next_seq=next_seq+1,ops_since_checkpoint=ops_since_checkpoint+1 WHERE id=1")?.execute([])?;
    if let Some(entity) = &record.entity
        && !matches!(record.operation, Operation::CategorySetMembership(_))
    {
        connection.prepare_cached(
            "UPDATE sync_entity_identities SET parent_op_id=?1 WHERE entity_kind=?2 AND sync_id=?3")?.execute(
            params![record.op_id, kind_key(entity.entity_kind), entity.sync_id],
        )?;
    }
    Ok(record)
}

pub fn sync_outbox(connection: &Connection) -> Result<Vec<OplogRecord>, StorageError> {
    let json = connection
        .prepare("SELECT payload_json FROM sync_outbox ORDER BY rowid")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    json.iter().map(|s| decode_local_operation(s)).collect()
}

pub(crate) fn vocabulary_content(
    record: &crate::VocabularyRecord,
) -> Result<wire::VocabularyContent, StorageError> {
    Ok(wire::VocabularyContent {
        headword: record.headword.clone(),
        reference: convert(&record.reference)?,
        digest: convert(&record.digest)?,
        import_source: convert(&record.import_source)?,
        notes: record.notes.clone(),
        example_fr: record.example_fr.clone(),
        example_zh: record.example_zh.clone(),
        example_source: convert(&record.example_source)?,
        example_sense: record.example_sense,
        more_examples: convert(&record.more_examples)?,
        created_at: Timestamp(record.created_at),
        updated_at: Timestamp(record.updated_at),
    })
}

pub(crate) fn record_kind(connection: &Connection, id: i64) -> Result<EntityKind, StorageError> {
    let kind: String = connection.query_row(
        "SELECT record_kind FROM vocabulary WHERE id=?1",
        [id],
        |r| r.get(0),
    )?;
    Ok(if kind == "grammar" {
        EntityKind::Grammar
    } else {
        EntityKind::Vocabulary
    })
}

pub(crate) fn record_upsert(connection: &Connection, id: i64) -> Result<(), StorageError> {
    let operation = if record_kind(connection, id)? == EntityKind::Grammar {
        let record = crate::get_grammar(connection, id)?;
        Operation::GrammarUpsert(wire::GrammarContent {
            title: record.title,
            body: record.body,
            created_at: Timestamp(record.created_at),
            updated_at: Timestamp(record.updated_at),
        })
    } else {
        Operation::VocabUpsert(Box::new(vocabulary_content(&crate::get(connection, id)?)?))
    };
    enqueue(connection, Some(id), operation)?;
    Ok(())
}

pub(crate) fn membership(
    connection: &Connection,
    id: i64,
    category: i64,
    present: bool,
) -> Result<(), StorageError> {
    let kind = record_kind(connection, id)?;
    let record = ensure_identity(connection, kind, id)?;
    let category_identity = ensure_identity(connection, EntityKind::Category, category)?;
    enqueue(
        connection,
        Some(category),
        Operation::CategorySetMembership(wire::Membership {
            record_kind: if kind == EntityKind::Grammar {
                wire::RecordKind::Grammar
            } else {
                wire::RecordKind::Vocabulary
            },
            record_sync_id: record.sync_id,
            category_sync_id: category_identity.sync_id,
            present,
        }),
    )?;
    Ok(())
}

pub(crate) fn membership_changes(
    connection: &Connection,
    id: i64,
    before: &[i64],
    after: &[i64],
) -> Result<(), StorageError> {
    for category in before.iter().filter(|id| !after.contains(id)) {
        membership(connection, id, *category, false)?;
    }
    for category in after.iter().filter(|id| !before.contains(id)) {
        membership(connection, id, *category, true)?;
    }
    Ok(())
}

pub(crate) fn category_upsert(
    connection: &Connection,
    id: i64,
    created: bool,
) -> Result<(), StorageError> {
    let content = connection.query_row(
        "SELECT name,name_key FROM learning_categories WHERE id=?1",
        [id],
        |r| {
            Ok(wire::CategoryContent {
                name: r.get(0)?,
                name_key: r.get(1)?,
            })
        },
    )?;
    enqueue(
        connection,
        Some(id),
        if created {
            Operation::CategoryCreate(content)
        } else {
            Operation::CategoryRename(content)
        },
    )?;
    Ok(())
}

pub(crate) fn tombstone(
    connection: &Connection,
    entity: &EntityIdentity,
    op: &str,
    at: i64,
) -> Result<(), StorageError> {
    connection.execute("INSERT INTO sync_tombstones(entity_kind,sync_id,generation,deleted_by_op,deleted_at) VALUES(?1,?2,?3,?4,?5)",params![kind_key(entity.entity_kind),entity.sync_id,sql_counter(entity.generation.0)?,op,at])?;
    connection.execute(
        "DELETE FROM sync_entity_identities WHERE entity_kind=?1 AND sync_id=?2",
        params![kind_key(entity.entity_kind), entity.sync_id],
    )?;
    Ok(())
}

pub(crate) fn sql_counter(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value)
        .map_err(|_| StorageError::Invalid("Sync counter exceeds SQLite integer range".into()))
}

pub(crate) fn card_record(
    connection: &Connection,
    id: i64,
) -> Result<wire::EnsureCard, StorageError> {
    let (record_kind,record_sync_id,card_kind): (String,String,String) = connection.prepare_cached(
        "SELECT v.record_kind,i.sync_id,c.kind FROM review_cards c JOIN vocabulary v ON v.id=c.vocabulary_id JOIN sync_entity_identities i ON i.entity_kind=v.record_kind AND i.local_id=v.id WHERE c.id=?1")?.query_row(
        [id],
        |r| Ok((r.get(0)?, r.get(1)?,r.get(2)?)),
    )?;
    Ok(wire::EnsureCard {
        record_kind: if record_kind == "grammar" {
            wire::RecordKind::Grammar
        } else {
            wire::RecordKind::Vocabulary
        },
        record_sync_id,
        card_kind: match card_kind.as_str() {
            "recognition" => wire::CardKind::Recognition,
            "listening" => wire::CardKind::Listening,
            "grammar" => wire::CardKind::Grammar,
            _ => return Err(StorageError::Invalid("Invalid card kind".into())),
        },
    })
}

pub(crate) fn card_ensure(connection: &Connection, id: i64) -> Result<(), StorageError> {
    enqueue(
        connection,
        Some(id),
        Operation::CardEnsure(card_record(connection, id)?),
    )?;
    Ok(())
}

pub(crate) fn grammar_card_upsert(connection: &Connection, id: i64) -> Result<(), StorageError> {
    let record = crate::get_grammar(connection, id)?;
    if let Some(card) = record.card {
        let identity = ensure_identity(connection, EntityKind::Card, card.id)?;
        enqueue(
            connection,
            Some(id),
            Operation::GrammarUpsertCard(wire::GrammarCardContent {
                card_sync_id: identity.sync_id,
                question: card.question,
                answer: card.answer,
            }),
        )?;
    }
    Ok(())
}

pub(crate) fn record_pause(
    connection: &Connection,
    id: i64,
    paused: bool,
) -> Result<(), StorageError> {
    let value = wire::Paused { paused };
    enqueue(
        connection,
        Some(id),
        if record_kind(connection, id)? == EntityKind::Grammar {
            Operation::GrammarSetPaused(value)
        } else {
            Operation::VocabSetPaused(value)
        },
    )?;
    Ok(())
}

pub(crate) fn scheduling_change(
    connection: &Connection,
    setting: wire::SchedulingSetting,
) -> Result<(), StorageError> {
    let (ms, counter): (i64, i64) = connection.query_row(
        "SELECT hlc_ms,hlc_counter FROM sync_settings_clock WHERE setting_key=?1",
        [setting.key()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let now: i64 = connection.query_row(
        "SELECT CAST(unixepoch('subsec')*1000 AS INTEGER)",
        [],
        |r| r.get(0),
    )?;
    let (ms, counter) = if now > ms {
        (now, 0)
    } else {
        (
            ms,
            counter
                .checked_add(1)
                .ok_or_else(|| StorageError::Invalid("Scheduling clock overflow".into()))?,
        )
    };
    let replica = sync_state(connection)?.replica_id;
    connection.execute("UPDATE sync_settings_clock SET hlc_ms=?1,hlc_counter=?2,replica_id=?3 WHERE setting_key=?4",params![ms,counter,replica,setting.key()])?;
    enqueue(
        connection,
        None,
        Operation::SettingsSetScheduling(wire::SetScheduling {
            setting,
            clock: wire::SettingsClock {
                hlc_ms: Counter(ms as u64),
                hlc_counter: Counter(counter as u64),
                replica_id: replica,
            },
        }),
    )?;
    Ok(())
}

pub(crate) fn scheduling_settings(
    connection: &Connection,
) -> Result<Vec<wire::SetScheduling>, StorageError> {
    let values = crate::review_settings(connection)?;
    use wire::SchedulingSetting::*;
    [
        RetentionPercent(values.retention_percent),
        NewLimit(values.new_limit),
        ReviewLimit(values.review_limit),
        NewCardsIgnoreReviewLimit(values.new_cards_ignore_review_limit),
        ReviewAutoEnroll(crate::auto_enroll(connection)?),
    ]
    .into_iter()
    .map(|setting| {
        let clock = connection.query_row(
            "SELECT hlc_ms,hlc_counter,replica_id FROM sync_settings_clock WHERE setting_key=?1",
            [setting.key()],
            |r| {
                Ok(wire::SettingsClock {
                    hlc_ms: Counter(r.get::<_, i64>(0)? as u64),
                    hlc_counter: Counter(r.get::<_, i64>(1)? as u64),
                    replica_id: r.get(2)?,
                })
            },
        )?;
        Ok(wire::SetScheduling { setting, clock })
    })
    .collect()
}

pub(crate) fn tombstone_category(connection: &Connection, id: i64) -> Result<(), StorageError> {
    let at = connection.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let record = enqueue(
        connection,
        Some(id),
        Operation::CategoryDelete(wire::DeleteCategory {
            deleted_at: Timestamp(at),
        }),
    )?;
    tombstone(
        connection,
        record.entity.as_ref().unwrap(),
        &record.op_id,
        at,
    )
}
