use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    CommitManifest, CommitType, Frontier, ProtocolError, ProtocolRecord, validate_identity,
};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReplicaPlatform {
    Windows,
    Macos,
    Web,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReplicaAck {
    pub protocol_version: u32,
    pub dataset_id: String,
    pub epoch: u32,
    pub replica_id: String,
    pub ack_id: String,
    pub checkpoint_id: String,
    pub covered_frontier: Frontier,
    pub platform: ReplicaPlatform,
    pub first_sync_at: String,
    pub last_sync_at: String,
}

impl ProtocolRecord for ReplicaAck {
    fn validate(&self) -> Result<(), ProtocolError> {
        crate::model::header(self.protocol_version, &self.dataset_id, self.epoch)?;
        for id in [&self.replica_id, &self.ack_id, &self.checkpoint_id] {
            validate_identity(id)?;
        }
        crate::checkpoint::validate_frontier(&self.covered_frontier)?;
        for time in [&self.first_sync_at, &self.last_sync_at] {
            if time.len() < 20 || !time.ends_with('Z') || time.as_bytes().get(10) != Some(&b'T') {
                return Err(ProtocolError::Invalid(
                    "Replica acknowledgment requires UTC timestamps".into(),
                ));
            }
        }
        if self.first_sync_at > self.last_sync_at {
            return Err(ProtocolError::Invalid(
                "Replica acknowledgment times are reversed".into(),
            ));
        }
        Ok(())
    }
}

impl ReplicaAck {
    pub fn path(&self) -> String {
        format!(
            "acks/{}/{}-{}.json",
            self.replica_id, self.checkpoint_id, self.ack_id
        )
    }
}

/// A single immutable commit publishes both membership and the new epoch checkpoint.
/// Its top-level v2 header is readable by the released v1 decoder before its shape.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MembershipTransition {
    pub protocol_version: u32,
    pub dataset_id: String,
    pub epoch: u32,
    pub commit_id: String,
    pub previous_epoch: u32,
    pub parent_transition_id: Option<String>,
    pub previous_frontier: Frontier,
    pub active_replicas: BTreeSet<String>,
    pub retired_replicas: BTreeSet<String>,
    pub checkpoint: CommitManifest,
}

impl ProtocolRecord for MembershipTransition {
    fn validate(&self) -> Result<(), ProtocolError> {
        if self.protocol_version > 2 {
            return Err(ProtocolError::UnsupportedVersion(
                self.protocol_version.into(),
            ));
        }
        if self.protocol_version != 2
            || self.previous_epoch.checked_add(1) != Some(self.epoch)
            || self.previous_epoch == 0
            || self.active_replicas.is_empty()
            || self.retired_replicas.is_empty()
        {
            return Err(ProtocolError::Invalid(
                "Invalid membership epoch or empty membership".into(),
            ));
        }
        validate_identity(&self.dataset_id)?;
        validate_identity(&self.commit_id)?;
        if let Some(parent) = &self.parent_transition_id {
            validate_identity(parent)?;
            if parent == &self.commit_id {
                return Err(ProtocolError::Invalid(
                    "Membership cannot parent itself".into(),
                ));
            }
        }
        if (self.previous_epoch == 1) != self.parent_transition_id.is_none() {
            return Err(ProtocolError::Invalid(
                "Membership parent does not match its epoch".into(),
            ));
        }
        for id in self.active_replicas.iter().chain(&self.retired_replicas) {
            validate_identity(id)?;
        }
        if !self.active_replicas.is_disjoint(&self.retired_replicas) {
            return Err(ProtocolError::Invalid(
                "Replica cannot be both active and retired".into(),
            ));
        }
        crate::checkpoint::validate_frontier(&self.previous_frontier)?;
        self.checkpoint.validate()?;
        if self.checkpoint.protocol_version != 2
            || self.checkpoint.dataset_id != self.dataset_id
            || self.checkpoint.epoch != self.epoch
            || self.checkpoint.commit_id != self.commit_id
            || self.checkpoint.commit_type != CommitType::Checkpoint
            || !self.checkpoint.covered_frontier.is_empty()
            || !self.active_replicas.contains(&self.checkpoint.replica_id)
        {
            return Err(ProtocolError::Invalid(
                "Membership checkpoint does not start the new epoch".into(),
            ));
        }
        Ok(())
    }
}

/// No timestamp, replica ordering, or checkpoint winner can resolve membership forks.
pub fn select_membership<'a>(
    dataset: &str,
    transitions: &'a [MembershipTransition],
) -> Result<Option<&'a MembershipTransition>, ProtocolError> {
    let mut children = BTreeMap::new();
    for transition in transitions {
        transition.validate()?;
        if transition.dataset_id != dataset {
            return Err(ProtocolError::Invalid("Membership dataset mismatch".into()));
        }
        if children
            .insert(transition.parent_transition_id.as_deref(), transition)
            .is_some()
        {
            return Err(ProtocolError::MembershipFork);
        }
    }
    let mut current = children.remove(&None);
    let mut epoch = 1;
    while let Some(node) = current {
        if node.previous_epoch != epoch {
            return Err(ProtocolError::IncompleteBatch(
                "Membership epoch gap".into(),
            ));
        }
        epoch = node.epoch;
        match children.remove(&Some(node.commit_id.as_str())) {
            Some(child) => {
                if !node.retired_replicas.is_subset(&child.retired_replicas) {
                    return Err(ProtocolError::Invalid(
                        "Membership resurrects a retired identity".into(),
                    ));
                }
                current = Some(child);
            }
            None => {
                if !children.is_empty() {
                    return Err(ProtocolError::IncompleteBatch(
                        "Membership parent gap".into(),
                    ));
                }
                return Ok(Some(node));
            }
        }
    }
    if !children.is_empty() {
        return Err(ProtocolError::IncompleteBatch(
            "Membership parent gap".into(),
        ));
    }
    Ok(None)
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ReplicaSummary {
    pub replica_id: String,
    pub platform: Option<ReplicaPlatform>,
    pub first_sync_at: Option<String>,
    pub last_sync_at: Option<String>,
    pub active: bool,
}

pub fn replica_roster(
    known: impl IntoIterator<Item = String>,
    acks: &[ReplicaAck],
    membership: Option<&MembershipTransition>,
) -> Vec<ReplicaSummary> {
    let mut ids: BTreeSet<_> = known.into_iter().collect();
    if let Some(m) = membership {
        ids.extend(m.active_replicas.clone());
        ids.extend(m.retired_replicas.clone());
    }
    ids.extend(acks.iter().map(|a| a.replica_id.clone()));
    ids.into_iter()
        .map(|replica_id| {
            let latest = acks
                .iter()
                .filter(|a| a.replica_id == replica_id)
                .max_by_key(|a| (&a.epoch, &a.last_sync_at, &a.ack_id));
            ReplicaSummary {
                active: membership.is_none_or(|m| !m.retired_replicas.contains(&replica_id)),
                replica_id,
                platform: latest.map(|a| a.platform),
                first_sync_at: latest.map(|a| a.first_sync_at.clone()),
                last_sync_at: latest.map(|a| a.last_sync_at.clone()),
            }
        })
        .collect()
}
