use crate::{StorageError, SyncError, SyncReport, SyncStatus, sync};
use lexique_sync::{self as wire, ProtocolRecord};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

const MEMBERSHIP: &str = "sync-replica-membership";
const ACKS: &str = "sync-replica-acks";
pub(crate) const RECONFIGURATION: &str = "sync-reconfiguration";

pub fn sync_reconfiguration(
    db: &Connection,
) -> Result<Option<wire::MembershipTransition>, StorageError> {
    read(db, RECONFIGURATION)
}

pub fn clear_sync_membership_state(db: &Connection) -> Result<(), StorageError> {
    db.execute(
        "DELETE FROM app_metadata WHERE key IN (?1,?2,?3,?4)",
        params![
            RECONFIGURATION,
            MEMBERSHIP,
            ACKS,
            format!("sync-known-replicas:{}", sync::sync_state(db)?.dataset_id)
        ],
    )?;
    db.execute("DELETE FROM sync_verified_commits", [])?;
    db.execute("UPDATE sync_state SET epoch=1 WHERE id=1", [])?;
    Ok(())
}

fn read<T: serde::de::DeserializeOwned>(
    db: &Connection,
    key: &str,
) -> Result<Option<T>, StorageError> {
    let json: Option<String> = db
        .query_row("SELECT value FROM app_metadata WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()?;
    json.map(|j| serde_json::from_str(&j).map_err(Into::into))
        .transpose()
}
fn save(db: &Connection, key: &str, value: &impl serde::Serialize) -> Result<(), StorageError> {
    db.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,serde_json::to_string(value)?])?;
    Ok(())
}
pub fn sync_membership(
    db: &Connection,
) -> Result<Option<wire::MembershipTransition>, StorageError> {
    read(db, MEMBERSHIP)
}
pub fn sync_replica_roster(db: &Connection) -> Result<Vec<wire::ReplicaSummary>, StorageError> {
    let state = sync::sync_state(db)?;
    let mut known = read::<Vec<String>>(db, &format!("sync-known-replicas:{}", state.dataset_id))?
        .unwrap_or_default();
    known.push(state.replica_id);
    let creator: String = db.query_row(
        "SELECT created_by_replica FROM sync_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    known.push(creator);
    let receipts = db
        .prepare("SELECT manifest_json FROM sync_verified_commits")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for json in receipts {
        known.push(
            wire::decode_current_json::<wire::CommitManifest>(json.as_bytes())
                .map_err(sync::protocol_error)?
                .replica_id,
        );
    }
    Ok(wire::replica_roster(
        known,
        &read::<Vec<wire::ReplicaAck>>(db, ACKS)?.unwrap_or_default(),
        sync_membership(db)?.as_ref(),
    ))
}

pub(crate) async fn transitions<R: wire::RemoteSyncStore>(
    remote: &R,
    all: &[wire::RemoteObject],
) -> Result<Vec<wire::MembershipTransition>, SyncError<R::Error>> {
    let mut nodes = Vec::new();
    for file in all.iter().filter(|f| f.path.starts_with("commits/")) {
        let bytes = remote
            .get(&file.path, wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(SyncError::Remote)?;
        let value: serde_json::Value = match serde_json::from_slice(&bytes) {
            Ok(value) => value,
            Err(error) if error.is_eof() => continue,
            Err(error) => return Err(wire::ProtocolError::Json(error).into()),
        };
        if value.get("checkpoint").is_some() {
            let node: wire::MembershipTransition = wire::decode_current_json(bytes.as_slice())?;
            if file.path != format!("commits/{}.json", node.commit_id) {
                return Err(wire::ProtocolError::Invalid("Membership path mismatch".into()).into());
            }
            nodes.push(node);
        } else if value
            .get("protocol_version")
            .and_then(|v| v.as_u64())
            .is_some_and(|v| v > 2)
        {
            return Err(wire::ProtocolError::UnsupportedVersion(
                value["protocol_version"].as_u64().unwrap(),
            )
            .into());
        }
    }
    Ok(nodes)
}

pub(crate) async fn prepare<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    all: &[wire::RemoteObject],
    metadata: &mut wire::DatasetMetadata,
) -> Result<Option<SyncReport>, SyncError<R::Error>> {
    let nodes = transitions(remote, all).await?;
    let selected = wire::select_membership(&metadata.dataset_id, &nodes)?;
    let mut acks = Vec::new();
    for file in all.iter().filter(|f| f.path.starts_with("acks/")) {
        let bytes = remote
            .get(&file.path, wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(SyncError::Remote)?;
        let ack: wire::ReplicaAck = wire::decode_current_json(bytes.as_slice())?;
        if ack.dataset_id != metadata.dataset_id || file.path != ack.path() {
            return Err(wire::ProtocolError::Invalid(
                "Replica acknowledgment identity mismatch".into(),
            )
            .into());
        }
        acks.push(ack);
    }
    let mut known: std::collections::BTreeSet<_> = sync_replica_roster(db)?
        .into_iter()
        .map(|r| r.replica_id)
        .collect();
    known.extend(
        acks.iter()
            .filter(|a| a.epoch == metadata.epoch)
            .map(|a| a.replica_id.clone()),
    );
    save(
        db,
        &format!("sync-known-replicas:{}", metadata.dataset_id),
        &known,
    )?;
    save(db, ACKS, &acks)?;
    if let Some(node) = selected {
        let state = sync::sync_state(db)?;
        let installed: bool = db.query_row(
            "SELECT last_checkpoint_id IS NOT NULL FROM sync_state WHERE id=1",
            [],
            |r| r.get(0),
        )?;
        if node.retired_replicas.contains(&state.replica_id)
            || (state.dataset_id == metadata.dataset_id
                && state.epoch < node.epoch
                && installed
                && !node.active_replicas.contains(&state.replica_id))
        {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            save(&tx, RECONFIGURATION, node)?;
            save(&tx, MEMBERSHIP, node)?;
            tx.execute(
                "UPDATE sync_state SET status='replica_retired' WHERE id=1",
                [],
            )?;
            tx.commit()?;
            return Ok(Some(crate::sync_remote::report(
                db,
                SyncStatus::ReplicaRetired,
                0,
                0,
                Some(format!(
                    "Cloud epoch {} retired this replica. Local learning and pending edits were retained; reconnect with a new identity.",
                    node.epoch
                )),
            )?));
        }
        if state.epoch < node.epoch {
            let boundary = nodes
                .iter()
                .find(|edge| edge.previous_epoch == state.epoch)
                .ok_or_else(|| {
                    wire::ProtocolError::IncompleteBatch(
                        "Membership epoch chain is incomplete".into(),
                    )
                })?;
            let beyond_checkpoint = crate::sync_frontier(db)?.iter().any(|(r, s)| {
                *r != state.replica_id
                    && *s
                        > boundary
                            .previous_frontier
                            .get(r)
                            .copied()
                            .unwrap_or_default()
            });
            if beyond_checkpoint {
                return Ok(Some(crate::sync_remote::report(db,SyncStatus::MembershipChanged,0,0,Some("Membership changed beyond the available checkpoint. Learning and edits were retained.".into()))?));
            }
            let objects =
                match crate::sync_download::read_objects(remote, &node.checkpoint, all, false)
                    .await?
                {
                    crate::sync_download::ReadResult::Complete(objects) => objects,
                    crate::sync_download::ReadResult::Incomplete(detail) => {
                        return Ok(Some(crate::sync_remote::report(
                            db,
                            SyncStatus::WaitingForCompleteBatch,
                            0,
                            0,
                            Some(detail),
                        )?));
                    }
                    crate::sync_download::ReadResult::Invalid(detail) => {
                        return Err(wire::ProtocolError::Invalid(detail).into());
                    }
                };
            let verified = wire::verify_checkpoint(
                &node.checkpoint,
                &objects.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            )?;
            let mut records = verified.records().to_vec();
            // Reconcile the covered state at the current epoch; epoch installation is atomic below.
            if let wire::SnapshotRecord::Header(header) = &mut records[0] {
                header.metadata.epoch = state.epoch;
                header.covered_frontier = boundary.previous_frontier.clone();
            }
            let checkpoint = crate::sync_checkpoint::stage_sync_records(
                &records,
                crate::SnapshotIdentities::default(),
            )?;
            install(db, node, checkpoint, &boundary.previous_frontier)?;
        } else if state.epoch != node.epoch {
            return Err(wire::ProtocolError::Invalid(
                "Local membership epoch is ahead of remote".into(),
            )
            .into());
        }
        save(db, MEMBERSHIP, node)?;
        db.execute(
            "UPDATE sync_state SET created_at=?1,created_by_replica=?2 WHERE id=1",
            params![metadata.created_at, metadata.created_by_replica],
        )?;
        metadata.epoch = node.epoch;
    } else if sync::sync_state(db)?.epoch > 1 {
        return Err(wire::ProtocolError::Invalid(
            "Remote membership transition was removed".into(),
        )
        .into());
    }
    Ok(None)
}

fn install(
    db: &mut Connection,
    node: &wire::MembershipTransition,
    checkpoint: crate::StagedSyncCheckpoint,
    previous: &wire::Frontier,
) -> Result<(), StorageError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let state = sync::sync_state(&tx)?;
    let wire::SnapshotRecord::Header(header) = &checkpoint.records()[0] else {
        return Err(sync::invalid("Checkpoint has no header"));
    };
    if state.epoch != header.metadata.epoch || state.dataset_id != node.dataset_id {
        return Err(sync::invalid(
            "Local membership changed while preparing the checkpoint; retry synchronization",
        ));
    }
    crate::sync_connect::reconcile_in_transaction(&tx, &checkpoint)?;
    let pending = pending_operations(&tx, &state, previous)?;
    tx.execute("DELETE FROM sync_outbox", [])?;
    for table in [
        "sync_remote_frontiers",
        "sync_applied_ops",
        "sync_verified_commits",
        "sync_batches",
        "sync_upload_sessions",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
    }
    for (index, mut op) in pending.iter().cloned().enumerate() {
        op.protocol_version = 2;
        op.epoch = node.epoch;
        op.replica_id = state.replica_id.clone();
        op.seq = wire::Counter(index as u64 + 1);
        let json = sync::encode_local_operation(&op)?;
        let operation = serde_json::to_value(&op.operation)?;
        tx.execute("INSERT INTO sync_outbox(seq,replica_id,op_id,tx_group_id,op_type,entity_kind,entity_sync_id,payload_json,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)", params![sync::sql_counter(op.seq.0)?,op.replica_id,op.op_id,op.tx_group_id,operation["op_type"].as_str(),op.entity.as_ref().map(|e|sync::kind_key(e.entity_kind)),op.entity.as_ref().map(|e|&e.sync_id),json,op.created_at])?;
        tx.execute(
            "UPDATE sync_operation_records SET record_json=?1 WHERE op_id=?2",
            params![json, op.op_id],
        )?;
        tx.execute("UPDATE sync_review_history SET record_json=json_set(record_json,'$.payload.replica_id',?1,'$.payload.seq',?2) WHERE op_id=?3", params![op.replica_id,op.seq.0.to_string(),op.op_id])?;
    }
    tx.execute("UPDATE sync_state SET epoch=?1,next_seq=?2,last_checkpoint_id=?3,write_group_id=NULL,ops_since_checkpoint=?4,segments_since_checkpoint=0 WHERE id=1",params![node.epoch,sync::sql_counter(pending.len() as u64 + 1)?,node.commit_id,pending.len() as i64])?;
    tx.execute(
        "INSERT INTO sync_verified_commits(commit_id,manifest_json) VALUES(?1,?2)",
        params![
            node.commit_id,
            String::from_utf8(wire::encode_json(&node.checkpoint).map_err(sync::protocol_error)?)
                .expect("JSON UTF-8")
        ],
    )?;
    save(&tx, MEMBERSHIP, node)?;
    tx.commit()?;
    Ok(())
}

fn pending_operations(
    db: &Connection,
    state: &crate::SyncState,
    previous: &wire::Frontier,
) -> Result<Vec<wire::OplogRecord>, StorageError> {
    let journal = db
        .prepare("SELECT record_json FROM sync_operation_records WHERE record_json IS NOT NULL")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut pending = std::collections::BTreeMap::new();
    for json in journal {
        let op = sync::decode_local_operation(&json)?;
        if op.dataset_id == state.dataset_id
            && op.epoch == state.epoch
            && op.replica_id == state.replica_id
            && op.seq > previous.get(&op.replica_id).copied().unwrap_or_default()
        {
            pending.insert(op.op_id.clone(), op);
        }
    }
    for op in sync::sync_outbox(db)? {
        if op.epoch == state.epoch
            && op.seq > previous.get(&op.replica_id).copied().unwrap_or_default()
        {
            pending.insert(op.op_id.clone(), op);
        }
    }
    let mut pending = pending.into_values().collect::<Vec<_>>();
    pending.sort_by(|a, b| a.seq.cmp(&b.seq).then_with(|| a.op_id.cmp(&b.op_id)));
    Ok(pending)
}

pub(crate) async fn acknowledge<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    progressed: bool,
) -> Result<(), SyncError<R::Error>> {
    let state = sync::sync_state(db)?;
    let Some(json)=db.query_row("SELECT manifest_json FROM sync_verified_commits WHERE commit_id=(SELECT last_checkpoint_id FROM sync_state WHERE id=1)",[],|r|r.get::<_,String>(0)).optional()? else{return Ok(());};
    let manifest: wire::CommitManifest = wire::decode_current_json(json.as_bytes())?;
    let frontier = crate::sync_frontier(db)?;
    if manifest.epoch != state.epoch
        || manifest
            .covered_frontier
            .iter()
            .any(|(r, s)| frontier.get(r).copied().unwrap_or_default() < *s)
        || !crate::sync_conflicts(db)?.is_empty()
    {
        return Ok(());
    }
    let mut acks = read::<Vec<wire::ReplicaAck>>(db, ACKS)?.unwrap_or_default();
    if !progressed
        && acks.iter().any(|a| {
            a.replica_id == state.replica_id
                && a.epoch == state.epoch
                && a.checkpoint_id == manifest.commit_id
                && a.covered_frontier == manifest.covered_frontier
        })
    {
        return Ok(());
    }
    let now: String = db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
        r.get(0)
    })?;
    let first = acks
        .iter()
        .filter(|a| a.replica_id == state.replica_id)
        .map(|a| a.first_sync_at.clone())
        .min()
        .unwrap_or_else(|| now.clone());
    let ack = wire::ReplicaAck {
        protocol_version: if state.epoch > 1 { 2 } else { 1 },
        dataset_id: state.dataset_id,
        epoch: state.epoch,
        replica_id: state.replica_id,
        ack_id: db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?,
        checkpoint_id: manifest.commit_id,
        covered_frontier: manifest.covered_frontier,
        platform: if cfg!(target_os = "macos") {
            wire::ReplicaPlatform::Macos
        } else {
            wire::ReplicaPlatform::Windows
        },
        first_sync_at: first,
        last_sync_at: now,
    };
    let bytes = wire::encode_json(&ack)?;
    let path = ack.path();
    remote
        .put_immutable(&path, &bytes)
        .await
        .map_err(SyncError::Remote)?;
    if remote
        .get(&path, wire::MAX_LINE_BYTES + 1)
        .await
        .map_err(SyncError::Remote)?
        != bytes
    {
        return Err(wire::ProtocolError::HashMismatch.into());
    }
    acks.push(ack);
    save(db, ACKS, &acks)?;
    Ok(())
}

/// Explicit confirmation is required by both IPC and Web; this function never performs GC.
pub async fn retire_sync_replica<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    replica_id: &str,
    confirmed: bool,
) -> Result<wire::MembershipTransition, SyncError<R::Error>> {
    wire::validate_identity(replica_id)?;
    if !confirmed {
        return Err(crate::sync::invalid(
            "Confirm retirement and the required upgrade for older v1 clients",
        )
        .into());
    }
    let report = crate::synchronize(db, remote).await?;
    if report.status != SyncStatus::UpToDate || report.pending > 0 || report.conflicts > 0 {
        return Err(crate::sync::invalid(
            "Retirement requires complete catch-up, no pending operations and no conflicts",
        )
        .into());
    }
    let caught = crate::synchronize_with_upload(db, remote, false).await?;
    if caught.status != SyncStatus::UpToDate || caught.pending > 0 || caught.conflicts > 0 {
        return Err(crate::sync::invalid("Retirement catch-up did not complete").into());
    }
    let state = sync::sync_state(db)?;
    let roster = sync_replica_roster(db)?;
    if replica_id == state.replica_id
        || !roster
            .iter()
            .any(|r| r.replica_id == replica_id && r.active)
    {
        return Err(crate::sync::invalid("Choose another active replica to retire").into());
    }
    let before = crate::sync_remote::list_all(remote, "").await?;
    let known = db
        .prepare("SELECT commit_id FROM sync_verified_commits")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    let metadata = sync::sync_dataset_metadata(db)?;
    for file in before.iter().filter(|f| f.path.starts_with("commits/")) {
        if known
            .iter()
            .any(|id| file.path == format!("commits/{id}.json"))
        {
            continue;
        }
        match crate::sync_download::read_manifest(remote, &file.path, &metadata, false).await? {
            crate::sync_download::ReadResult::Complete(manifest)
                if manifest.epoch < state.epoch => {}
            _ => {
                return Err(wire::ProtocolError::IncompleteBatch(
                    "New visible commits require catch-up before retirement".into(),
                )
                .into());
            }
        }
    }
    let previous = sync_membership(db)?;
    let id: String = db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let epoch = state
        .epoch
        .checked_add(1)
        .ok_or_else(|| sync::invalid("Membership epoch overflow"))?;
    let mut records = crate::export_sync_checkpoint(db, &id)?;
    let wire::SnapshotRecord::Header(header) = &mut records[0] else {
        unreachable!()
    };
    let previous_frontier = header.covered_frontier.clone();
    header.metadata.protocol_version = 2;
    header.metadata.epoch = epoch;
    header.covered_frontier.clear();
    let mut chunks = vec![Vec::new()];
    for record in &records {
        let line = wire::encode_json(record)?;
        if chunks.last().unwrap().len() + line.len() > wire::MAX_CHECKPOINT_CHUNK_BYTES {
            chunks.push(Vec::new());
        }
        chunks.last_mut().unwrap().extend(line);
    }
    let objects = chunks
        .iter()
        .enumerate()
        .map(|(i, b)| wire::ObjectDescriptor {
            role: wire::ObjectRole::Snapshot,
            path: format!("snapshots/{id}-{i}.jsonl"),
            sha256: wire::sha256(b),
            bytes: b.len() as u32,
            record_count: b.iter().filter(|b| **b == b'\n').count() as u32,
            start_seq: None,
            end_seq: None,
        })
        .collect();
    let checkpoint = wire::CommitManifest {
        protocol_version: 2,
        dataset_id: state.dataset_id.clone(),
        epoch,
        commit_id: id.clone(),
        commit_type: wire::CommitType::Checkpoint,
        replica_id: state.replica_id,
        created_at: db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })?,
        parent_commit_ids: vec![],
        covered_frontier: Default::default(),
        objects,
        superseded_by: None,
    };
    let mut retired = previous
        .as_ref()
        .map(|m| m.retired_replicas.clone())
        .unwrap_or_default();
    retired.insert(replica_id.into());
    let node = wire::MembershipTransition {
        protocol_version: 2,
        dataset_id: state.dataset_id,
        epoch,
        commit_id: id,
        previous_epoch: state.epoch,
        parent_transition_id: previous.map(|m| m.commit_id),
        previous_frontier,
        active_replicas: roster
            .into_iter()
            .filter(|r| r.active && r.replica_id != replica_id)
            .map(|r| r.replica_id)
            .collect(),
        retired_replicas: retired,
        checkpoint,
    };
    node.validate()?;
    wire::verify_checkpoint(
        &node.checkpoint,
        &chunks.iter().map(Vec::as_slice).collect::<Vec<_>>(),
    )?;
    for (descriptor, bytes) in node.checkpoint.objects.iter().zip(&chunks) {
        remote
            .put_immutable(&descriptor.path, bytes)
            .await
            .map_err(SyncError::Remote)?;
        let actual = remote
            .get(&descriptor.path, wire::object_limit(descriptor.role))
            .await
            .map_err(SyncError::Remote)?;
        wire::verify_object(descriptor, &actual)?;
    }
    let current = crate::sync_remote::list_all(remote, "").await?;
    let commits = |all: &[wire::RemoteObject]| {
        all.iter()
            .filter(|f| f.path.starts_with("commits/"))
            .map(|f| f.path.clone())
            .collect::<std::collections::BTreeSet<_>>()
    };
    if commits(&before) != commits(&current) {
        return Err(wire::ProtocolError::IncompleteBatch(
            "Remote commits changed during retirement; synchronize and retry".into(),
        )
        .into());
    }
    let latest = sync::sync_state(db)?;
    if latest.next_seq != state.next_seq
        || latest.epoch != state.epoch
        || !crate::sync_conflicts(db)?.is_empty()
    {
        return Err(sync::invalid(
            "Local learning changed during retirement; synchronize and retry",
        )
        .into());
    }
    let json = wire::encode_json(&node)?;
    let path = format!("commits/{}.json", node.commit_id);
    remote
        .put_immutable(&path, &json)
        .await
        .map_err(SyncError::Remote)?;
    if remote
        .get(&path, wire::MAX_LINE_BYTES + 1)
        .await
        .map_err(SyncError::Remote)?
        != json
    {
        return Err(wire::ProtocolError::HashMismatch.into());
    }
    let visible = transitions(remote, &crate::sync_remote::list_all(remote, "").await?).await?;
    if wire::select_membership(&node.dataset_id, &visible)? != Some(&node) {
        return Err(wire::ProtocolError::MembershipFork.into());
    }
    if let wire::SnapshotRecord::Header(header) = &mut records[0] {
        header.metadata.epoch = node.previous_epoch;
        header.covered_frontier = node.previous_frontier.clone();
    }
    let staged =
        crate::sync_checkpoint::stage_sync_records(&records, crate::SnapshotIdentities::default())?;
    install(db, &node, staged, &node.previous_frontier)?;
    acknowledge(db, remote, true).await?;
    Ok(node)
}
