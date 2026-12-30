use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::*;

pub type Frontier = BTreeMap<String, Counter>;

pub(crate) fn validate_frontier(frontier: &Frontier) -> Result<(), ProtocolError> {
    for replica in frontier.keys() {
        crate::model::validate_identity(replica)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SnapshotHeader {
    pub metadata: DatasetMetadata,
    pub checkpoint_id: String,
    pub covered_frontier: Frontier,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LearningRecord<T> {
    pub entity: EntityIdentity,
    pub review_paused: bool,
    pub content: T,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CategoryRecord {
    pub entity: EntityIdentity,
    pub content: CategoryContent,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SnapshotCard {
    pub entity: EntityIdentity,
    pub record: EnsureCard,
    pub question: Option<String>,
    pub answer: Option<String>,
    pub paused: bool,
    pub progress: Option<CardState>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRating {
    pub op_id: String,
    pub replica_id: String,
    pub seq: Counter,
    pub card_sync_id: String,
    pub parent_op_id: Option<String>,
    pub active: bool,
    pub rating: RateCard,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SnapshotUndo {
    pub op_id: String,
    pub replica_id: String,
    pub seq: Counter,
    pub card_sync_id: String,
    pub parent_op_id: Option<String>,
    pub active: bool,
    pub undo: UndoCard,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    NoteContent,
    HeadwordMerge,
    CardProgress,
    CategoryRename,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ConflictBranch {
    pub op_ids: Vec<String>,
    pub value: ConflictValue,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SnapshotConflict {
    pub conflict_id: String,
    pub conflict_kind: ConflictKind,
    pub entity: EntityIdentity,
    pub base: Option<ConflictValue>,
    pub branch_a: ConflictBranch,
    pub branch_b: ConflictBranch,
}

impl SnapshotConflict {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        self.entity.validate()?;
        if self.conflict_id.is_empty()
            || [&self.branch_a, &self.branch_b].iter().any(|branch| {
                branch.op_ids.is_empty() || branch.op_ids.iter().any(String::is_empty)
            })
        {
            return Err(ProtocolError::Invalid(
                "invalid conflict identity or empty branch".into(),
            ));
        }
        for value in [&self.branch_a.value, &self.branch_b.value]
            .into_iter()
            .chain(self.base.as_ref())
        {
            if value.entity_kind() != self.entity.entity_kind {
                return Err(ProtocolError::Invalid(
                    "conflict value kind mismatch".into(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SyncTombstone {
    pub entity_kind: EntityKind,
    pub sync_id: String,
    pub generation: Counter,
    pub deleted_by_op: String,
    pub deleted_at: Timestamp,
    pub context: Option<ConflictValue>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IdentityAlias {
    pub entity_kind: EntityKind,
    pub alias_sync_id: String,
    pub canonical_sync_id: String,
    pub generation: Counter,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(
    tag = "record_type",
    content = "payload",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum SnapshotRecord {
    Header(SnapshotHeader),
    Vocabulary(Box<LearningRecord<VocabularyContent>>),
    Grammar(LearningRecord<GrammarContent>),
    Category(CategoryRecord),
    Membership(Membership),
    Card(SnapshotCard),
    Rating(SnapshotRating),
    Undo(SnapshotUndo),
    RetainedReviewUsage(RetainedReviewUsage),
    DeletedGrammarOperation(String),
    Conflict(SnapshotConflict),
    SyncTombstone(SyncTombstone),
    Settings(SetScheduling),
    IdentityAlias(IdentityAlias),
}

fn entity_kind(entity: &EntityIdentity, kind: EntityKind) -> Result<(), ProtocolError> {
    entity.validate()?;
    if entity.entity_kind != kind {
        return Err(ProtocolError::Invalid(
            "snapshot entity kind mismatch".into(),
        ));
    }
    Ok(())
}

impl ProtocolRecord for SnapshotRecord {
    fn validate(&self) -> Result<(), ProtocolError> {
        match self {
            Self::Header(header) => {
                header.metadata.validate()?;
                crate::model::validate_identity(&header.checkpoint_id)?;
                validate_frontier(&header.covered_frontier)?;
            }
            Self::Vocabulary(record) => entity_kind(&record.entity, EntityKind::Vocabulary)?,
            Self::Grammar(record) => entity_kind(&record.entity, EntityKind::Grammar)?,
            Self::Category(record) => entity_kind(&record.entity, EntityKind::Category)?,
            Self::Card(card) => {
                entity_kind(&card.entity, EntityKind::Card)?;
                card.record.validate()?;
            }
            Self::Membership(edge) => {
                crate::model::record_identity(edge.record_kind, &edge.record_sync_id)?;
                crate::model::validate_identity(&edge.category_sync_id)?;
            }
            Self::Rating(rating) => {
                crate::model::validate_identity(&rating.replica_id)?;
                crate::model::validate_identity(&rating.card_sync_id)?;
            }
            Self::Undo(undo) => {
                crate::model::validate_identity(&undo.replica_id)?;
                crate::model::validate_identity(&undo.card_sync_id)?;
            }
            Self::SyncTombstone(tombstone) => {
                EntityIdentity {
                    entity_kind: tombstone.entity_kind,
                    sync_id: tombstone.sync_id.clone(),
                    generation: tombstone.generation,
                    parent_op_id: None,
                }
                .validate()?;
                if tombstone.deleted_by_op.is_empty() {
                    return Err(ProtocolError::Invalid(
                        "invalid tombstone entity or delete operation".into(),
                    ));
                }
            }
            Self::Conflict(conflict) => conflict.validate()?,
            Self::Settings(setting) => setting.validate()?,
            Self::IdentityAlias(alias) => {
                crate::model::entity_identity(alias.entity_kind, &alias.alias_sync_id)?;
                crate::model::entity_identity(alias.entity_kind, &alias.canonical_sync_id)?;
                if alias.generation.0 == 0 || alias.alias_sync_id == alias.canonical_sync_id {
                    return Err(ProtocolError::Invalid(
                        "invalid alias generation or self-reference".into(),
                    ));
                }
            }
            Self::RetainedReviewUsage(_) | Self::DeletedGrammarOperation(_) => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectRole {
    Oplog,
    Snapshot,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ObjectDescriptor {
    pub role: ObjectRole,
    pub path: String,
    pub sha256: String,
    pub bytes: u32,
    pub record_count: u32,
    pub start_seq: Option<Counter>,
    pub end_seq: Option<Counter>,
}

impl ObjectDescriptor {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        validate_relative_path(&self.path)?;
        if self.sha256.len() != 64
            || !self
                .sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ProtocolError::Invalid(
                "object SHA-256 must be 64 lowercase hexadecimal characters".into(),
            ));
        }
        match self.role {
            ObjectRole::Snapshot
                if !self.path.starts_with("snapshots/")
                    || self.start_seq.is_some()
                    || self.end_seq.is_some() =>
            {
                return Err(ProtocolError::Invalid(
                    "snapshot descriptor has an invalid path or sequence range".into(),
                ));
            }
            ObjectRole::Oplog
                if (!self.path.starts_with("oplogs/")
                    || !matches!((self.start_seq, self.end_seq), (Some(start), Some(end)) if start.0 > 0 && end >= start && end.0 - start.0 == self.record_count.saturating_sub(1) as u64)) =>
            {
                return Err(ProtocolError::Invalid(
                    "oplog descriptor has an invalid path or sequence range".into(),
                ));
            }
            _ => {}
        }
        if self.bytes == 0
            || self.record_count == 0
            || self.bytes as usize > object_limit(self.role)
        {
            return Err(ProtocolError::Invalid(
                "invalid object size or record count".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CommitType {
    OplogBatch,
    Checkpoint,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CommitManifest {
    pub protocol_version: u32,
    pub dataset_id: String,
    pub epoch: u32,
    pub commit_id: String,
    pub commit_type: CommitType,
    pub replica_id: String,
    pub created_at: String,
    pub parent_commit_ids: Vec<String>,
    pub covered_frontier: Frontier,
    pub objects: Vec<ObjectDescriptor>,
    pub superseded_by: Option<String>,
}

impl ProtocolRecord for CommitManifest {
    fn validate(&self) -> Result<(), ProtocolError> {
        crate::model::header(self.protocol_version, &self.dataset_id, self.epoch)?;
        crate::model::validate_identity(&self.commit_id)?;
        crate::model::validate_identity(&self.replica_id)?;
        validate_frontier(&self.covered_frontier)?;
        let mut parents = BTreeSet::new();
        for parent in &self.parent_commit_ids {
            crate::model::validate_identity(parent)?;
            if parent == &self.commit_id || !parents.insert(parent) {
                return Err(ProtocolError::Invalid(
                    "duplicate or self-referential commit parent".into(),
                ));
            }
        }
        if self.superseded_by.is_some() || self.objects.is_empty() {
            return Err(ProtocolError::Invalid(
                "v1 commits require objects and null superseded_by".into(),
            ));
        }
        let mut paths = BTreeSet::new();
        for object in &self.objects {
            object.validate()?;
            if !paths.insert(&object.path)
                || (self.commit_type == CommitType::Checkpoint)
                    != (object.role == ObjectRole::Snapshot)
            {
                return Err(ProtocolError::Invalid(
                    "duplicate object path or commit role mismatch".into(),
                ));
            }
        }
        Ok(())
    }
}

pub fn validate_relative_path(path: &str) -> Result<(), ProtocolError> {
    if path.is_empty()
        || path.contains(['\\', ':', '\0', '%'])
        || path.chars().any(char::is_control)
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(ProtocolError::Invalid(
            "object path must be a normalized dataset-relative path".into(),
        ));
    }
    Ok(())
}

/// Only complete, hash-verified checkpoints can enter anchor selection.
#[derive(Debug)]
pub struct VerifiedCheckpoint {
    manifest: CommitManifest,
    records: Vec<SnapshotRecord>,
}

impl VerifiedCheckpoint {
    pub fn manifest(&self) -> &CommitManifest {
        &self.manifest
    }
    pub fn records(&self) -> &[SnapshotRecord] {
        &self.records
    }
}

pub fn verify_checkpoint(
    manifest: &CommitManifest,
    objects: &[&[u8]],
) -> Result<VerifiedCheckpoint, ProtocolError> {
    manifest.validate()?;
    if manifest.commit_type != CommitType::Checkpoint {
        return Err(ProtocolError::Invalid("expected checkpoint commit".into()));
    }
    if objects.len() != manifest.objects.len() {
        return Err(ProtocolError::IncompleteBatch(
            "checkpoint object missing".into(),
        ));
    }
    let mut records = Vec::new();
    for (object, bytes) in manifest.objects.iter().zip(objects) {
        verify_object(object, bytes)?;
        records.extend(crate::decode_current_jsonl::<SnapshotRecord>(
            *bytes,
            ObjectRole::Snapshot,
        )?);
    }
    let Some(SnapshotRecord::Header(header)) = records.first() else {
        return Err(ProtocolError::Invalid(
            "checkpoint must begin with a header".into(),
        ));
    };
    if header.metadata.dataset_id != manifest.dataset_id
        || header.metadata.epoch != manifest.epoch
        || header.checkpoint_id != manifest.commit_id
        || header.covered_frontier != manifest.covered_frontier
    {
        return Err(ProtocolError::Invalid(
            "checkpoint header disagrees with commit".into(),
        ));
    }
    let mut settings = BTreeSet::new();
    for record in &records[1..] {
        match record {
            SnapshotRecord::Header(_) => {
                return Err(ProtocolError::Invalid("duplicate checkpoint header".into()));
            }
            SnapshotRecord::Settings(setting) if !settings.insert(setting.setting.key()) => {
                return Err(ProtocolError::Invalid(
                    "duplicate checkpoint setting".into(),
                ));
            }
            _ => {}
        }
    }
    if settings.len() != 5 {
        return Err(ProtocolError::Invalid(
            "checkpoint must include all five scheduling settings".into(),
        ));
    }
    Ok(VerifiedCheckpoint {
        manifest: manifest.clone(),
        records,
    })
}

/// Strict partial order; absent replicas have covered sequence zero.
pub fn frontier_dominates(left: &Frontier, right: &Frontier) -> bool {
    right
        .iter()
        .all(|(replica, sequence)| left.get(replica).copied().unwrap_or_default() >= *sequence)
        && left
            .iter()
            .any(|(replica, sequence)| *sequence > right.get(replica).copied().unwrap_or_default())
}

/// Choose maximal frontiers and descendant checkpoints before breaking concurrent ties by largest ID.
pub fn select_checkpoint<'a>(
    candidates: &[&'a VerifiedCheckpoint],
) -> Result<Option<&'a VerifiedCheckpoint>, ProtocolError> {
    let Some(first) = candidates.first() else {
        return Ok(None);
    };
    let mut ids = BTreeMap::new();
    for checkpoint in candidates {
        if checkpoint.manifest.dataset_id != first.manifest.dataset_id {
            return Err(ProtocolError::Invalid(
                "checkpoint candidates belong to different datasets".into(),
            ));
        }
        if let Some(previous) = ids.insert(&checkpoint.manifest.commit_id, &checkpoint.manifest)
            && previous != &checkpoint.manifest
        {
            return Err(ProtocolError::Invalid(
                "checkpoint ID has conflicting manifests".into(),
            ));
        }
    }
    let epoch = candidates
        .iter()
        .map(|checkpoint| checkpoint.manifest.epoch)
        .max()
        .unwrap();
    Ok(candidates
        .iter()
        .copied()
        .filter(|checkpoint| checkpoint.manifest.epoch == epoch)
        .filter(|checkpoint| {
            !candidates.iter().any(|other| {
                other.manifest.epoch == epoch
                    && frontier_dominates(
                        &other.manifest.covered_frontier,
                        &checkpoint.manifest.covered_frontier,
                    )
                    || other.manifest.epoch == epoch
                        && checkpoint
                            .manifest
                            .covered_frontier
                            .iter()
                            .all(|(replica, sequence)| {
                                other
                                    .manifest
                                    .covered_frontier
                                    .get(replica)
                                    .copied()
                                    .unwrap_or_default()
                                    >= *sequence
                            })
                        && other
                            .manifest
                            .parent_commit_ids
                            .contains(&checkpoint.manifest.commit_id)
            })
        })
        .max_by_key(|checkpoint| &checkpoint.manifest.commit_id))
}

#[derive(Debug)]
pub struct VerifiedOplogBatch {
    records: Vec<OplogRecord>,
    covered_frontier: Frontier,
}

impl VerifiedOplogBatch {
    pub fn records(&self) -> &[OplogRecord] {
        &self.records
    }
    pub fn covered_frontier(&self) -> &Frontier {
        &self.covered_frontier
    }
}

pub fn validate_frontier_continuity(
    base: &Frontier,
    records: &[OplogRecord],
    covered: &Frontier,
) -> Result<(), ProtocolError> {
    validate_frontier(base)?;
    validate_frontier(covered)?;
    let mut actual = base.clone();
    let mut operations = BTreeSet::new();
    for record in records {
        record.validate()?;
        let previous = actual.get(&record.replica_id).copied().unwrap_or_default();
        let next = previous
            .0
            .checked_add(1)
            .ok_or_else(|| ProtocolError::Invalid("replica sequence exhausted".into()))?;
        if record.seq.0 != next {
            return Err(ProtocolError::IncompleteBatch(format!(
                "sequence gap for {}: expected {next}, received {}",
                record.replica_id, record.seq.0
            )));
        }
        if !operations.insert(&record.op_id) {
            return Err(ProtocolError::Invalid("duplicate operation ID".into()));
        }
        actual.insert(record.replica_id.clone(), record.seq);
    }
    actual.retain(|_, sequence| sequence.0 != 0);
    let mut expected = covered.clone();
    expected.retain(|_, sequence| sequence.0 != 0);
    if actual != expected {
        return Err(ProtocolError::IncompleteBatch(
            "covered frontier has missing dependencies or inconsistent sequences".into(),
        ));
    }
    Ok(())
}

pub fn verify_oplog_batch(
    manifest: &CommitManifest,
    objects: &[&[u8]],
    base: &Frontier,
) -> Result<VerifiedOplogBatch, ProtocolError> {
    manifest.validate()?;
    if manifest.commit_type != CommitType::OplogBatch {
        return Err(ProtocolError::Invalid("expected oplog commit".into()));
    }
    if objects.len() != manifest.objects.len() {
        return Err(ProtocolError::IncompleteBatch(
            "oplog object missing".into(),
        ));
    }
    let mut records = Vec::new();
    let mut groups = BTreeSet::new();
    for (object, bytes) in manifest.objects.iter().zip(objects) {
        verify_object(object, bytes)?;
        let segment: Vec<OplogRecord> = crate::decode_current_jsonl(*bytes, ObjectRole::Oplog)?;
        if segment.first().map(|record| record.seq) != object.start_seq
            || segment.last().map(|record| record.seq) != object.end_seq
        {
            return Err(ProtocolError::Invalid(
                "segment range disagrees with descriptor".into(),
            ));
        }
        if !object
            .path
            .starts_with(&format!("oplogs/{}/", manifest.replica_id))
        {
            return Err(ProtocolError::Invalid(
                "oplog path disagrees with publisher replica".into(),
            ));
        }
        let mut previous_group = None;
        for record in &segment {
            if record.dataset_id != manifest.dataset_id
                || record.epoch != manifest.epoch
                || record.replica_id != manifest.replica_id
            {
                return Err(ProtocolError::Invalid(
                    "operation header disagrees with commit".into(),
                ));
            }
            if previous_group != Some(&record.tx_group_id) {
                if !groups.insert(record.tx_group_id.clone()) {
                    return Err(ProtocolError::Invalid(
                        "transaction group is split or interleaved".into(),
                    ));
                }
                previous_group = Some(&record.tx_group_id);
            }
        }
        records.extend(segment);
    }
    validate_frontier_continuity(base, &records, &manifest.covered_frontier)?;
    Ok(VerifiedOplogBatch {
        records,
        covered_frontier: manifest.covered_frontier.clone(),
    })
}
