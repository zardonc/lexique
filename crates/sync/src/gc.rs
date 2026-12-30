use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    CommitManifest, CommitType, Frontier, MembershipTransition, ProtocolError, ProtocolRecord,
    ReplicaAck, VerifiedCheckpoint,
};

/// The host supplies only manifests whose complete objects passed protocol verification.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GcRequest {
    pub dataset_id: String,
    pub epoch: u32,
    pub commit_id: String,
    pub parent_replacement_id: Option<String>,
    pub manifests: Vec<CommitManifest>,
    pub acks: Vec<ReplicaAck>,
    pub membership: Option<MembershipTransition>,
    pub known_replicas: BTreeSet<String>,
    pub frontier: Frontier,
    pub conflicts: bool,
    pub pending_outbox: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GcReplacement {
    pub protocol_version: u32,
    pub dataset_id: String,
    pub epoch: u32,
    pub commit_id: String,
    pub parent_replacement_id: Option<String>,
    pub latest: CommitManifest,
    pub previous: CommitManifest,
    pub retained_chain: Vec<CommitManifest>,
    pub obsolete_commits: Vec<CommitManifest>,
    pub obsolete_acks: Vec<ReplicaAck>,
    pub acknowledgments: Vec<ReplicaAck>,
    pub active_replicas: BTreeSet<String>,
    pub cleanup_frontier: Frontier,
}

pub fn plan_gc(
    request: &GcRequest,
    checkpoints: &[&VerifiedCheckpoint],
) -> Result<Option<GcReplacement>, ProtocolError> {
    crate::validate_identity(&request.dataset_id)?;
    crate::validate_identity(&request.commit_id)?;
    if request.conflicts || request.pending_outbox {
        return Ok(None);
    }
    let mut candidates: Vec<_> = checkpoints
        .iter()
        .copied()
        .filter(|c| c.manifest().epoch == request.epoch)
        .collect();
    if candidates.len() < 2 {
        return Ok(None);
    }
    for (i, left) in candidates.iter().enumerate() {
        for right in &candidates[i + 1..] {
            if !precedes(left.manifest(), right.manifest())
                && !precedes(right.manifest(), left.manifest())
            {
                return Ok(None);
            }
        }
    }
    candidates.sort_by(|a, b| {
        if precedes(a.manifest(), b.manifest()) {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    let latest = candidates.pop().unwrap().manifest();
    let previous = candidates.pop().unwrap().manifest();
    if latest.dataset_id != request.dataset_id
        || !covers(&request.frontier, &latest.covered_frontier)
    {
        return Ok(None);
    }
    let mut active = request.known_replicas.clone();
    active.insert(latest.replica_id.clone());
    for m in &request.manifests {
        m.validate()?;
        if m.dataset_id != request.dataset_id {
            return Err(invalid("GC manifest dataset mismatch"));
        }
        if m.epoch == request.epoch {
            active.insert(m.replica_id.clone());
        }
    }
    for ack in &request.acks {
        ack.validate()?;
        if ack.dataset_id != request.dataset_id {
            return Err(invalid("GC acknowledgment dataset mismatch"));
        }
        if ack.epoch == request.epoch {
            active.insert(ack.replica_id.clone());
        }
    }
    if let Some(membership) = &request.membership {
        membership.validate()?;
        if membership.dataset_id != request.dataset_id || membership.epoch != request.epoch {
            return Ok(None);
        }
        active.extend(membership.active_replicas.clone());
        active.retain(|r| !membership.retired_replicas.contains(r));
    }
    let mut acknowledgments = Vec::new();
    for replica in &active {
        let Some(ack) = request
            .acks
            .iter()
            .filter(|a| a.replica_id == *replica && a.epoch == request.epoch)
            .max_by_key(|a| (&a.last_sync_at, &a.ack_id))
        else {
            return Ok(None);
        };
        if ack.checkpoint_id != latest.commit_id
            || !covers(&ack.covered_frontier, &latest.covered_frontier)
        {
            return Ok(None);
        }
        acknowledgments.push(ack.clone());
    }
    let mut obsolete_commits = Vec::new();
    let mut retained_chain = Vec::new();
    for manifest in request
        .manifests
        .iter()
        .filter(|m| m.epoch == request.epoch && m.commit_type == CommitType::OplogBatch)
    {
        if manifest.objects.iter().all(|o| {
            o.end_seq.is_some_and(|s| {
                s <= previous
                    .covered_frontier
                    .get(&manifest.replica_id)
                    .copied()
                    .unwrap_or_default()
            })
        }) && covers(&previous.covered_frontier, &manifest.covered_frontier)
        {
            obsolete_commits.push(manifest.clone());
        } else {
            retained_chain.push(manifest.clone());
        }
    }
    if !chain_covers(
        &previous.covered_frontier,
        &request.frontier,
        &retained_chain,
    ) {
        return Ok(None);
    }
    let obsolete_acks = request
        .acks
        .iter()
        .filter(|a| !acknowledgments.contains(a))
        .cloned()
        .collect();
    if obsolete_commits.is_empty() && request.acks.len() == acknowledgments.len() {
        return Ok(None);
    }
    let protected: BTreeSet<_> = request
        .manifests
        .iter()
        .filter(|m| !obsolete_commits.contains(m))
        .flat_map(|m| m.objects.iter().map(|o| &o.path))
        .collect();
    if obsolete_commits
        .iter()
        .flat_map(|m| &m.objects)
        .any(|o| protected.contains(&o.path))
    {
        return Ok(None);
    }
    obsolete_commits.sort_by(|a, b| a.commit_id.cmp(&b.commit_id));
    retained_chain.sort_by(|a, b| a.commit_id.cmp(&b.commit_id));
    let replacement = GcReplacement {
        protocol_version: 2,
        dataset_id: request.dataset_id.clone(),
        epoch: request.epoch,
        commit_id: request.commit_id.clone(),
        parent_replacement_id: request.parent_replacement_id.clone(),
        latest: latest.clone(),
        previous: previous.clone(),
        retained_chain,
        obsolete_commits,
        obsolete_acks,
        acknowledgments,
        active_replicas: active,
        cleanup_frontier: previous.covered_frontier.clone(),
    };
    replacement.validate()?;
    Ok(Some(replacement))
}

fn invalid(message: &str) -> ProtocolError {
    ProtocolError::Invalid(message.into())
}
pub fn covers(left: &Frontier, right: &Frontier) -> bool {
    right
        .iter()
        .all(|(r, s)| left.get(r).copied().unwrap_or_default() >= *s)
}
fn precedes(left: &CommitManifest, right: &CommitManifest) -> bool {
    covers(&right.covered_frontier, &left.covered_frontier)
        && (crate::frontier_dominates(&right.covered_frontier, &left.covered_frontier)
            || right.parent_commit_ids.contains(&left.commit_id))
}
/// Descriptor ranges come from complete, integrity-verified transaction groups.
pub fn chain_covers(base: &Frontier, target: &Frontier, chain: &[CommitManifest]) -> bool {
    if !covers(target, base) {
        return false;
    }
    for (replica, end) in target {
        let mut next = base.get(replica).copied().unwrap_or_default().0;
        let mut ranges: Vec<_> = chain
            .iter()
            .filter(|m| m.replica_id == *replica)
            .flat_map(|m| &m.objects)
            .filter_map(|o| Some((o.start_seq?.0, o.end_seq?.0)))
            .collect();
        ranges.sort();
        for (start, last) in ranges {
            if last <= next {
                continue;
            }
            if start > next.saturating_add(1) {
                break;
            }
            next = last;
        }
        if next < end.0 {
            return false;
        }
    }
    true
}

impl ProtocolRecord for GcReplacement {
    fn validate(&self) -> Result<(), ProtocolError> {
        if self.protocol_version > 2 {
            return Err(ProtocolError::UnsupportedVersion(
                self.protocol_version.into(),
            ));
        }
        if self.protocol_version != 2 || self.epoch == 0 {
            return Err(invalid("Invalid GC protocol or epoch"));
        }
        crate::validate_identity(&self.dataset_id)?;
        crate::validate_identity(&self.commit_id)?;
        if let Some(parent) = &self.parent_replacement_id {
            crate::validate_identity(parent)?;
            if parent == &self.commit_id {
                return Err(invalid("GC replacement cannot parent itself"));
            }
        }
        for m in [&self.latest, &self.previous]
            .into_iter()
            .chain(&self.retained_chain)
            .chain(&self.obsolete_commits)
        {
            m.validate()?;
            if m.dataset_id != self.dataset_id || m.epoch != self.epoch {
                return Err(invalid("GC replacement manifest identity mismatch"));
            }
        }
        if self.latest.commit_type != CommitType::Checkpoint
            || self.previous.commit_type != CommitType::Checkpoint
            || !precedes(&self.previous, &self.latest)
            || self.cleanup_frontier != self.previous.covered_frontier
            || !chain_covers(
                &self.previous.covered_frontier,
                &self.latest.covered_frontier,
                &self.retained_chain,
            )
        {
            return Err(invalid(
                "GC replacement lacks a complete dual-checkpoint recovery chain",
            ));
        }
        let mut retained = BTreeSet::new();
        for m in [&self.latest, &self.previous]
            .into_iter()
            .chain(&self.retained_chain)
        {
            retained.insert(format!("commits/{}.json", m.commit_id));
            retained.extend(m.objects.iter().map(|o| o.path.clone()));
        }
        let mut obsolete = BTreeSet::new();
        for m in &self.obsolete_commits {
            if m.commit_type != CommitType::OplogBatch
                || !covers(&self.cleanup_frontier, &m.covered_frontier)
                || m.objects.iter().any(|o| {
                    o.end_seq.is_none_or(|s| {
                        s > self
                            .cleanup_frontier
                            .get(&m.replica_id)
                            .copied()
                            .unwrap_or_default()
                    })
                })
            {
                return Err(invalid("GC deletion exceeds the oldest recovery baseline"));
            }
            if !obsolete.insert(format!("commits/{}.json", m.commit_id)) {
                return Err(invalid("Duplicate GC commit"));
            }
            for object in &m.objects {
                obsolete.insert(object.path.clone());
            }
        }
        if !obsolete.is_disjoint(&retained) || self.active_replicas.is_empty() {
            return Err(invalid("GC deletion references retained objects"));
        }
        let mut acknowledged = BTreeSet::new();
        for a in &self.acknowledgments {
            a.validate()?;
            if a.dataset_id != self.dataset_id
                || a.epoch != self.epoch
                || a.checkpoint_id != self.latest.commit_id
                || !covers(&a.covered_frontier, &self.latest.covered_frontier)
                || !acknowledged.insert(a.replica_id.clone())
            {
                return Err(invalid(
                    "GC lacks a durable latest-checkpoint acknowledgment",
                ));
            }
        }
        if acknowledged != self.active_replicas {
            return Err(invalid("GC has an unacknowledged active replica"));
        }
        for ack in &self.obsolete_acks {
            ack.validate()?;
            if ack.dataset_id != self.dataset_id || self.acknowledgments.contains(ack) {
                return Err(invalid("GC deletes a required acknowledgment"));
            }
        }
        Ok(())
    }
}

impl GcReplacement {
    pub fn path(&self) -> String {
        format!("commits/{}.json", self.commit_id)
    }
    pub fn supersedes(&self, manifest: &CommitManifest) -> bool {
        self.obsolete_commits.contains(manifest)
    }
    pub fn deletions(&self) -> Result<Vec<ManagedDelete>, ProtocolError> {
        self.validate()?;
        let mut result = BTreeMap::new();
        for m in &self.obsolete_commits {
            let bytes = crate::encode_json(m)?;
            result.insert(
                format!("commits/{}.json", m.commit_id),
                (
                    crate::sha256(&bytes),
                    bytes.len() as u32,
                    Some(serde_json::to_value(m)?),
                ),
            );
            for o in &m.objects {
                result.insert(o.path.clone(), (o.sha256.clone(), o.bytes, None));
            }
        }
        for ack in &self.obsolete_acks {
            let bytes = crate::encode_json(ack)?;
            result.insert(
                ack.path(),
                (
                    crate::sha256(&bytes),
                    bytes.len() as u32,
                    Some(serde_json::to_value(ack)?),
                ),
            );
        }
        Ok(result
            .into_iter()
            .map(|(path, (sha256, bytes, expected_record))| ManagedDelete {
                dataset_id: self.dataset_id.clone(),
                path,
                sha256,
                bytes,
                expected_record,
            })
            .collect())
    }
}

/// Constructed only from a validated replacement, never from arbitrary provider IDs.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ManagedDelete {
    dataset_id: String,
    path: String,
    sha256: String,
    bytes: u32,
    expected_record: Option<serde_json::Value>,
}
impl ManagedDelete {
    pub fn dataset_id(&self) -> &str {
        &self.dataset_id
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn bytes(&self) -> usize {
        if self.expected_record.is_some() {
            crate::MAX_LINE_BYTES + 1
        } else {
            self.bytes as usize
        }
    }
    pub fn verify(&self, bytes: &[u8]) -> Result<(), ProtocolError> {
        if let Some(expected) = &self.expected_record {
            let actual = if self.path.starts_with("acks/") {
                serde_json::to_value(crate::decode_current_json::<ReplicaAck>(bytes)?)?
            } else {
                serde_json::to_value(crate::decode_current_json::<CommitManifest>(bytes)?)?
            };
            return if &actual == expected {
                Ok(())
            } else {
                Err(ProtocolError::HashMismatch)
            };
        }
        if bytes.len() != self.bytes as usize || crate::sha256(bytes) != self.sha256 {
            return Err(ProtocolError::HashMismatch);
        }
        Ok(())
    }
}

/// Every immutable proof remains discoverable. Forks or missing parents stop recovery and GC.
pub fn select_replacement<'a>(
    dataset: &str,
    proofs: &'a [GcReplacement],
) -> Result<Option<&'a GcReplacement>, ProtocolError> {
    let mut children = BTreeMap::new();
    for proof in proofs {
        proof.validate()?;
        if proof.dataset_id != dataset {
            return Err(invalid("GC replacement dataset mismatch"));
        }
        if children
            .insert(proof.parent_replacement_id.as_deref(), proof)
            .is_some()
        {
            return Err(ProtocolError::MembershipFork);
        }
    }
    let mut current = children.remove(&None);
    while let Some(proof) = current {
        if let Some(child) = children.remove(&Some(proof.commit_id.as_str())) {
            if child.epoch < proof.epoch
                || child.epoch == proof.epoch
                    && !covers(&child.cleanup_frontier, &proof.cleanup_frontier)
            {
                return Err(invalid(
                    "GC replacement moves its recovery baseline backwards",
                ));
            }
            current = Some(child);
        } else if children.is_empty() {
            return Ok(Some(proof));
        } else {
            break;
        }
    }
    if children.is_empty() {
        Ok(None)
    } else {
        Err(ProtocolError::IncompleteBatch(
            "Trusted GC replacement parent is missing".into(),
        ))
    }
}

/// A corrupt latest checkpoint is recoverable only through its trusted previous baseline and full chain.
pub fn verify_gc_recovery(
    proof: &GcReplacement,
    manifests: &[CommitManifest],
    checkpoints: &BTreeSet<String>,
) -> Result<(), ProtocolError> {
    proof.validate()?;
    if !checkpoints.contains(&proof.previous.commit_id)
        || !manifests.contains(&proof.previous)
        || proof.retained_chain.iter().any(|m| !manifests.contains(m))
    {
        return Err(ProtocolError::IncompleteBatch(
            "Trusted GC recovery baseline or retained chain is missing".into(),
        ));
    }
    if checkpoints.contains(&proof.latest.commit_id) && !manifests.contains(&proof.latest) {
        return Err(invalid("Trusted latest checkpoint manifest changed"));
    }
    Ok(())
}

/// The host replays through its existing application path. Compare complete learning,
/// identities, settings, rating/undo and quota records before publishing a replacement.
pub fn verify_gc_replay(
    proof: &GcReplacement,
    latest: &VerifiedCheckpoint,
    recovered: &[crate::SnapshotRecord],
    frontier: &Frontier,
) -> Result<bool, ProtocolError> {
    proof.validate()?;
    if latest.manifest() != &proof.latest
        || !covers(frontier, &proof.latest.covered_frontier)
        || !covers(&proof.latest.covered_frontier, frontier)
    {
        return Ok(false);
    }
    let content = |rows: &[crate::SnapshotRecord]| -> Result<Vec<String>, ProtocolError> {
        let mut records = rows
            .iter()
            .filter(|r| !matches!(r, crate::SnapshotRecord::Header(_)))
            .map(|r| {
                r.validate()?;
                serde_json::to_string(r).map_err(ProtocolError::from)
            })
            .collect::<Result<Vec<_>, _>>()?;
        records.sort();
        Ok(records)
    };
    Ok(content(latest.records())? == content(recovered)?)
}
