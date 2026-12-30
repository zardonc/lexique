use crate::{StorageError, SyncError, sync};
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

const PLAN: &str = "sync-gc-plan";
fn plan_key(dataset: &str) -> String {
    format!("{PLAN}:{dataset}")
}
fn proof_key(dataset: &str) -> String {
    format!("sync-gc-proof:{dataset}")
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Plan {
    replacement: wire::GcReplacement,
    inventory: Vec<wire::RemoteObject>,
    remaining: Vec<String>,
    #[serde(default)]
    needs_replan: bool,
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
fn save(db: &Connection, key: &str, value: &impl Serialize) -> Result<(), StorageError> {
    db.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,serde_json::to_string(value)?])?;
    Ok(())
}

#[derive(Debug, Default)]
pub struct GcReport {
    pub deleted: usize,
    pub remaining: usize,
    pub paused: Option<String>,
}

pub async fn collect_sync_history<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
) -> Result<GcReport, SyncError<R::Error>> {
    let state = sync::sync_state(db)?;
    let key = plan_key(&state.dataset_id);
    let mut plan = if let Some(plan) = read::<Plan>(db, &key)? {
        plan
    } else {
        let inventory = crate::sync_remote::list_all(remote, "").await?;
        let Some(replacement) = prepare(db, remote, &inventory).await? else {
            return Ok(GcReport::default());
        };
        let plan = Plan {
            remaining: replacement
                .deletions()?
                .iter()
                .map(|o| o.path().into())
                .collect(),
            replacement,
            inventory,
            needs_replan: false,
        };
        save(db, &key, &plan)?;
        plan
    };
    if state.dataset_id != plan.replacement.dataset_id || state.epoch != plan.replacement.epoch {
        return Ok(GcReport {
            remaining: plan.remaining.len(),
            paused: Some("GC belongs to another dataset or epoch; retained for recovery".into()),
            ..Default::default()
        });
    }
    if !safe_local(db)? {
        return Ok(paused(
            &plan,
            "Local learning or conflicts changed; cleanup paused",
        ));
    }
    let current = crate::sync_remote::list_all(remote, "").await?;
    if read::<String>(db, &proof_key(&state.dataset_id))?.is_some_and(|id| {
        !current
            .iter()
            .any(|o| o.path == format!("commits/{id}.json"))
    }) {
        return Err(wire::ProtocolError::IncompleteBatch(
            "Trusted GC replacement was removed; retry plan retained".into(),
        )
        .into());
    }
    if plan.needs_replan {
        if same_inventory(&plan, &current) && same_acknowledgments(remote, &plan, &current).await? {
            plan.needs_replan = false;
            save(db, &key, &plan)?;
        } else {
            let Some(replacement) = prepare(db, remote, &current).await? else {
                return Ok(paused(
                    &plan,
                    "Waiting for a complete acknowledged recovery baseline",
                ));
            };
            let deletions = replacement.deletions()?;
            let previous = plan.replacement.deletions()?;
            if !wire::covers(
                &replacement.cleanup_frontier,
                &plan.replacement.cleanup_frontier,
            ) || plan.remaining.iter().any(|path| {
                current.iter().any(|o| &o.path == path)
                    && !deletions
                        .iter()
                        .any(|d| d.path() == path && previous.contains(d))
            }) {
                return Ok(paused(
                    &plan,
                    "Remaining deletions still depend on the previous recovery baseline",
                ));
            }
            plan = Plan {
                remaining: deletions.iter().map(|d| d.path().into()).collect(),
                replacement,
                inventory: current.clone(),
                needs_replan: false,
            };
            save(db, &key, &plan)?;
        }
    }
    if !recoverable(remote, &plan.replacement, &current).await? {
        return Ok(paused(
            &plan,
            "Retained checkpoints and chain do not reproduce the latest complete learning snapshot",
        ));
    }
    let bytes = wire::encode_json(&plan.replacement)?;
    remote
        .put_immutable(&plan.replacement.path(), &bytes)
        .await
        .map_err(SyncError::Remote)?;
    let published = remote
        .get(&plan.replacement.path(), wire::MAX_LINE_BYTES + 1)
        .await
        .map_err(SyncError::Remote)?;
    if published != bytes {
        return Err(wire::ProtocolError::HashMismatch.into());
    }
    remember_proof(db, &plan.replacement)?;
    let deletions = plan.replacement.deletions()?;
    let mut deleted = 0;
    // Each cycle has a bounded amount of destructive work. The remainder is durable.
    for path in plan.remaining.clone().into_iter().take(16) {
        let inventory = crate::sync_remote::list_all(remote, "").await?;
        if !safe_local(db)?
            || !same_inventory(&plan, &inventory)
            || !same_acknowledgments(remote, &plan, &inventory).await?
        {
            plan.needs_replan = true;
            save(db, &key, &plan)?;
            return Ok(GcReport {
                deleted,
                remaining: plan.remaining.len(),
                paused: Some("Cloud inventory or local learning changed; cleanup paused".into()),
            });
        }
        let object = deletions.iter().find(|o| o.path() == path).ok_or_else(|| {
            wire::ProtocolError::Invalid("GC retry path lacks trusted replacement proof".into())
        })?;
        match remote.delete(object).await.map_err(SyncError::Remote)? {
            wire::DeleteOutcome::Deleted | wire::DeleteOutcome::AlreadyAbsent => {}
            wire::DeleteOutcome::Unsupported => {
                return Err(wire::ProtocolError::Invalid(
                    "Remote adapter does not support controlled deletion; plan retained".into(),
                )
                .into());
            }
        }
        plan.remaining.retain(|p| p != &path);
        save(db, &key, &plan)?;
        deleted += 1;
    }
    if plan.remaining.is_empty() {
        db.execute("DELETE FROM app_metadata WHERE key=?1", [&key])?;
    }
    Ok(GcReport {
        deleted,
        remaining: plan.remaining.len(),
        paused: None,
    })
}

fn paused(plan: &Plan, detail: &str) -> GcReport {
    GcReport {
        remaining: plan.remaining.len(),
        paused: Some(detail.into()),
        ..Default::default()
    }
}
fn safe_local(db: &Connection) -> Result<bool, StorageError> {
    Ok(crate::sync_reconfiguration(db)?.is_none()
        && crate::sync_conflicts(db)?.is_empty()
        && !db
            .prepare("SELECT 1 FROM sync_outbox WHERE published_at IS NULL LIMIT 1")?
            .exists([])?)
}
fn same_inventory(plan: &Plan, inventory: &[wire::RemoteObject]) -> bool {
    let removable: std::collections::BTreeSet<_> = plan
        .replacement
        .deletions()
        .expect("validated plan")
        .into_iter()
        .map(|o| o.path().to_owned())
        .collect();
    let stable = |all: &[wire::RemoteObject]| -> Vec<wire::RemoteObject> {
        let mut result: Vec<_> = all
            .iter()
            .filter(|o| {
                o.path != plan.replacement.path()
                    && !removable.contains(&o.path)
                    && !o.path.starts_with("acks/")
            })
            .cloned()
            .collect();
        result.sort_by(|a, b| (&a.path, &a.object_id).cmp(&(&b.path, &b.object_id)));
        result
    };
    stable(&plan.inventory) == stable(inventory)
}

pub fn sync_gc_pending(db: &Connection) -> Result<bool, StorageError> {
    Ok(read::<Plan>(db, &plan_key(&sync::sync_state(db)?.dataset_id))?.is_some())
}

async fn same_acknowledgments<R: wire::RemoteSyncStore>(
    remote: &R,
    plan: &Plan,
    inventory: &[wire::RemoteObject],
) -> Result<bool, SyncError<R::Error>> {
    for expected in &plan.replacement.acknowledgments {
        if !inventory.iter().any(|o| o.path == expected.path()) {
            return Ok(false);
        }
        let bytes = remote
            .get(&expected.path(), wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(SyncError::Remote)?;
        if wire::decode_current_json::<wire::ReplicaAck>(&bytes[..])? != *expected {
            return Ok(false);
        }
    }
    let obsolete: std::collections::BTreeSet<_> = plan
        .replacement
        .obsolete_acks
        .iter()
        .map(|a| a.path())
        .collect();
    for file in inventory
        .iter()
        .filter(|o| o.path.starts_with("acks/") && !obsolete.contains(&o.path))
    {
        let bytes = remote
            .get(&file.path, wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(SyncError::Remote)?;
        let ack: wire::ReplicaAck = wire::decode_current_json(&bytes[..])?;
        if ack.path() != file.path
            || ack.dataset_id != plan.replacement.dataset_id
            || ack.epoch != plan.replacement.epoch
            || !plan.replacement.active_replicas.contains(&ack.replica_id)
            || ack.checkpoint_id != plan.replacement.latest.commit_id
            || !wire::covers(
                &ack.covered_frontier,
                &plan.replacement.latest.covered_frontier,
            )
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) async fn replacements<R: wire::RemoteSyncStore>(
    remote: &R,
    all: &[wire::RemoteObject],
    dataset: &str,
) -> Result<Vec<wire::GcReplacement>, SyncError<R::Error>> {
    let mut proofs = Vec::new();
    for object in all.iter().filter(|o| o.path.starts_with("commits/")) {
        let bytes = remote
            .get(&object.path, wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(SyncError::Remote)?;
        let value: serde_json::Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) if e.is_eof() => continue,
            Err(e) => return Err(wire::ProtocolError::Json(e).into()),
        };
        if value.get("cleanup_frontier").is_some() {
            let proof: wire::GcReplacement = wire::decode_current_json(&bytes[..])?;
            if proof.path() != object.path {
                return Err(
                    wire::ProtocolError::Invalid("GC replacement path mismatch".into()).into(),
                );
            }
            proofs.push(proof);
        }
    }
    wire::select_replacement(dataset, &proofs)?;
    Ok(proofs)
}
pub(crate) fn require_retained_proof(
    db: &Connection,
    proofs: &[wire::GcReplacement],
) -> Result<(), StorageError> {
    if read::<String>(db, &proof_key(&sync::sync_state(db)?.dataset_id))?
        .is_some_and(|id| !proofs.iter().any(|p| p.commit_id == id))
    {
        return Err(sync::invalid(
            "Trusted GC replacement was removed; local learning and retry plan retained",
        ));
    }
    Ok(())
}
pub(crate) fn remember_proof(
    db: &Connection,
    proof: &wire::GcReplacement,
) -> Result<(), StorageError> {
    save(db, &proof_key(&proof.dataset_id), &proof.commit_id)
}

async fn prepare<R: wire::RemoteSyncStore>(
    db: &Connection,
    remote: &R,
    all: &[wire::RemoteObject],
) -> Result<Option<wire::GcReplacement>, SyncError<R::Error>> {
    if !safe_local(db)? {
        return Ok(None);
    }
    let state = sync::sync_state(db)?;
    let proofs = replacements(remote, all, &state.dataset_id).await?;
    require_retained_proof(db, &proofs)?;
    let parent = wire::select_replacement(&state.dataset_id, &proofs)?;
    let mut metadata = sync::sync_dataset_metadata(db)?;
    metadata.epoch = state.epoch;
    let mut manifests = Vec::new();
    let mut checkpoints = Vec::new();
    let mut acks = Vec::new();
    for file in all {
        if file.path.starts_with("acks/") {
            let bytes = remote
                .get(&file.path, wire::MAX_LINE_BYTES + 1)
                .await
                .map_err(SyncError::Remote)?;
            let ack: wire::ReplicaAck = wire::decode_current_json(&bytes[..])?;
            if ack.path() != file.path {
                return Err(
                    wire::ProtocolError::Invalid("GC acknowledgment path mismatch".into()).into(),
                );
            }
            acks.push(ack);
        }
        if !file.path.starts_with("commits/") || proofs.iter().any(|p| p.path() == file.path) {
            continue;
        }
        let m = match crate::sync_download::read_manifest(remote, &file.path, &metadata, false)
            .await?
        {
            crate::sync_download::ReadResult::Complete(m) => m,
            _ => return Ok(None),
        };
        if m.epoch != state.epoch || proofs.iter().any(|p| p.supersedes(&m)) {
            continue;
        }
        let known: bool = db
            .prepare("SELECT 1 FROM sync_verified_commits WHERE commit_id=?1")?
            .exists([&m.commit_id])?;
        if !known {
            return Ok(None);
        }
        let objects = match crate::sync_download::read_objects(remote, &m, all, true).await? {
            crate::sync_download::ReadResult::Complete(o) => o,
            _ => return Ok(None),
        };
        let refs = objects.iter().map(Vec::as_slice).collect::<Vec<_>>();
        if m.commit_type == wire::CommitType::Checkpoint {
            checkpoints.push(wire::verify_checkpoint(&m, &refs)?);
        } else {
            let mut base = m.covered_frontier.clone();
            let Some(start) = m.objects.first().and_then(|o| o.start_seq) else {
                return Ok(None);
            };
            base.insert(m.replica_id.clone(), wire::Counter(start.0 - 1));
            wire::verify_oplog_batch(&m, &refs, &base)?;
        }
        manifests.push(m);
    }
    // Published proofs retain ownership/content evidence even when a lost response
    // removed the commit before its objects. Carry that work into a later safe plan.
    for manifest in proofs.iter().flat_map(|p| &p.obsolete_commits) {
        if manifest.epoch == state.epoch
            && !manifests.iter().any(|m| m.commit_id == manifest.commit_id)
            && all.iter().any(|o| {
                o.path == format!("commits/{}.json", manifest.commit_id)
                    || manifest.objects.iter().any(|d| d.path == o.path)
            })
        {
            manifests.push(manifest.clone());
        }
    }
    let creator: String = db.query_row(
        "SELECT created_by_replica FROM sync_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    let id: String = db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let mut known_replicas: std::collections::BTreeSet<_> = crate::sync_replica_roster(db)?
        .into_iter()
        .map(|r| r.replica_id)
        .collect();
    known_replicas.extend([creator, state.replica_id]);
    if let Some(parent) = parent {
        known_replicas.extend(parent.active_replicas.clone());
    }
    wire::plan_gc(
        &wire::GcRequest {
            dataset_id: state.dataset_id,
            epoch: state.epoch,
            commit_id: id,
            parent_replacement_id: parent.map(|p| p.commit_id.clone()),
            manifests,
            acks,
            membership: crate::sync_membership(db)?,
            known_replicas,
            frontier: crate::sync_frontier(db)?,
            conflicts: false,
            pending_outbox: false,
        },
        &checkpoints.iter().collect::<Vec<_>>(),
    )
    .map_err(Into::into)
}

async fn recoverable<R: wire::RemoteSyncStore>(
    remote: &R,
    proof: &wire::GcReplacement,
    inventory: &[wire::RemoteObject],
) -> Result<bool, SyncError<R::Error>> {
    let mut checkpoints = Vec::new();
    for manifest in [&proof.previous, &proof.latest] {
        let objects =
            match crate::sync_download::read_objects(remote, manifest, inventory, true).await? {
                crate::sync_download::ReadResult::Complete(o) => o,
                _ => return Ok(false),
            };
        checkpoints.push(wire::verify_checkpoint(
            manifest,
            &objects.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        )?);
    }
    let mut staged = crate::stage_sync_checkpoint(&checkpoints[0])?.into_connection();
    let mut pending = Vec::new();
    let mut sequences = std::collections::BTreeMap::new();
    for manifest in &proof.retained_chain {
        let objects =
            match crate::sync_download::read_objects(remote, manifest, inventory, true).await? {
                crate::sync_download::ReadResult::Complete(o) => o,
                _ => return Ok(false),
            };
        let start = manifest.objects[0].start_seq.ok_or_else(|| {
            wire::ProtocolError::Invalid("Retained oplog start is missing".into())
        })?;
        let mut base = manifest.covered_frontier.clone();
        base.insert(manifest.replica_id.clone(), wire::Counter(start.0 - 1));
        let batch = wire::verify_oplog_batch(
            manifest,
            &objects.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            &base,
        )?;
        for operation in batch.records() {
            let sequence = (operation.replica_id.clone(), operation.seq);
            let bytes = wire::encode_json(operation)?;
            if sequences
                .insert(sequence, bytes.clone())
                .is_some_and(|old| old != bytes)
            {
                return Ok(false);
            }
        }
        let end = proof
            .latest
            .covered_frontier
            .get(&manifest.replica_id)
            .copied()
            .unwrap_or_default();
        if start <= end {
            pending.push((
                manifest,
                batch
                    .records()
                    .iter()
                    .filter(|o| o.seq <= end)
                    .cloned()
                    .collect::<Vec<_>>(),
                start,
            ));
        }
    }
    while !pending.is_empty() {
        let frontier = crate::sync_frontier(&staged)?;
        let Some(index) = pending.iter().position(|(m, _, start)| {
            m.covered_frontier.iter().all(|(r, s)| {
                if r == &m.replica_id {
                    frontier.get(r).copied().unwrap_or_default().0 + 1 >= start.0
                } else {
                    frontier.get(r).copied().unwrap_or_default() >= *s
                }
            })
        }) else {
            return Ok(false);
        };
        let (manifest, records, _) = pending.remove(index);
        crate::sync_engine::apply_verified_operations(&mut staged, &records, manifest)?;
    }
    let frontier = crate::sync_frontier(&staged)?;
    let records = crate::export_sync_checkpoint(&mut staged, &proof.latest.commit_id)?;
    wire::verify_gc_replay(proof, &checkpoints[1], &records, &frontier).map_err(Into::into)
}
