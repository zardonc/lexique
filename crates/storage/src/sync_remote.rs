use crate::{StorageError, sync};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use wire::{CommitManifest, CommitType, Counter, ObjectDescriptor, ObjectRole, RemoteSyncStore};

#[derive(Debug)]
pub enum SyncError<E> {
    Storage(StorageError),
    Protocol(wire::ProtocolError),
    Remote(E),
}
impl<E: std::fmt::Display> std::fmt::Display for SyncError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(e) => write!(f, "{e}"),
            Self::Protocol(e) => write!(f, "{e}"),
            Self::Remote(e) => write!(f, "Remote sync failed: {e}"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for SyncError<E> {}
impl<E> From<StorageError> for SyncError<E> {
    fn from(e: StorageError) -> Self {
        Self::Storage(e)
    }
}
impl<E> From<wire::ProtocolError> for SyncError<E> {
    fn from(e: wire::ProtocolError) -> Self {
        Self::Protocol(e)
    }
}
impl<E> From<rusqlite::Error> for SyncError<E> {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage(e.into())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SyncStatus {
    UpToDate,
    PendingUpload,
    WaitingForCompleteBatch,
    NeedsFirstConnect,
    Quarantined,
    ReplicaRetired,
    MembershipChanged,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    pub status: SyncStatus,
    pub applied: usize,
    pub published: usize,
    pub pending: usize,
    pub conflicts: usize,
    pub detail: Option<String>,
}

/// Retains the reserved remote object ID on its frozen batch.
pub fn retain_sync_batch_drive_id(
    db: &Connection,
    path: &str,
    file_id: &str,
) -> Result<(), StorageError> {
    if path.starts_with("commits/") {
        db.execute("UPDATE sync_batches SET commit_remote_file_id=?1 WHERE 'commits/'||commit_id||'.json'=?2", params![file_id, path])?;
    } else {
        db.execute("UPDATE sync_batches SET remote_file_id=?1 WHERE batch_id IN (SELECT b.batch_id FROM sync_batches b,json_each(b.manifest_json,?3) o WHERE json_extract(o.value,?4)=?2)", params![file_id, path, sync::JSON_OBJECTS, sync::JSON_OBJECT_PATH])?;
    }
    Ok(())
}

pub(crate) fn report(
    db: &Connection,
    status: SyncStatus,
    applied: usize,
    published: usize,
    detail: Option<String>,
) -> Result<SyncReport, StorageError> {
    let pending = db.query_row(
        "SELECT count(*) FROM sync_outbox WHERE published_at IS NULL",
        [],
        |r| r.get::<_, i64>(0),
    )? as usize;
    let status = if status == SyncStatus::UpToDate && pending > 0 {
        SyncStatus::PendingUpload
    } else {
        status
    };
    Ok(SyncReport {
        status,
        applied,
        published,
        pending,
        conflicts: crate::sync_conflicts(db)?.len(),
        detail,
    })
}
fn random_id(db: &Connection) -> Result<String, StorageError> {
    Ok(db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?)
}
fn now(db: &Connection) -> Result<String, StorageError> {
    Ok(
        db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
            r.get(0)
        })?,
    )
}

#[derive(Debug, Clone)]
pub struct FrozenSyncBatch {
    pub batch_id: String,
    pub manifest: CommitManifest,
    pub objects: Vec<Vec<u8>>,
}
fn frozen(db: &Connection, id: &str) -> Result<FrozenSyncBatch, StorageError> {
    let (json, snapshot): (Option<String>, Option<Vec<u8>>) = db.query_row(
        "SELECT manifest_json,snapshot_jsonl FROM sync_batches WHERE batch_id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let bytes = if let Some(snapshot) = snapshot {
        snapshot
    } else {
        let rows = db
            .prepare("SELECT payload_json FROM sync_outbox WHERE batch_id=?1 ORDER BY seq")?
            .query_map([id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let records = rows
            .iter()
            .map(|r| {
                wire::decode_current_json::<wire::OplogRecord>(r.as_bytes())
                    .map_err(sync::protocol_error)
            })
            .collect::<Result<Vec<_>, _>>()?;
        wire::encode_jsonl(&records, ObjectRole::Oplog).map_err(sync::protocol_error)?
    };
    let manifest: CommitManifest = if let Some(json) = json {
        wire::decode_current_json(json.as_bytes()).map_err(sync::protocol_error)?
    } else {
        let (start,end,count,len,hash,commit):(i64,i64,u32,u32,String,Option<String>)=db.query_row("SELECT start_seq,end_seq,record_count,byte_len,sha256,commit_id FROM sync_batches WHERE batch_id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
        let start = u64::try_from(start)
            .map_err(|_| StorageError::Invalid("Invalid frozen sequence".into()))?;
        let end = u64::try_from(end)
            .map_err(|_| StorageError::Invalid("Invalid frozen sequence".into()))?;
        if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(StorageError::Invalid("Invalid frozen hash".into()));
        }
        let replica: String = db.query_row(
            "SELECT replica_id FROM sync_outbox WHERE batch_id=?1 LIMIT 1",
            [id],
            |r| r.get(0),
        )?;
        let descriptor = ObjectDescriptor {
            role: ObjectRole::Oplog,
            path: format!("oplogs/{replica}/{start}-{end}-{}.jsonl", &hash[..16]),
            sha256: hash,
            bytes: len,
            record_count: count,
            start_seq: Some(Counter(start)),
            end_seq: Some(Counter(end)),
        };
        wire::verify_object(&descriptor, &bytes).map_err(sync::protocol_error)?;
        let mut frontier = crate::sync_frontier(db)?;
        frontier.insert(replica, Counter(end));
        let m = manifest(
            db,
            commit.unwrap_or_else(|| id.into()),
            CommitType::OplogBatch,
            frontier,
            vec![descriptor],
        )?;
        db.execute(
            "UPDATE sync_batches SET manifest_json=?1 WHERE batch_id=?2",
            params![
                String::from_utf8(wire::encode_json(&m).map_err(sync::protocol_error)?)
                    .expect("JSON is UTF-8"),
                id
            ],
        )?;
        m
    };
    let mut offset = 0;
    let mut objects = Vec::new();
    for descriptor in &manifest.objects {
        let end = offset + descriptor.bytes as usize;
        let chunk = bytes
            .get(offset..end)
            .ok_or_else(|| StorageError::Invalid("Frozen batch bytes are incomplete".into()))?;
        wire::verify_object(descriptor, chunk).map_err(sync::protocol_error)?;
        objects.push(chunk.to_vec());
        offset = end;
    }
    if offset != bytes.len() {
        return Err(StorageError::Invalid(
            "Frozen batch has trailing bytes".into(),
        ));
    }
    Ok(FrozenSyncBatch {
        batch_id: id.into(),
        manifest,
        objects,
    })
}
fn manifest(
    db: &Connection,
    id: String,
    kind: CommitType,
    frontier: wire::Frontier,
    objects: Vec<ObjectDescriptor>,
) -> Result<CommitManifest, StorageError> {
    let state = sync::sync_state(db)?;
    let receipts = db
        .prepare("SELECT manifest_json FROM sync_verified_commits ORDER BY commit_id")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let manifests = receipts
        .iter()
        .map(|j| {
            wire::decode_current_json::<CommitManifest>(j.as_bytes()).map_err(sync::protocol_error)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ancestors = manifests
        .iter()
        .flat_map(|m| &m.parent_commit_ids)
        .collect::<std::collections::HashSet<_>>();
    let parents = manifests
        .iter()
        .filter(|m| !ancestors.contains(&m.commit_id))
        .map(|m| m.commit_id.clone())
        .collect();
    Ok(CommitManifest {
        protocol_version: if state.epoch > 1 { 2 } else { 1 },
        dataset_id: state.dataset_id,
        epoch: state.epoch,
        commit_id: id,
        commit_type: kind,
        replica_id: state.replica_id,
        created_at: now(db)?,
        parent_commit_ids: parents,
        covered_frontier: frontier,
        objects,
        superseded_by: None,
    })
}
fn persist_batch(
    db: &Connection,
    id: &str,
    m: &CommitManifest,
    bytes: &[u8],
    start: u64,
    end: u64,
    snapshot: bool,
) -> Result<(), StorageError> {
    let json = String::from_utf8(wire::encode_json(m).map_err(sync::protocol_error)?)
        .expect("JSON is UTF-8");
    db.execute("INSERT INTO sync_batches(batch_id,start_seq,end_seq,record_count,byte_len,sha256,commit_id,state,manifest_json,snapshot_jsonl) VALUES(?1,?2,?3,?4,?5,?6,?1,'frozen',?7,?8)",params![id,sync::sql_counter(start)?,sync::sql_counter(end)?,sync::sql_counter(m.objects.iter().map(|o|u64::from(o.record_count)).sum::<u64>())?,bytes.len() as i64,wire::sha256(bytes),json,snapshot.then_some(bytes)])?;
    if !snapshot {
        db.execute(
            "UPDATE sync_outbox SET batch_id=?1 WHERE seq BETWEEN ?2 AND ?3 AND batch_id IS NULL AND replica_id=?4",
            params![id, sync::sql_counter(start)?, sync::sql_counter(end)?, m.replica_id],
        )?;
    }
    Ok(())
}

/// Freezes complete transaction groups in an IMMEDIATE transaction; later learning stays pending.
pub fn freeze_sync_batch(db: &mut Connection) -> Result<Option<FrozenSyncBatch>, StorageError> {
    freeze_through(db, u64::MAX)
}

fn freeze_through(
    db: &mut Connection,
    ceiling: u64,
) -> Result<Option<FrozenSyncBatch>, StorageError> {
    if let Some(id)=db.query_row("SELECT batch_id FROM sync_batches WHERE state IN ('frozen','uploading_object','uploading_commit') AND COALESCE(json_extract(manifest_json,?1),(SELECT replica_id FROM sync_outbox WHERE batch_id=sync_batches.batch_id LIMIT 1))=(SELECT replica_id FROM sync_state WHERE id=1) ORDER BY rowid LIMIT 1",[sync::JSON_REPLICA_ID],|r|r.get::<_,String>(0)).optional()? {return frozen(db,&id).map(Some);}
    let copied_pending = db.prepare("SELECT 1 FROM sync_outbox WHERE published_at IS NULL AND replica_id!=(SELECT replica_id FROM sync_state WHERE id=1) LIMIT 1")?.exists([])?;
    if copied_pending {
        // A checkpoint preserves source operations without publishing a former replica's sequence.
        return freeze_checkpoint(db).map(Some);
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ceiling = ceiling.min(i64::MAX as u64) as i64;
    let rows=tx.prepare("SELECT payload_json FROM sync_outbox WHERE batch_id IS NULL AND published_at IS NULL AND (replica_id!=(SELECT replica_id FROM sync_state WHERE id=1) OR seq<=?1) ORDER BY rowid")?.query_map([ceiling],|r|r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?;
    let mut records: Vec<wire::OplogRecord> = Vec::new();
    let mut size = 0;
    for row in rows {
        let op: wire::OplogRecord =
            wire::decode_current_json(row.as_bytes()).map_err(sync::protocol_error)?;
        if records
            .first()
            .is_some_and(|first| first.replica_id != op.replica_id)
        {
            break;
        }
        if records
            .last()
            .is_some_and(|last| last.tx_group_id != op.tx_group_id)
            && (records.len() >= 2000 || size >= 4 * 1024 * 1024)
        {
            break;
        }
        size += row.len() + 1;
        records.push(op);
    }
    if records.is_empty() {
        return Ok(None);
    }
    let bytes = wire::encode_jsonl(&records, ObjectRole::Oplog).map_err(sync::protocol_error)?;
    let start = records[0].seq;
    let end = records.last().unwrap().seq;
    let hash = wire::sha256(&bytes);
    let id = random_id(&tx)?;
    let descriptor = ObjectDescriptor {
        role: ObjectRole::Oplog,
        path: format!(
            "oplogs/{}/{}-{}-{}.jsonl",
            records[0].replica_id,
            start.0,
            end.0,
            &hash[..16]
        ),
        sha256: hash,
        bytes: bytes.len() as u32,
        record_count: records.len() as u32,
        start_seq: Some(start),
        end_seq: Some(end),
    };
    let mut frontier = crate::sync_frontier(&tx)?;
    let pending = tx.prepare("SELECT replica_id,min(seq)-1 FROM sync_outbox WHERE published_at IS NULL GROUP BY replica_id")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (replica, published) in pending {
        if let Some(sequence) = frontier.get_mut(&replica) {
            sequence.0 = sequence.0.min(published as u64);
        }
    }
    frontier.insert(records[0].replica_id.clone(), end);
    let mut m = manifest(
        &tx,
        id.clone(),
        CommitType::OplogBatch,
        frontier,
        vec![descriptor],
    )?;
    m.replica_id = records[0].replica_id.clone();
    persist_batch(&tx, &id, &m, &bytes, start.0, end.0, false)?;
    tx.commit()?;
    frozen(db, &id).map(Some)
}

pub(crate) fn freeze_checkpoint(db: &mut Connection) -> Result<FrozenSyncBatch, StorageError> {
    let id = random_id(db)?;
    let records = crate::export_sync_checkpoint(db, &id)?;
    let wire::SnapshotRecord::Header(header) = &records[0] else {
        unreachable!()
    };
    let mut chunks = vec![Vec::new()];
    for record in &records {
        let line = wire::encode_json(record).map_err(sync::protocol_error)?;
        if chunks.last().unwrap().len() + line.len() > wire::MAX_CHECKPOINT_CHUNK_BYTES {
            chunks.push(Vec::new());
        }
        chunks.last_mut().unwrap().extend(line);
    }
    let descriptors = chunks
        .iter()
        .enumerate()
        .map(|(index, bytes)| ObjectDescriptor {
            role: ObjectRole::Snapshot,
            path: format!("snapshots/{id}-{index}.jsonl"),
            sha256: wire::sha256(bytes),
            bytes: bytes.len() as u32,
            record_count: bytes.iter().filter(|b| **b == b'\n').count() as u32,
            start_seq: None,
            end_seq: None,
        })
        .collect();
    let m = manifest(
        db,
        id.clone(),
        CommitType::Checkpoint,
        header.covered_frontier.clone(),
        descriptors,
    )?;
    wire::verify_checkpoint(&m, &chunks.iter().map(Vec::as_slice).collect::<Vec<_>>())
        .map_err(sync::protocol_error)?;
    let bytes = chunks.concat();
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let end = m
        .covered_frontier
        .get(&m.replica_id)
        .copied()
        .unwrap_or_default()
        .0;
    persist_batch(&tx, &id, &m, &bytes, 0, end, true)?;
    tx.commit()?;
    frozen(db, &id)
}

pub(crate) async fn publish<R: RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    batch: &FrozenSyncBatch,
) -> Result<(), SyncError<R::Error>> {
    for (descriptor, bytes) in batch.manifest.objects.iter().zip(&batch.objects) {
        db.execute(
            "UPDATE sync_batches SET state='uploading_object' WHERE batch_id=?1",
            [&batch.batch_id],
        )?;
        wire::verify_object(descriptor, bytes)?;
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
    db.execute(
        "UPDATE sync_batches SET state='uploading_commit' WHERE batch_id=?1",
        [&batch.batch_id],
    )?;
    let json = wire::encode_json(&batch.manifest)?;
    let path = format!("commits/{}.json", batch.manifest.commit_id);
    remote
        .put_immutable(&path, &json)
        .await
        .map_err(SyncError::Remote)?;
    let actual = remote
        .get(&path, wire::MAX_LINE_BYTES + 1)
        .await
        .map_err(SyncError::Remote)?;
    if actual != json {
        return Err(wire::ProtocolError::HashMismatch.into());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "UPDATE sync_batches SET state='published' WHERE batch_id=?1",
        [&batch.batch_id],
    )?;
    if batch.manifest.commit_type == CommitType::Checkpoint {
        tx.execute(
            "UPDATE sync_outbox SET published_at=?1 WHERE seq<=CAST(COALESCE(json_extract(?2,?3 || replica_id),'0') AS INTEGER)",
            params![now(&tx)?, String::from_utf8(wire::encode_json(&batch.manifest)?).expect("JSON is UTF-8"), sync::JSON_COVERED_FRONTIER_PREFIX],
        )?;
        tx.execute(
            "UPDATE sync_state SET last_checkpoint_id=?1 WHERE id=1",
            [&batch.batch_id],
        )?;
    } else {
        tx.execute(
            "UPDATE sync_outbox SET published_at=?1 WHERE batch_id=?2",
            params![now(&tx)?, batch.batch_id],
        )?;
        tx.execute("UPDATE sync_state SET segments_since_checkpoint=segments_since_checkpoint+1 WHERE id=1",[])?;
    }
    tx.execute("INSERT INTO sync_verified_commits(commit_id,manifest_json) VALUES(?1,?2) ON CONFLICT DO NOTHING",params![batch.manifest.commit_id,String::from_utf8(json).expect("JSON is UTF-8")])?;
    refresh_checkpoint_counts(&tx)?;
    tx.commit()?;
    Ok(())
}

fn refresh_checkpoint_counts(db: &Connection) -> Result<(), StorageError> {
    let frontier = crate::sync_frontier(db)?;
    let checkpoint:Option<String>=db.query_row("SELECT manifest_json FROM sync_verified_commits WHERE commit_id=(SELECT last_checkpoint_id FROM sync_state WHERE id=1)",[],|r|r.get(0)).optional()?;
    let covered = checkpoint
        .map(|j| {
            wire::decode_current_json::<CommitManifest>(j.as_bytes())
                .map(|m| m.covered_frontier)
                .map_err(sync::protocol_error)
        })
        .transpose()?
        .unwrap_or_default();
    let operations = frontier
        .iter()
        .map(|(r, s)| {
            s.0.saturating_sub(covered.get(r).copied().unwrap_or_default().0)
        })
        .sum::<u64>();
    let rows = db
        .prepare("SELECT manifest_json FROM sync_verified_commits")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut segments = 0;
    for row in rows {
        let m: CommitManifest =
            wire::decode_current_json(row.as_bytes()).map_err(sync::protocol_error)?;
        if m.commit_type == CommitType::OplogBatch {
            segments += m
                .objects
                .iter()
                .filter(|o| {
                    o.end_seq.is_some_and(|end| {
                        end > covered.get(&m.replica_id).copied().unwrap_or_default()
                    })
                })
                .count() as i64;
        }
    }
    db.execute(
        "UPDATE sync_state SET ops_since_checkpoint=?1,segments_since_checkpoint=?2 WHERE id=1",
        params![sync::sql_counter(operations)?, segments],
    )?;
    Ok(())
}

pub(crate) async fn list_all<R: RemoteSyncStore>(
    remote: &R,
    prefix: &str,
) -> Result<Vec<wire::RemoteObject>, SyncError<R::Error>> {
    let mut objects = Vec::new();
    let mut cursor = None;
    let mut cursors = std::collections::HashSet::new();
    loop {
        let page = remote
            .list(prefix, cursor.as_deref())
            .await
            .map_err(SyncError::Remote)?;
        objects.extend(page.objects);
        cursor = page.next_cursor;
        if let Some(next) = &cursor {
            if !cursors.insert(next.clone()) {
                return Err(wire::ProtocolError::Invalid(
                    "Repeated remote discovery cursor".into(),
                )
                .into());
            }
        } else {
            break;
        }
    }
    Ok(objects)
}

/// No SQLite transaction survives a network await. Cancellation leaves frozen batches retryable.
pub async fn synchronize<R: RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
) -> Result<SyncReport, SyncError<R::Error>> {
    synchronize_with_upload(db, remote, true).await
}

/// Startup and debounce polling may receive remote changes without publishing local work.
pub async fn synchronize_with_upload<R: RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    upload: bool,
) -> Result<SyncReport, SyncError<R::Error>> {
    match synchronize_inner(db, remote, upload).await {
        Ok(report) => {
            if upload
                && (report.status == SyncStatus::UpToDate
                    || report.status == SyncStatus::PendingUpload)
            {
                crate::sync_membership::acknowledge(
                    db,
                    remote,
                    report.applied > 0 || report.published > 0,
                )
                .await?;
                if remote.supports_delete() {
                    crate::collect_sync_history(db, remote).await?;
                }
            }
            Ok(report)
        }
        Err(
            error @ SyncError::Protocol(
                wire::ProtocolError::UnsupportedVersion(_)
                | wire::ProtocolError::UnsupportedEncryption(_),
            ),
        ) => {
            db.execute(
                "UPDATE sync_state SET status='upgrade_required' WHERE id=1",
                [],
            )?;
            Err(error)
        }
        Err(
            error @ SyncError::Protocol(
                wire::ProtocolError::MembershipFork | wire::ProtocolError::IncompleteBatch(_),
            ),
        ) => {
            db.execute(
                "UPDATE sync_state SET status='membership_changed' WHERE id=1",
                [],
            )?;
            Err(error)
        }
        Err(error @ (SyncError::Protocol(_) | SyncError::Storage(_))) => {
            if let Err(retain) =
                db.execute("UPDATE sync_state SET status='quarantined' WHERE id=1", [])
            {
                return Err(SyncError::Storage(StorageError::Invalid(format!(
                    "{error}; could not retain quarantine: {retain}"
                ))));
            }
            Err(error)
        }
        result => result,
    }
}

async fn synchronize_inner<R: RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    upload: bool,
) -> Result<SyncReport, SyncError<R::Error>> {
    if let Some(member) = crate::sync_membership::sync_reconfiguration(db)? {
        return report(db, SyncStatus::ReplicaRetired, 0, 0, Some(format!("Cloud epoch {} requires reconfiguration. Local learning and pending edits are retained.",member.epoch))).map_err(Into::into);
    }
    let all = list_all(remote, "").await?;
    if !all.iter().any(|o| o.path == "dataset.json") {
        if db
            .prepare("SELECT 1 FROM sync_verified_commits LIMIT 1")?
            .exists([])?
        {
            return quarantine(db, "Remote dataset metadata was deleted".into())
                .map_err(Into::into);
        }
        if !upload {
            return report(db, SyncStatus::NeedsFirstConnect, 0, 0, None).map_err(Into::into);
        }
        remote
            .put_immutable(
                "dataset.json",
                &wire::encode_json(&sync::sync_dataset_metadata(db)?)?,
            )
            .await
            .map_err(SyncError::Remote)?;
        let pending=db.query_row("SELECT batch_id FROM sync_batches WHERE state IN ('frozen','uploading_object','uploading_commit') AND snapshot_jsonl IS NOT NULL AND json_extract(manifest_json,?1)=(SELECT replica_id FROM sync_state WHERE id=1) ORDER BY rowid LIMIT 1",[sync::JSON_REPLICA_ID],|r|r.get::<_,String>(0)).optional()?;
        let batch = if let Some(id) = pending {
            frozen(db, &id)?
        } else {
            freeze_checkpoint(db)?
        };
        publish(db, remote, &batch).await?;
        return report(db, SyncStatus::UpToDate, 0, 1, None).map_err(Into::into);
    }
    let mut metadata: wire::DatasetMetadata = wire::decode_json(
        remote
            .get("dataset.json", wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(SyncError::Remote)?
            .as_slice(),
    )?;
    let proofs = crate::sync_gc::replacements(remote, &all, &metadata.dataset_id).await?;
    crate::sync_gc::require_retained_proof(db, &proofs)?;
    if let Some(blocked) = crate::sync_membership::prepare(db, remote, &all, &mut metadata).await? {
        return Ok(blocked);
    }
    let state = sync::sync_state(db)?;
    let known = db
        .prepare("SELECT commit_id,manifest_json FROM sync_verified_commits")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut manifests = Vec::new();
    let mut waiting = None;
    for object in all.iter().filter(|o| o.path.starts_with("commits/")) {
        if proofs.iter().any(|p| p.path() == object.path) {
            continue;
        }
        let verified = known
            .iter()
            .any(|(id, _)| object.path == format!("commits/{id}.json"));
        match crate::sync_download::read_manifest(remote, &object.path, &metadata, verified).await?
        {
            crate::sync_download::ReadResult::Complete(manifest) => {
                if manifest.epoch < metadata.epoch {
                    continue;
                }
                if manifest.epoch != metadata.epoch {
                    return Err(wire::ProtocolError::IncompleteBatch(
                        "Membership transition is missing".into(),
                    )
                    .into());
                }
                if !proofs.iter().any(|p| p.supersedes(&manifest)) {
                    manifests.push(manifest);
                }
            }
            crate::sync_download::ReadResult::Incomplete(detail) => waiting = Some(detail),
            crate::sync_download::ReadResult::Invalid(detail) => {
                return quarantine(db, detail).map_err(Into::into);
            }
        }
    }
    if !known.is_empty() && metadata != sync::sync_dataset_metadata(db)? {
        return quarantine(db, "Remote dataset metadata changed".into()).map_err(Into::into);
    }
    for (id, json) in &known {
        let old: CommitManifest = wire::decode_current_json(json.as_bytes())?;
        if !manifests.iter().any(|m| m == &old) && !proofs.iter().any(|p| p.supersedes(&old)) {
            return quarantine(db, format!("Remote commit {id} changed or was deleted"))
                .map_err(Into::into);
        }
    }
    let mut complete = Vec::new();
    let mut checkpoints = Vec::new();
    for m in manifests {
        let verified = known.iter().any(|(id, _)| id == &m.commit_id);
        let objects = match crate::sync_download::read_objects(remote, &m, &all, verified).await? {
            crate::sync_download::ReadResult::Complete(objects) => objects,
            crate::sync_download::ReadResult::Incomplete(detail) => {
                if proofs.iter().any(|p| p.latest == m) {
                    continue;
                }
                waiting = Some(detail);
                continue;
            }
            crate::sync_download::ReadResult::Invalid(detail) => {
                if proofs.iter().any(|p| p.latest == m) {
                    continue;
                }
                return quarantine(db, detail).map_err(Into::into);
            }
        };
        let refs = objects.iter().map(Vec::as_slice).collect::<Vec<_>>();
        if m.commit_type == CommitType::Checkpoint {
            let checkpoint = wire::verify_checkpoint(&m, &refs)?;
            if !known.iter().any(|(id, _)| id == &m.commit_id) {
                crate::stage_sync_checkpoint(&checkpoint)?;
            }
            checkpoints.push(checkpoint);
        } else {
            let mut base = m.covered_frontier.clone();
            let start_seq = m
                .objects
                .first()
                .and_then(|object| object.start_seq)
                .filter(|seq| seq.0 > 0)
                .ok_or_else(|| sync::invalid("Oplog commit needs a positive start sequence"))?;
            base.insert(m.replica_id.clone(), Counter(start_seq.0 - 1));
            let batch = wire::verify_oplog_batch(&m, &refs, &base)?;
            complete.push((m, batch, start_seq));
        }
    }
    if let Some(proof) = wire::select_replacement(&metadata.dataset_id, &proofs)?
        && proof.epoch == metadata.epoch
    {
        let manifests = checkpoints
            .iter()
            .map(|c| c.manifest().clone())
            .chain(complete.iter().map(|(m, _, _)| m.clone()))
            .collect::<Vec<_>>();
        wire::verify_gc_recovery(
            proof,
            &manifests,
            &checkpoints
                .iter()
                .map(|c| c.manifest().commit_id.clone())
                .collect(),
        )?;
        crate::sync_gc::remember_proof(db, proof)?;
    }
    if known.is_empty()
        && checkpoints.is_empty()
        && complete.is_empty()
        && waiting.is_none()
        && metadata == sync::sync_dataset_metadata(db)?
    {
        if !upload {
            return report(db, SyncStatus::NeedsFirstConnect, 0, 0, None).map_err(Into::into);
        }
        let pending=db.query_row("SELECT batch_id FROM sync_batches WHERE state IN ('frozen','uploading_object','uploading_commit') AND snapshot_jsonl IS NOT NULL AND json_extract(manifest_json,?1)=(SELECT replica_id FROM sync_state WHERE id=1) ORDER BY rowid LIMIT 1",[sync::JSON_REPLICA_ID],|r|r.get::<_,String>(0)).optional()?;
        let batch = if let Some(id) = pending {
            frozen(db, &id)?
        } else {
            freeze_checkpoint(db)?
        };
        publish(db, remote, &batch).await?;
        return report(db, SyncStatus::UpToDate, 0, 1, None).map_err(Into::into);
    }
    if metadata.dataset_id != state.dataset_id {
        if db
            .prepare(
                "SELECT 1 FROM vocabulary UNION ALL SELECT 1 FROM learning_categories LIMIT 1",
            )?
            .exists([])?
        {
            return report(db, SyncStatus::NeedsFirstConnect, 0, 0, None).map_err(Into::into);
        }
        if let Some(selected) = wire::select_checkpoint(&checkpoints.iter().collect::<Vec<_>>())? {
            match crate::activate_sync_checkpoint(db, crate::stage_sync_checkpoint(selected)?)? {
                crate::CheckpointActivation::Installed => {}
                crate::CheckpointActivation::ReconciliationRequired { .. } => {
                    return report(db, SyncStatus::NeedsFirstConnect, 0, 0, None)
                        .map_err(Into::into);
                }
            }
        } else {
            crate::bind_sync_dataset(db, &metadata.dataset_id, metadata.epoch)?;
        }
    } else if state.epoch != metadata.epoch {
        return quarantine(db, "Remote dataset epoch changed".into()).map_err(Into::into);
    }
    if let Some(selected) = wire::select_checkpoint(&checkpoints.iter().collect::<Vec<_>>())? {
        let frontier = crate::sync_frontier(db)?;
        let last: Option<String> = db.query_row(
            "SELECT last_checkpoint_id FROM sync_state WHERE id=1",
            [],
            |r| r.get(0),
        )?;
        if last.as_deref() != Some(&selected.manifest().commit_id)
            || selected
                .manifest()
                .covered_frontier
                .iter()
                .any(|(replica, seq)| {
                    !frontier.contains_key(replica)
                        || *seq > frontier.get(replica).copied().unwrap_or_default()
                })
        {
            if crate::sync_local_is_empty(db)? {
                crate::activate_sync_checkpoint(db, crate::stage_sync_checkpoint(selected)?)?;
            } else {
                crate::reconcile_sync_checkpoint(db, crate::stage_sync_checkpoint(selected)?)?;
            }
        }
    }
    let mut applied = 0;
    loop {
        let frontier = crate::sync_frontier(db)?;
        let ready = complete.iter().position(|(m, _, start_seq)| {
            m.covered_frontier.iter().all(|(r, s)| {
                if r == &m.replica_id {
                    frontier.get(r).copied().unwrap_or_default().0 + 1 >= start_seq.0
                } else {
                    frontier.get(r).copied().unwrap_or_default() >= *s
                }
            })
        });
        let Some(index) = ready else {
            break;
        };
        let (m, batch, _) = complete.remove(index);
        applied += crate::sync_engine::apply_verified_operations(db, batch.records(), &m)?;
    }
    if !complete.is_empty() {
        waiting = Some("Waiting for missing replica sequences".into());
    }
    for checkpoint in &checkpoints {
        let m = checkpoint.manifest();
        db.execute("INSERT INTO sync_verified_commits(commit_id,manifest_json) VALUES(?1,?2) ON CONFLICT DO NOTHING",params![m.commit_id,String::from_utf8(wire::encode_json(m)?).expect("JSON is UTF-8")])?;
    }
    if let Some(detail) = waiting {
        return report(
            db,
            SyncStatus::WaitingForCompleteBatch,
            applied,
            0,
            Some(detail),
        )
        .map_err(Into::into);
    }
    db.execute(
        "UPDATE sync_state SET created_at=?1,created_by_replica=?2 WHERE id=1",
        params![metadata.created_at, metadata.created_by_replica],
    )?;
    if !upload {
        db.execute(
            "UPDATE sync_state SET status=CASE WHEN EXISTS(SELECT 1 FROM sync_outbox WHERE published_at IS NULL) THEN 'pending_upload' ELSE 'synced' END,last_sync_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=1 AND remote_root_id IS NOT NULL",
            [],
        )?;
        return report(db, SyncStatus::UpToDate, applied, 0, None).map_err(Into::into);
    }
    let mut published = 0;
    let ceiling = sync::sync_state(db)?.next_seq - 1;
    while let Some(batch) = freeze_through(db, ceiling)? {
        publish(db, remote, &batch).await?;
        published += 1;
    }
    let frontier = crate::sync_frontier(db)?;
    let eligible = checkpoints
        .iter()
        .filter(|c| {
            c.manifest()
                .covered_frontier
                .iter()
                .all(|(r, s)| frontier.get(r).copied().unwrap_or_default() >= *s)
        })
        .collect::<Vec<_>>();
    if let Some(checkpoint) = wire::select_checkpoint(&eligible)? {
        db.execute(
            "UPDATE sync_state SET last_checkpoint_id=?1 WHERE id=1",
            [&checkpoint.manifest().commit_id],
        )?;
    }
    refresh_checkpoint_counts(db)?;
    let threshold:bool=db.query_row("SELECT ops_since_checkpoint>=2000 OR segments_since_checkpoint>=50 FROM sync_state WHERE id=1",[],|r|r.get(0))?;
    let has_checkpoint: bool = db.query_row(
        "SELECT last_checkpoint_id IS NOT NULL FROM sync_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    let pending: bool = db
        .prepare("SELECT 1 FROM sync_outbox WHERE published_at IS NULL LIMIT 1")?
        .exists([])?;
    if (!has_checkpoint || threshold) && !pending && crate::sync_conflicts(db)?.is_empty() {
        let batch = freeze_checkpoint(db)?;
        publish(db, remote, &batch).await?;
        published += 1;
    }
    db.execute(
        "UPDATE sync_state SET last_sync_at=?1,status='synced' WHERE id=1",
        [now(db)?],
    )?;
    report(db, SyncStatus::UpToDate, applied, published, None).map_err(Into::into)
}

fn quarantine(db: &Connection, detail: String) -> Result<SyncReport, StorageError> {
    db.execute("UPDATE sync_state SET status='quarantined' WHERE id=1", [])?;
    report(db, SyncStatus::Quarantined, 0, 0, Some(detail))
}
