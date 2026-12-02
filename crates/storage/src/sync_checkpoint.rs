use crate::{StorageError, sync};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use wire::{Counter, EntityIdentity, EntityKind, SnapshotRecord, Timestamp};

fn ids(connection: &Connection, sql: &str) -> Result<Vec<i64>, StorageError> {
    Ok(connection
        .prepare(sql)?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

pub fn sync_frontier(connection: &Connection) -> Result<wire::Frontier, StorageError> {
    let state = sync::sync_state(connection)?;
    let mut frontier = connection
        .prepare("SELECT replica_id,max_contiguous_seq FROM sync_remote_frontiers")?
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, Counter(r.get::<_, i64>(1)? as u64)))
        })?
        .collect::<Result<wire::Frontier, _>>()?;
    frontier
        .entry(state.replica_id)
        .and_modify(|v| v.0 = v.0.max(state.next_seq - 1))
        .or_insert(Counter(state.next_seq - 1));
    Ok(frontier)
}

/// The frontier and every record are read from one SQLite snapshot, without local preferences/audio.
pub fn export_sync_checkpoint(
    connection: &mut Connection,
    checkpoint_id: &str,
) -> Result<Vec<SnapshotRecord>, StorageError> {
    let tx = connection.transaction_with_behavior(TransactionBehavior::Deferred)?;
    let records = capture_sync_checkpoint(&tx, checkpoint_id)?;
    tx.commit()?;
    Ok(records)
}

pub(crate) fn capture_sync_checkpoint(
    tx: &Connection,
    checkpoint_id: &str,
) -> Result<Vec<SnapshotRecord>, StorageError> {
    let state = sync::sync_state(tx)?;
    let (created_at, created_by_replica) = tx.query_row(
        "SELECT created_at,created_by_replica FROM sync_state WHERE id=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut records = vec![SnapshotRecord::Header(wire::SnapshotHeader {
        metadata: wire::DatasetMetadata {
            protocol_version: 1,
            dataset_id: state.dataset_id,
            epoch: state.epoch,
            encryption: "none".into(),
            created_at,
            created_by_replica,
        },
        checkpoint_id: checkpoint_id.into(),
        covered_frontier: sync_frontier(tx)?,
    })];
    for id in ids(tx, "SELECT id FROM vocabulary ORDER BY id")? {
        let kind = sync::record_kind(tx, id)?;
        let entity = sync::sync_identity(tx, kind, id)?;
        let paused = crate::review_paused(tx, id)?;
        if kind == EntityKind::Grammar {
            let record = crate::get_grammar(tx, id)?;
            records.push(SnapshotRecord::Grammar(wire::LearningRecord {
                entity,
                review_paused: paused,
                content: wire::GrammarContent {
                    title: record.title,
                    body: record.body,
                    created_at: Timestamp(record.created_at),
                    updated_at: Timestamp(record.updated_at),
                },
            }));
        } else {
            records.push(SnapshotRecord::Vocabulary(Box::new(wire::LearningRecord {
                entity,
                review_paused: paused,
                content: sync::vocabulary_content(&crate::get(tx, id)?)?,
            })));
        }
    }
    for category in crate::learning_categories(tx)? {
        records.push(SnapshotRecord::Category(wire::CategoryRecord {
            entity: sync::sync_identity(tx, EntityKind::Category, category.id)?,
            content: wire::CategoryContent {
                name_key: crate::categories::category_name_key(&category.name),
                name: category.name,
            },
        }));
    }
    let edges = tx
        .prepare(
            "SELECT record_id,category_id FROM record_categories ORDER BY record_id,category_id",
        )?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, category) in edges {
        let kind = sync::record_kind(tx, id)?;
        records.push(SnapshotRecord::Membership(wire::Membership {
            record_kind: if kind == EntityKind::Grammar {
                wire::RecordKind::Grammar
            } else {
                wire::RecordKind::Vocabulary
            },
            record_sync_id: sync::sync_identity(tx, kind, id)?.sync_id,
            category_sync_id: sync::sync_identity(tx, EntityKind::Category, category)?.sync_id,
            present: true,
        }));
    }
    for id in ids(tx, "SELECT id FROM review_cards ORDER BY id")? {
        let (record_id,question,answer):(i64,Option<String>,Option<String>)=tx.query_row("SELECT c.vocabulary_id,g.question,g.answer FROM review_cards c LEFT JOIN grammar_cards g ON g.card_id=c.id WHERE c.id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let progress = tx
            .query_row(
                "SELECT state FROM review_progress WHERE card_id=?1",
                [id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(|s| crate::sync_history::card_state(&serde_json::from_str(&s)?))
            .transpose()?;
        let entity = sync::sync_identity(tx, EntityKind::Card, id)?;
        let conflict_paused=tx.prepare("SELECT 1 FROM sync_conflicts WHERE status='open' AND conflict_kind='card_progress' AND entity_kind='card' AND entity_sync_id=?1")?.exists([&entity.sync_id])?;
        records.push(SnapshotRecord::Card(wire::SnapshotCard {
            entity,
            record: sync::card_record(tx, id)?,
            question,
            answer,
            paused: crate::review_paused(tx, record_id)? || conflict_paused,
            progress,
        }));
    }
    for sql in [
        "SELECT record_json FROM sync_review_history ORDER BY rowid",
        "SELECT record_json FROM sync_retained_usage ORDER BY usage_id",
    ] {
        let json = tx
            .prepare(sql)?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for row in json {
            records.push(if sql.contains("sync_retained_usage") {
                SnapshotRecord::RetainedReviewUsage(serde_json::from_str(&row)?)
            } else {
                serde_json::from_str(&row)?
            });
        }
    }
    records.extend(
        crate::deleted_grammar_operations(tx)?
            .into_iter()
            .map(SnapshotRecord::DeletedGrammarOperation),
    );
    let tombstones=tx.prepare("SELECT entity_kind,sync_id,generation,deleted_by_op,deleted_at,context_json FROM sync_tombstones ORDER BY entity_kind,sync_id,generation")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?,r.get::<_,Option<String>>(5)?)))?.collect::<Result<Vec<_>,_>>()?;
    for (kind, id, generation, op, at, context) in tombstones {
        records.push(SnapshotRecord::SyncTombstone(wire::SyncTombstone {
            entity_kind: sync::convert(&kind)?,
            sync_id: id,
            generation: Counter(generation as u64),
            deleted_by_op: op,
            deleted_at: Timestamp(at),
            context: context.map(|s| serde_json::from_str(&s)).transpose()?,
        }));
    }
    let conflicts=tx.prepare("SELECT conflict_id,conflict_kind,entity_kind,entity_sync_id,base_json,branch_a_json,branch_b_json,entity_json FROM sync_conflicts WHERE status='open' ORDER BY conflict_id")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,Option<String>>(4)?,r.get::<_,String>(5)?,r.get::<_,String>(6)?,r.get::<_,Option<String>>(7)?)))?.collect::<Result<Vec<_>,_>>()?;
    for (id, kind, entity_kind, sync_id, base, a, b, entity_json) in conflicts {
        let (generation,parent):(i64,Option<String>)=tx.query_row("SELECT generation,parent_op_id FROM sync_entity_identities WHERE entity_kind=?1 AND sync_id=?2",params![entity_kind,sync_id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.unwrap_or((1,None));
        let entity = entity_json
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or(EntityIdentity {
                entity_kind: sync::convert(&entity_kind)?,
                sync_id,
                generation: Counter(generation as u64),
                parent_op_id: parent,
            });
        records.push(SnapshotRecord::Conflict(wire::SnapshotConflict {
            conflict_id: id,
            conflict_kind: sync::convert(&kind)?,
            entity,
            base: base.map(|s| serde_json::from_str(&s)).transpose()?,
            branch_a: serde_json::from_str(&a)?,
            branch_b: serde_json::from_str(&b)?,
        }));
    }
    records.extend(
        sync::scheduling_settings(tx)?
            .into_iter()
            .map(SnapshotRecord::Settings),
    );
    let aliases=tx.prepare("SELECT entity_kind,alias_sync_id,canonical_sync_id,generation FROM sync_identity_aliases ORDER BY entity_kind,alias_sync_id")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?)))?.collect::<Result<Vec<_>,_>>()?;
    for (kind, alias, canonical, generation) in aliases {
        records.push(SnapshotRecord::IdentityAlias(wire::IdentityAlias {
            entity_kind: sync::convert(&kind)?,
            alias_sync_id: alias,
            canonical_sync_id: canonical,
            generation: Counter(generation as u64),
        }));
    }
    // Validate complete typed rows before any caller can publish the view.
    for record in &records {
        wire::encode_json(record).map_err(sync::protocol_error)?;
    }
    Ok(records)
}

pub struct StagedSyncCheckpoint {
    database: Connection,
    records: Vec<SnapshotRecord>,
}

impl StagedSyncCheckpoint {
    pub(crate) fn into_connection(self) -> Connection {
        self.database
    }

    pub fn connection(&self) -> &Connection {
        &self.database
    }
    pub fn records(&self) -> &[SnapshotRecord] {
        &self.records
    }
}

pub enum CheckpointActivation {
    Installed,
    ReconciliationRequired {
        checkpoint: Box<StagedSyncCheckpoint>,
        local_outbox: Vec<wire::OplogRecord>,
    },
}

/// Invalid relations fail in isolation; the caller's active database is never opened here.
pub fn stage_sync_checkpoint(
    checkpoint: &wire::VerifiedCheckpoint,
) -> Result<StagedSyncCheckpoint, StorageError> {
    stage_sync_records(checkpoint.records(), crate::SnapshotIdentities::default())
}

pub(crate) fn stage_sync_records(
    records: &[SnapshotRecord],
    identities: crate::SnapshotIdentities,
) -> Result<StagedSyncCheckpoint, StorageError> {
    let database = Connection::open_in_memory()?;
    crate::initialize(&database)?;
    let tx = rusqlite::Transaction::new_unchecked(&database, TransactionBehavior::Immediate)?;
    crate::preserve_learning_identities(&tx, identities)?;
    crate::sync_checkpoint_import::install_records(&tx, records)?;
    tx.commit()?;
    Ok(StagedSyncCheckpoint {
        database,
        records: records.to_vec(),
    })
}

/// Installation is atomic and empty-only. Existing learning or pending writes require S2 reconciliation.
pub fn activate_sync_checkpoint(
    connection: &mut Connection,
    checkpoint: StagedSyncCheckpoint,
) -> Result<CheckpointActivation, StorageError> {
    let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let local_outbox = sync::sync_outbox(&tx)?;
    if !sync_local_is_empty(&tx)? {
        return Ok(CheckpointActivation::ReconciliationRequired {
            checkpoint: Box::new(checkpoint),
            local_outbox,
        });
    }
    crate::sync_checkpoint_import::install_records(&tx, &checkpoint.records)?;
    tx.commit()?;
    Ok(CheckpointActivation::Installed)
}

pub fn sync_local_is_empty(db: &Connection) -> Result<bool, StorageError> {
    Ok(!db.prepare("SELECT 1 FROM vocabulary UNION ALL SELECT 1 FROM learning_categories UNION ALL SELECT 1 FROM review_cards UNION ALL SELECT 1 FROM retained_review_usage UNION ALL SELECT 1 FROM deleted_grammar_operations UNION ALL SELECT 1 FROM sync_tombstones UNION ALL SELECT 1 FROM sync_review_history UNION ALL SELECT 1 FROM sync_outbox UNION ALL SELECT 1 FROM review_batches LIMIT 1")?.exists([])?)
}
