use super::*;

fn checkpoint_op(
    header: &wire::SnapshotHeader,
    e: &EntityIdentity,
    operation: Operation,
) -> OplogRecord {
    OplogRecord {
        protocol_version: 1,
        dataset_id: header.metadata.dataset_id.clone(),
        epoch: header.metadata.epoch,
        replica_id: header.metadata.created_by_replica.clone(),
        seq: wire::Counter(1),
        op_id: e
            .parent_op_id
            .clone()
            .unwrap_or_else(|| format!("checkpoint-{}-{}", header.checkpoint_id, e.sync_id)),
        tx_group_id: header.checkpoint_id.clone(),
        entity: Some(EntityIdentity {
            parent_op_id: None,
            ..e.clone()
        }),
        created_at: header.metadata.created_at.clone(),
        operation,
    }
}

fn apply_checkpoint_content(
    tx: &Connection,
    header: &wire::SnapshotHeader,
    entity: &EntityIdentity,
    operation: Operation,
) -> Result<(), StorageError> {
    // An unedited checkpoint baseline cannot replace a local content version.
    if entity.parent_op_id.is_none()
        && sync_engine::sync_local_id(tx, entity.entity_kind, &entity.sync_id)?.is_some()
    {
        return Ok(());
    }
    let op = checkpoint_op(header, entity, operation);
    sync_engine::apply_operation(tx, &op)?;
    if entity.parent_op_id.is_none()
        && let Some(id) = sync_engine::sync_local_id(tx, entity.entity_kind, &entity.sync_id)?
    {
        // A checkpoint placeholder is not a content operation.
        tx.execute(
            "UPDATE sync_entity_identities SET parent_op_id=NULL WHERE entity_kind=?1 AND local_id=?2 AND parent_op_id=?3",
            params![sync::kind_key(entity.entity_kind), id, op.op_id],
        )?;
    }
    Ok(())
}

/// Reconciles the validated isolated checkpoint into the active SQLite transaction without removing local outbox.
pub fn reconcile_sync_checkpoint(
    db: &mut Connection,
    checkpoint: StagedSyncCheckpoint,
) -> Result<(), StorageError> {
    let rows = checkpoint.records();
    let SnapshotRecord::Header(header) = &rows[0] else {
        return Err(invalid("Checkpoint has no header"));
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let state = sync::sync_state(&tx)?;
    if state.dataset_id != header.metadata.dataset_id || state.epoch != header.metadata.epoch {
        sync_engine::bind_dataset_in_transaction(
            &tx,
            &header.metadata.dataset_id,
            header.metadata.epoch,
        )?;
    }
    tx.execute(
        "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
        [],
    )?;
    seed_local_records(&tx, rows)?;
    for row in rows {
        if let SnapshotRecord::SyncTombstone(t) = row {
            let e = EntityIdentity {
                entity_kind: t.entity_kind,
                sync_id: t.sync_id.clone(),
                generation: t.generation,
                parent_op_id: None,
            };
            let operation = match t.entity_kind {
                EntityKind::Category => Operation::CategoryDelete(wire::DeleteCategory {
                    deleted_at: t.deleted_at,
                }),
                EntityKind::Grammar => Operation::GrammarDelete(wire::DeleteRecord {
                    deleted_at: t.deleted_at,
                    retained_review_usage: vec![],
                    deleted_grammar_operations: vec![],
                }),
                EntityKind::Vocabulary => Operation::VocabDelete(wire::DeleteRecord {
                    deleted_at: t.deleted_at,
                    retained_review_usage: vec![],
                    deleted_grammar_operations: vec![],
                }),
                EntityKind::Card => {
                    sync_apply::tombstone(&tx, &e, &t.deleted_by_op, t.deleted_at.0)?;
                    continue;
                }
            };
            sync_apply::apply(
                &tx,
                &OplogRecord {
                    op_id: t.deleted_by_op.clone(),
                    ..checkpoint_op(header, &e, operation)
                },
            )?;
        }
    }
    for row in rows {
        match row {
            SnapshotRecord::Vocabulary(r) => {
                apply_checkpoint_content(
                    &tx,
                    header,
                    &r.entity,
                    Operation::VocabUpsert(Box::new(r.content.clone())),
                )?;
                pause(&tx, &r.entity, r.review_paused)?;
            }
            SnapshotRecord::Grammar(r) => {
                apply_checkpoint_content(
                    &tx,
                    header,
                    &r.entity,
                    Operation::GrammarUpsert(r.content.clone()),
                )?;
                pause(&tx, &r.entity, r.review_paused)?;
            }
            SnapshotRecord::Category(r) => {
                apply_checkpoint_content(
                    &tx,
                    header,
                    &r.entity,
                    Operation::CategoryCreate(r.content.clone()),
                )?;
            }
            SnapshotRecord::IdentityAlias(r) => {
                tx.execute("INSERT INTO sync_identity_aliases(entity_kind,alias_sync_id,canonical_sync_id,generation) VALUES(?1,?2,?3,?4) ON CONFLICT DO NOTHING",params![sync::kind_key(r.entity_kind),r.alias_sync_id,r.canonical_sync_id,sync::sql_counter(r.generation.0)?])?;
            }
            _ => {}
        }
    }
    let mut conflicted = std::collections::HashSet::new();
    for row in rows {
        match row {
            SnapshotRecord::Membership(c) => {
                let e = EntityIdentity {
                    entity_kind: EntityKind::Category,
                    sync_id: c.category_sync_id.clone(),
                    generation: wire::Counter(1),
                    parent_op_id: None,
                };
                sync_apply::apply(
                    &tx,
                    &checkpoint_op(header, &e, Operation::CategorySetMembership(c.clone())),
                )?;
            }
            SnapshotRecord::Card(c) => {
                if sync_apply::is_deleted(&tx, &c.entity)? {
                    continue;
                }
                sync_apply::apply(
                    &tx,
                    &checkpoint_op(header, &c.entity, Operation::CardEnsure(c.record.clone())),
                )?;
                let id = sync_engine::sync_local_id(&tx, EntityKind::Card, &c.entity.sync_id)?
                    .ok_or_else(|| invalid("Missing checkpoint card"))?;
                if let (Some(question), Some(answer)) = (&c.question, &c.answer) {
                    let record = sync_engine::sync_local_id(
                        &tx,
                        EntityKind::Grammar,
                        &c.record.record_sync_id,
                    )?
                    .ok_or_else(|| invalid("Missing grammar owner"))?;
                    let e = sync::sync_identity(&tx, EntityKind::Grammar, record)?;
                    sync_engine::apply_operation(
                        &tx,
                        &checkpoint_op(
                            header,
                            &e,
                            Operation::GrammarUpsertCard(wire::GrammarCardContent {
                                card_sync_id: c.entity.sync_id.clone(),
                                question: question.clone(),
                                answer: answer.clone(),
                            }),
                        ),
                    )?;
                }
                if let Some(incoming) = &c.progress {
                    let existing: Option<String> = tx
                        .query_row(
                            "SELECT state FROM review_progress WHERE card_id=?1",
                            [id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if let Some(existing) = existing {
                        let current =
                            crate::sync_history::card_state(&serde_json::from_str(&existing)?)?;
                        let identity = sync::sync_identity(&tx, EntityKind::Card, id)?;
                        let local_history = crate::sync_card_history(&tx, &identity.sync_id)?;
                        let mut local_heads = local_history
                            .iter()
                            .filter_map(|r| match r {
                                SnapshotRecord::Rating(r) if r.active => Some(r.op_id.clone()),
                                SnapshotRecord::Undo(r) if r.active => Some(r.op_id.clone()),
                                _ => None,
                            })
                            .collect::<Vec<_>>();
                        let mut remote_heads = rows
                            .iter()
                            .filter_map(|r| match r {
                                SnapshotRecord::Rating(r)
                                    if r.card_sync_id == c.entity.sync_id && r.active =>
                                {
                                    Some(r.op_id.clone())
                                }
                                SnapshotRecord::Undo(r)
                                    if r.card_sync_id == c.entity.sync_id && r.active =>
                                {
                                    Some(r.op_id.clone())
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>();
                        local_heads.sort();
                        remote_heads.sort();
                        if current != *incoming || local_heads != remote_heads {
                            let identity = sync::sync_identity(&tx, EntityKind::Card, id)?;
                            let mut ids = local_heads;
                            let mut remote = remote_heads;
                            if let Some(head) = &identity.parent_op_id {
                                ids.retain(|id| id != head);
                                ids.insert(0, head.clone());
                            }
                            if let Some(head) = &c.entity.parent_op_id {
                                remote.retain(|id| id != head);
                                remote.insert(0, head.clone());
                            }
                            sync_engine::create_conflict(
                                &tx,
                                &identity,
                                wire::ConflictKind::CardProgress,
                                None,
                                wire::ConflictBranch {
                                    op_ids: if ids.is_empty() {
                                        vec![identity.parent_op_id.clone().unwrap_or_else(|| {
                                            format!("baseline-{}", identity.sync_id)
                                        })]
                                    } else {
                                        ids
                                    },
                                    value: wire::ConflictValue::CardProgress(current),
                                },
                                wire::ConflictBranch {
                                    op_ids: if remote.is_empty() {
                                        vec![c.entity.parent_op_id.clone().unwrap_or_else(|| {
                                            format!("baseline-{}", c.entity.sync_id)
                                        })]
                                    } else {
                                        remote
                                    },
                                    value: wire::ConflictValue::CardProgress(incoming.clone()),
                                },
                            )?;
                            conflicted.insert(c.entity.sync_id.clone());
                        }
                    } else {
                        sync_apply::progress(&tx, id, incoming)?;
                        sync_engine::set_identity(
                            &tx,
                            id,
                            &c.entity,
                            c.entity
                                .parent_op_id
                                .as_deref()
                                .unwrap_or(&header.checkpoint_id),
                        )?;
                    }
                }
            }
            _ => {}
        }
    }
    for row in rows {
        match row {
            SnapshotRecord::Rating(r) => {
                if !tx
                    .prepare("SELECT 1 FROM sync_review_history WHERE op_id=?1")?
                    .exists([&r.op_id])?
                {
                    let mut row = r.clone();
                    if conflicted.contains(&r.card_sync_id) {
                        row.active = false;
                    }
                    crate::sync_history::store(&tx, &r.op_id, &SnapshotRecord::Rating(row))?;
                }
            }
            SnapshotRecord::Undo(r) => {
                if !tx
                    .prepare("SELECT 1 FROM sync_review_history WHERE op_id=?1")?
                    .exists([&r.op_id])?
                {
                    let mut row = r.clone();
                    if conflicted.contains(&r.card_sync_id) {
                        row.active = false;
                    }
                    crate::sync_history::store(&tx, &r.op_id, &SnapshotRecord::Undo(row))?;
                }
            }
            SnapshotRecord::RetainedReviewUsage(u) => crate::sync_history::store_usage(&tx, u)?,
            SnapshotRecord::DeletedGrammarOperation(o) => {
                tx.execute("INSERT INTO deleted_grammar_operations(operation) VALUES(?1) ON CONFLICT DO NOTHING",[o])?;
            }
            SnapshotRecord::Settings(s) => sync_apply::setting(&tx, s)?,
            SnapshotRecord::Conflict(c) => sync_engine::create_conflict(
                &tx,
                &c.entity,
                c.conflict_kind,
                c.base.clone(),
                c.branch_a.clone(),
                c.branch_b.clone(),
            )?,
            _ => {}
        }
    }
    for row in rows {
        if let SnapshotRecord::Card(c) = row {
            sync_apply::project_history(&tx, &c.entity.sync_id)?;
        }
    }
    sync_apply::project_usage(&tx)?;
    for (replica, seq) in &header.covered_frontier {
        tx.execute("INSERT INTO sync_remote_frontiers(replica_id,max_contiguous_seq,commit_id) VALUES(?1,?2,?3) ON CONFLICT(replica_id) DO UPDATE SET max_contiguous_seq=MAX(max_contiguous_seq,excluded.max_contiguous_seq),commit_id=excluded.commit_id",params![replica,sync::sql_counter(seq.0)?,header.checkpoint_id])?;
    }
    tx.execute("UPDATE sync_state SET last_checkpoint_id=?1,created_at=?2,created_by_replica=?3 WHERE id=1",params![header.checkpoint_id,header.metadata.created_at,header.metadata.created_by_replica])?;
    crate::validate_learning_database(&tx)?;
    sync_engine::seed_baselines(&tx, rows)?;
    tx.commit()?;
    Ok(())
}

fn seed_local_records(tx: &Connection, checkpoint: &[SnapshotRecord]) -> Result<(), StorageError> {
    let remote_heads = checkpoint
        .iter()
        .filter_map(|row| match row {
            SnapshotRecord::Vocabulary(r) => Some(&r.entity),
            SnapshotRecord::Grammar(r) => Some(&r.entity),
            SnapshotRecord::Category(r) => Some(&r.entity),
            _ => None,
        })
        .map(|entity| {
            (
                sync::kind_key(entity.entity_kind),
                entity.sync_id.as_str(),
                entity.generation.0,
                entity.parent_op_id.as_deref(),
            )
        })
        .collect::<std::collections::HashSet<_>>();
    let state = sync::sync_state(tx)?;
    let records = crate::sync_checkpoint::capture_sync_checkpoint(tx, &state.dataset_id)?;
    let journal = tx.prepare("SELECT record_json FROM sync_operation_records WHERE record_json IS NOT NULL UNION ALL SELECT payload_json FROM sync_outbox")?
        .query_map([], |r| r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?;
    let mut content = std::collections::HashSet::new();
    for json in journal {
        let op = sync::decode_local_operation(&json)?;
        if op.dataset_id == state.dataset_id
            && matches!(
                op.operation,
                Operation::VocabUpsert(_)
                    | Operation::GrammarUpsert(_)
                    | Operation::CategoryCreate(_)
                    | Operation::CategoryRename(_)
            )
            && let Some(entity) = op.entity
        {
            content.insert((sync::kind_key(entity.entity_kind), entity.sync_id));
        }
    }
    let mut seeded = std::collections::HashSet::new();
    for row in &records {
        let (entity, operation, paused) = match row {
            SnapshotRecord::Vocabulary(r) => (
                r.entity.clone(),
                Operation::VocabUpsert(Box::new(r.content.clone())),
                Some(Operation::VocabSetPaused(wire::Paused {
                    paused: r.review_paused,
                })),
            ),
            SnapshotRecord::Grammar(r) => (
                r.entity.clone(),
                Operation::GrammarUpsert(r.content.clone()),
                Some(Operation::GrammarSetPaused(wire::Paused {
                    paused: r.review_paused,
                })),
            ),
            SnapshotRecord::Category(r) => (
                r.entity.clone(),
                Operation::CategoryCreate(r.content.clone()),
                None,
            ),
            _ => continue,
        };
        // A shared checkpoint version does not need a new local content operation.
        if content.contains(&(sync::kind_key(entity.entity_kind), entity.sync_id.clone()))
            || remote_heads.contains(&(
                sync::kind_key(entity.entity_kind),
                entity.sync_id.as_str(),
                entity.generation.0,
                entity.parent_op_id.as_deref(),
            ))
        {
            continue;
        }
        tx.execute(
            "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
            [],
        )?;
        seeded.insert(entity.sync_id.clone());
        let op = sync::enqueue_identified(tx, Some(entity), operation)?;
        if let Some(paused) = paused {
            sync::enqueue_identified(
                tx,
                op.entity.map(|e| EntityIdentity {
                    parent_op_id: Some(op.op_id),
                    ..e
                }),
                paused,
            )?;
        }
    }
    for row in &records {
        match row {
            SnapshotRecord::Card(c)
                if seeded.contains(&c.record.record_sync_id)
                    || !known_local_operation(tx, c.entity.parent_op_id.as_deref())? =>
            {
                tx.execute(
                    "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
                    [],
                )?;
                sync::enqueue_identified(
                    tx,
                    Some(c.entity.clone()),
                    Operation::CardEnsure(c.record.clone()),
                )?;
                if let (Some(question), Some(answer)) = (&c.question, &c.answer) {
                    let id = sync_engine::sync_local_id(
                        tx,
                        EntityKind::Grammar,
                        &c.record.record_sync_id,
                    )?
                    .ok_or_else(|| invalid("Missing legacy card record"))?;
                    sync::enqueue(
                        tx,
                        Some(id),
                        Operation::GrammarUpsertCard(wire::GrammarCardContent {
                            card_sync_id: c.entity.sync_id.clone(),
                            question: question.clone(),
                            answer: answer.clone(),
                        }),
                    )?;
                }
            }
            SnapshotRecord::Membership(m)
                if seeded.contains(&m.record_sync_id) || seeded.contains(&m.category_sync_id) =>
            {
                tx.execute(
                    "UPDATE sync_state SET write_group_id=lower(hex(randomblob(16))) WHERE id=1",
                    [],
                )?;
                let id = sync_engine::sync_local_id(tx, EntityKind::Category, &m.category_sync_id)?
                    .ok_or_else(|| invalid("Missing legacy category"))?;
                sync::enqueue(tx, Some(id), Operation::CategorySetMembership(m.clone()))?;
            }
            _ => {}
        }
    }
    tx.execute("UPDATE sync_state SET write_group_id=NULL WHERE id=1", [])?;
    Ok(())
}

fn known_local_operation(tx: &Connection, op: Option<&str>) -> Result<bool, StorageError> {
    let Some(op) = op else {
        return Ok(false);
    };
    Ok(tx.prepare("SELECT 1 FROM sync_operation_records WHERE op_id=?1 AND record_json IS NOT NULL AND json_extract(record_json,'$.dataset_id')=(SELECT dataset_id FROM sync_state WHERE id=1) UNION ALL SELECT 1 FROM sync_outbox WHERE op_id=?1 AND json_extract(payload_json,'$.dataset_id')=(SELECT dataset_id FROM sync_state WHERE id=1)")?.exists([op])?)
}

fn pause(db: &Connection, e: &EntityIdentity, paused: bool) -> Result<(), StorageError> {
    if paused && let Some(id) = sync_engine::sync_local_id(db, e.entity_kind, &e.sync_id)? {
        db.execute(
            "INSERT INTO review_paused(vocabulary_id) VALUES(?1) ON CONFLICT DO NOTHING",
            [id],
        )?;
    }
    Ok(())
}
