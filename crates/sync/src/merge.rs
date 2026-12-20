//! Host-independent synchronization decisions. Hosts load facts and persist the returned effects.
use crate as wire;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use wire::{EntityIdentity, EntityKind, Operation, OplogRecord};

mod apply;
pub use apply::*;
mod history;
pub use history::*;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MergeContext {
    pub operations: BTreeMap<String, OplogRecord>,
    pub baselines: BTreeMap<String, Vec<wire::ConflictValue>>,
    #[serde(default)]
    pub history: BTreeMap<String, wire::SnapshotRecord>,
    #[serde(default)]
    pub baseline_history: BTreeMap<String, Vec<String>>,
}

impl MergeContext {
    pub fn journal(&self, id: &str) -> Option<OplogRecord> {
        self.operations.get(id).cloned()
    }
    pub fn baseline_values(&self, id: &str) -> Vec<wire::ConflictValue> {
        self.baselines.get(id).cloned().unwrap_or_default()
    }
    pub fn lineage(&self, head: Option<&str>) -> Result<Vec<OplogRecord>, String> {
        lineage(self, head)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MergeDecision {
    pub blocked: bool,
    pub deactivate_incoming: bool,
    pub conflicts: Vec<wire::SnapshotConflict>,
    pub superseded_heads: Vec<String>,
}

pub fn entity_key(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Vocabulary => "vocabulary",
        EntityKind::Grammar => "grammar",
        EntityKind::Category => "category",
        EntityKind::Card => "card",
    }
}

pub fn scheduling_wins(incoming: &wire::SettingsClock, current: &wire::SettingsClock) -> bool {
    (incoming.hlc_ms, incoming.hlc_counter, &incoming.replica_id)
        > (current.hlc_ms, current.hlc_counter, &current.replica_id)
}

pub fn next_scheduling_clock(ms: i64, counter: i64, now: i64) -> Result<(i64, i64), String> {
    if now > ms {
        Ok((now, 0))
    } else {
        Ok((
            ms,
            counter.checked_add(1).ok_or("Scheduling clock overflow")?,
        ))
    }
}

pub fn known_operation(existing_hash: Option<&str>, incoming_hash: &str) -> Result<bool, String> {
    match existing_hash {
        Some(hash) if hash != incoming_hash => {
            Err("Operation ID collision: replica clone or changed remote operation".into())
        }
        Some(_) => Ok(true),
        None => Ok(false),
    }
}

pub fn sequence_is_new(seq: wire::Counter, frontier: wire::Counter) -> Result<bool, String> {
    if seq.0 > frontier.0.saturating_add(1) {
        return Err("Waiting for complete sync batch: sequence gap".into());
    }
    Ok(seq > frontier)
}

pub fn validate_sequence_hash(local: Option<&str>, incoming: &str) -> Result<(), String> {
    if local.is_some_and(|hash| hash != incoming) {
        return Err("Replica sequence collision".into());
    }
    Ok(())
}

pub fn deletion_blocks(
    generation: wire::Counter,
    deleted_generation: Option<wire::Counter>,
) -> bool {
    deleted_generation.is_some_and(|deleted| deleted >= generation)
}

pub fn canonical_identity(
    kind: EntityKind,
    id: &str,
    aliases: &[wire::IdentityAlias],
) -> Result<String, String> {
    let mut id = id.to_owned();
    let mut seen = HashSet::new();
    while seen.insert(id.clone()) {
        match aliases
            .iter()
            .find(|a| a.entity_kind == kind && a.alias_sync_id == id)
        {
            Some(alias) => id = alias.canonical_sync_id.clone(),
            None => return Ok(id),
        }
    }
    Err("Sync identity alias cycle".into())
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IdentityMerge {
    pub canonical: String,
    pub aliases: Vec<String>,
}

pub fn merge_identity(
    existing: &EntityIdentity,
    incoming: &EntityIdentity,
    incoming_id: &str,
) -> IdentityMerge {
    let canonical = existing.sync_id.as_str().min(incoming_id).to_owned();
    let aliases = [
        &incoming.sync_id,
        &incoming_id.to_owned(),
        &existing.sync_id,
    ]
    .into_iter()
    .filter(|id| **id != canonical)
    .cloned()
    .collect();
    IdentityMerge { canonical, aliases }
}

pub fn ancestry_parent(op: &OplogRecord) -> Option<String> {
    match &op.operation {
        Operation::ConflictResolve(r)
            if matches!(r.result, wire::ConflictValue::CardProgress(_)) =>
        {
            r.selected_branch.clone()
        }
        _ => op.entity.as_ref().and_then(|e| e.parent_op_id.clone()),
    }
}

pub fn value(op: &Operation) -> Option<wire::ConflictValue> {
    use wire::ConflictValue as V;
    match op {
        Operation::VocabUpsert(c) => Some(V::Vocabulary(c.clone())),
        Operation::GrammarUpsert(c) => Some(V::Grammar(c.clone())),
        Operation::GrammarUpsertCard(c) => Some(V::GrammarCard(c.clone())),
        Operation::CategoryCreate(c) | Operation::CategoryRename(c) => Some(V::Category(c.clone())),
        Operation::CardRate(c) => Some(V::CardProgress(c.result.card.clone())),
        Operation::CardUndo(c) => Some(V::CardProgress(c.restored_state.clone())),
        Operation::ConflictResolve(c) => Some(c.result.clone()),
        _ => None,
    }
}

fn entity(op: &OplogRecord) -> Result<&EntityIdentity, String> {
    op.entity
        .as_ref()
        .ok_or_else(|| "Sync operation needs an entity".into())
}

pub fn same_content(a: &wire::ConflictValue, b: &wire::ConflictValue) -> bool {
    match (a, b) {
        (wire::ConflictValue::GrammarCard(a), wire::ConflictValue::GrammarCard(b)) => {
            a.card_sync_id == b.card_sync_id
        }
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

fn lineage(ctx: &MergeContext, head: Option<&str>) -> Result<Vec<OplogRecord>, String> {
    let mut chain = Vec::new();
    let mut next = head.map(str::to_owned);
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = next {
        if !seen.insert(id.clone()) {
            return Err("Operation ancestry cycle".into());
        }
        let Some(op) = ctx.journal(&id) else {
            break;
        };
        next = ancestry_parent(&op);
        chain.push(op);
    }
    Ok(chain)
}

pub fn detect_conflict(
    ctx: &MergeContext,
    op: &OplogRecord,
    local: Option<&EntityIdentity>,
    candidates: &[OplogRecord],
) -> Result<MergeDecision, String> {
    let Some(incoming) = value(&op.operation) else {
        return Ok(MergeDecision::default());
    };
    let e = entity(op)?;
    let Some(local) = local else {
        return Ok(MergeDecision::default());
    };
    let candidates = candidates
        .iter()
        .filter(|candidate| {
            value(&candidate.operation).is_some_and(|v| same_content(&v, &incoming))
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut decision = MergeDecision::default();
    let mut ancestors = std::collections::HashSet::new();
    for head in candidates.iter().chain(std::iter::once(op)) {
        // Checkpoint ancestors may have a baseline without a journal record.
        ancestors.extend(head.entity.as_ref().and_then(|e| e.parent_op_id.clone()));
        for ancestor in lineage(
            ctx,
            head.entity.as_ref().and_then(|e| e.parent_op_id.as_deref()),
        )? {
            ancestors.extend(
                ancestor
                    .entity
                    .as_ref()
                    .and_then(|e| e.parent_op_id.clone()),
            );
            ancestors.insert(ancestor.op_id);
        }
        if let Operation::ConflictResolve(r) = &head.operation {
            ancestors.extend(r.branch_a_op_ids.iter().chain(&r.branch_b_op_ids).cloned());
        }
    }
    if ancestors.contains(&op.op_id) {
        return Ok(MergeDecision {
            blocked: true,
            ..MergeDecision::default()
        });
    }
    let mut conflict = false;
    let local_chain = lineage(ctx, local.parent_op_id.as_deref())?;
    let baseline_head = local_chain
        .last()
        .and_then(|o| o.entity.as_ref())
        .and_then(|e| e.parent_op_id.as_deref())
        .or(local.parent_op_id.as_deref());
    if !local_chain
        .iter()
        .any(|o| value(&o.operation).is_some_and(|v| same_content(&v, &incoming)))
        && let Some(head) = baseline_head
        && head != op.op_id
        && !ancestors.contains(head)
        && e.parent_op_id.as_deref() != Some(head)
        && let Some(current) = ctx
            .baseline_values(head)
            .into_iter()
            .find(|v| same_content(v, &incoming))
    {
        let kind = match incoming {
            wire::ConflictValue::CardProgress(_) => wire::ConflictKind::CardProgress,
            wire::ConflictValue::Category(_) => wire::ConflictKind::CategoryRename,
            _ => wire::ConflictKind::NoteContent,
        };
        record_conflict(
            &mut decision,
            &local,
            kind,
            None,
            wire::ConflictBranch {
                op_ids: vec![head.into()],
                value: current,
            },
            wire::ConflictBranch {
                op_ids: std::iter::once(op.op_id.clone())
                    .chain(
                        lineage(ctx, e.parent_op_id.as_deref())?
                            .into_iter()
                            .map(|o| o.op_id),
                    )
                    .collect(),
                value: incoming,
            },
        )?;
        conflict = true;
    }
    decision.superseded_heads = lineage(ctx, e.parent_op_id.as_deref())?
        .into_iter()
        .map(|o| o.op_id)
        .collect();
    for current in candidates
        .iter()
        .filter(|head| !ancestors.contains(&head.op_id) && head.op_id != op.op_id)
        // Same-name creates establish the merged category, not a competing rename.
        .filter(|head| !matches!(head.operation, Operation::CategoryCreate(_)))
    {
        conflict |= detect_pair(ctx, op, local, current, &mut decision)?;
    }
    decision.blocked = conflict;
    decision.deactivate_incoming = conflict && e.entity_kind == EntityKind::Card;
    Ok(decision)
}

fn detect_pair(
    ctx: &MergeContext,
    op: &OplogRecord,
    local: &EntityIdentity,
    head: &OplogRecord,
    decision: &mut MergeDecision,
) -> Result<bool, String> {
    let incoming =
        value(&op.operation).ok_or_else(|| String::from("Sync operation has no conflict value"))?;
    let e = entity(op)?;
    let local_chain = lineage(ctx, Some(&head.op_id))?;
    let remote_chain = lineage(ctx, e.parent_op_id.as_deref())?;
    let Some((current_index, current)) = local_chain
        .iter()
        .enumerate()
        .find(|(_, o)| value(&o.operation).is_some_and(|v| same_content(&v, &incoming)))
    else {
        return Ok(false);
    };
    if remote_chain.iter().any(|o| o.op_id == current.op_id) {
        return Ok(false);
    }
    if local_chain.iter().any(|o| o.op_id == op.op_id) {
        return Ok(true);
    }
    let common = local_chain
        .iter()
        .find(|a| remote_chain.iter().any(|b| a.op_id == b.op_id));
    let branch =
        |head: &OplogRecord, chain: &[OplogRecord]| -> Result<wire::ConflictBranch, String> {
            Ok(wire::ConflictBranch {
                op_ids: std::iter::once(head.op_id.clone())
                    .chain(
                        chain
                            .iter()
                            .take_while(|o| common.is_none_or(|c| o.op_id != c.op_id))
                            .map(|o| o.op_id.clone()),
                    )
                    .collect(),
                value: value(&head.operation)
                    .ok_or_else(|| String::from("Conflict branch has no value"))?,
            })
        };
    let kind = match incoming {
        wire::ConflictValue::CardProgress(_) => wire::ConflictKind::CardProgress,
        wire::ConflictValue::Category(_) => wire::ConflictKind::CategoryRename,
        _ => wire::ConflictKind::NoteContent,
    };
    let a = branch(current, &local_chain[current_index + 1..])?;
    let b = branch(op, &remote_chain)?;
    let mut base = common
        .and_then(|c| value(&c.operation))
        .filter(|v| same_content(v, &incoming));
    if base.is_none() {
        let left = local_chain
            .last()
            .and_then(|o| o.entity.as_ref())
            .and_then(|e| e.parent_op_id.as_deref());
        let right = remote_chain
            .last()
            .and_then(|o| o.entity.as_ref())
            .and_then(|e| e.parent_op_id.as_deref())
            .or(e.parent_op_id.as_deref());
        if let Some(parent) = left.filter(|p| Some(*p) == right) {
            base = ctx
                .baseline_values(parent)
                .into_iter()
                .find(|v| same_content(v, &incoming));
        }
    }
    record_conflict(decision, local, kind, base, a, b)?;
    Ok(true)
}

pub fn make_conflict(
    e: &EntityIdentity,
    kind: wire::ConflictKind,
    base: Option<wire::ConflictValue>,
    mut a: wire::ConflictBranch,
    mut b: wire::ConflictBranch,
) -> Result<wire::SnapshotConflict, String> {
    if a.op_ids.is_empty() || b.op_ids.is_empty() {
        return Err("Conflict branch is empty".into());
    }
    if a.op_ids[0] > b.op_ids[0] {
        std::mem::swap(&mut a, &mut b);
    }
    let id = wire::sha256(
        format!(
            "{}:{}:{}",
            entity_key(e.entity_kind),
            a.op_ids[0],
            b.op_ids[0]
        )
        .as_bytes(),
    )[..32]
        .to_owned();
    Ok(wire::SnapshotConflict {
        conflict_id: id,
        conflict_kind: kind,
        entity: e.clone(),
        base,
        branch_a: a,
        branch_b: b,
    })
}

fn record_conflict(
    decision: &mut MergeDecision,
    e: &EntityIdentity,
    kind: wire::ConflictKind,
    base: Option<wire::ConflictValue>,
    a: wire::ConflictBranch,
    b: wire::ConflictBranch,
) -> Result<(), String> {
    decision.conflicts.push(make_conflict(e, kind, base, a, b)?);
    Ok(())
}

pub fn deletion_conflict(
    ctx: &MergeContext,
    op: &OplogRecord,
    current: Option<&EntityIdentity>,
) -> Result<Option<wire::SnapshotConflict>, String> {
    let e = entity(op)?;
    let Some(current) = current else {
        return Ok(None);
    };
    if current.parent_op_id == e.parent_op_id {
        return Ok(None);
    }
    let Some(head) = current.parent_op_id.as_deref() else {
        return Ok(None);
    };
    if ctx
        .lineage(e.parent_op_id.as_deref())?
        .iter()
        .any(|o| o.op_id == head)
    {
        return Ok(None);
    }
    let values = ctx.baseline_values(head);
    let baseline = values
        .iter()
        .find(|v| !matches!(v, wire::ConflictValue::GrammarCard(_)))
        .cloned()
        .or_else(|| values.into_iter().next());
    let content = ctx
        .journal(head)
        .as_ref()
        .and_then(|o| value(&o.operation))
        .or(baseline)
        .or(ctx
            .lineage(Some(head))?
            .iter()
            .find_map(|o| value(&o.operation)));
    let Some(content) = content else {
        return Ok(None);
    };
    Ok(Some(make_conflict(
        current,
        wire::ConflictKind::NoteContent,
        e.parent_op_id
            .as_deref()
            .and_then(|p| ctx.journal(p))
            .and_then(|o| value(&o.operation)),
        wire::ConflictBranch {
            op_ids: vec![head.into()],
            value: content,
        },
        wire::ConflictBranch {
            op_ids: vec![op.op_id.clone()],
            value: wire::ConflictValue::Deleted(e.entity_kind),
        },
    )?))
}

pub fn deleted_conflict(
    ctx: &MergeContext,
    e: &EntityIdentity,
    op_id: &str,
    content: wire::ConflictValue,
    deletion: &str,
) -> Result<Option<wire::SnapshotConflict>, String> {
    if ctx
        .lineage(Some(deletion))?
        .iter()
        .any(|o| o.op_id == op_id)
    {
        return Ok(None);
    }
    Ok(Some(make_conflict(
        e,
        if e.entity_kind == EntityKind::Card {
            wire::ConflictKind::CardProgress
        } else {
            wire::ConflictKind::NoteContent
        },
        e.parent_op_id
            .as_deref()
            .and_then(|p| ctx.journal(p))
            .and_then(|o| value(&o.operation)),
        wire::ConflictBranch {
            op_ids: vec![deletion.into()],
            value: wire::ConflictValue::Deleted(e.entity_kind),
        },
        wire::ConflictBranch {
            op_ids: vec![op_id.into()],
            value: content,
        },
    )?))
}

pub fn branch_value(c: &wire::SnapshotConflict, id: &str) -> Result<wire::ConflictValue, String> {
    [&c.branch_a, &c.branch_b]
        .into_iter()
        .find(|b| b.op_ids.first().is_some_and(|head| head == id))
        .map(|b| b.value.clone())
        .ok_or_else(|| "Selected operation is outside the target conflict".into())
}

pub fn inferred_branch(c: &wire::SnapshotConflict, result: &wire::ConflictValue) -> Option<String> {
    if !matches!(result, wire::ConflictValue::CardProgress(_))
        || c.branch_a.value == c.branch_b.value
    {
        return None;
    }
    if *result == c.branch_a.value {
        c.branch_a.op_ids.first().cloned()
    } else if *result == c.branch_b.value {
        c.branch_b.op_ids.first().cloned()
    } else {
        None
    }
}

pub fn resolution_write_allowed(
    c: &wire::SnapshotConflict,
    result: &wire::ConflictValue,
    entity_exists: bool,
) -> Result<(), String> {
    if !entity_exists && *result != wire::ConflictValue::Deleted(c.entity.entity_kind) {
        return Err("Confirm deletion of this entity".into());
    }
    Ok(())
}

pub fn validate_resolution(
    c: &wire::SnapshotConflict,
    r: &wire::ResolveConflict,
    entity: &EntityIdentity,
) -> Result<(), String> {
    // Checkpoints retain branch heads while full peers can retain longer ancestry.
    let matches_branch = |a: &[String], b: &[String]| {
        !a.is_empty() && !b.is_empty() && (a.starts_with(b) || b.starts_with(a))
    };
    if !matches_branch(&r.branch_a_op_ids, &c.branch_a.op_ids)
        || !matches_branch(&r.branch_b_op_ids, &c.branch_b.op_ids)
        || r.result.entity_kind() != c.entity.entity_kind
    {
        return Err("Resolution does not match the conflict branches".into());
    }
    if matches!(r.result, wire::ConflictValue::Category(_))
        && r.result != c.branch_a.value
        && r.result != c.branch_b.value
    {
        return Err("Choose one saved category name branch".into());
    }
    if !same_entity(entity, &c.entity) {
        return Err("Resolution does not match the conflict entity".into());
    }
    Ok(())
}

pub fn same_entity(a: &EntityIdentity, b: &EntityIdentity) -> bool {
    a.entity_kind == b.entity_kind && a.generation == b.generation && a.sync_id == b.sync_id
}

pub fn recover_deleted_resolution(
    result: &wire::ResolveConflict,
    entity: &EntityIdentity,
    deleted: bool,
) -> bool {
    deleted && result.result == wire::ConflictValue::Deleted(entity.entity_kind)
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum Resolution {
    Apply(Operation),
    CardProgress {
        state: wire::CardState,
        branch: wire::ConflictBranch,
    },
    Deleted(EntityKind),
}

pub fn resolution(
    c: &wire::SnapshotConflict,
    r: &wire::ResolveConflict,
    deleted: bool,
) -> Result<Resolution, String> {
    let operation = match &r.result {
        wire::ConflictValue::Vocabulary(v) => Operation::VocabUpsert(v.clone()),
        wire::ConflictValue::Grammar(v) => Operation::GrammarUpsert(v.clone()),
        wire::ConflictValue::GrammarCard(v) => Operation::GrammarUpsertCard(v.clone()),
        wire::ConflictValue::Category(v) => Operation::CategoryRename(v.clone()),
        wire::ConflictValue::CardProgress(state) => {
            let selected = match r.selected_branch.as_ref() {
                Some(id)
                    if c.branch_a.op_ids.first() == Some(id) && r.result == c.branch_a.value =>
                {
                    &c.branch_a
                }
                Some(id)
                    if c.branch_b.op_ids.first() == Some(id) && r.result == c.branch_b.value =>
                {
                    &c.branch_b
                }
                None if r.result == c.branch_a.value && r.result != c.branch_b.value => &c.branch_a,
                None if r.result == c.branch_b.value && r.result != c.branch_a.value => &c.branch_b,
                _ => return Err("Choose one saved card schedule branch".into()),
            };
            if selected.op_ids.is_empty() {
                return Err("Selected conflict branch is empty".into());
            }
            return Ok(Resolution::CardProgress {
                state: state.clone(),
                branch: selected.clone(),
            });
        }
        wire::ConflictValue::Deleted(kind) => {
            if !deleted || *kind != c.entity.entity_kind {
                return Err("Entity is not deleted".into());
            }
            return Ok(Resolution::Deleted(*kind));
        }
    };
    Ok(Resolution::Apply(operation))
}

pub fn headword_conflict(
    existing: &EntityIdentity,
    canonical: &str,
    current: wire::VocabularyContent,
    op: &OplogRecord,
) -> Result<wire::SnapshotConflict, String> {
    let Operation::VocabUpsert(content) = &op.operation else {
        return Err("Expected vocabulary content".into());
    };
    make_conflict(
        &EntityIdentity {
            sync_id: canonical.into(),
            ..existing.clone()
        },
        wire::ConflictKind::HeadwordMerge,
        None,
        wire::ConflictBranch {
            op_ids: vec![
                existing
                    .parent_op_id
                    .clone()
                    .unwrap_or_else(|| format!("baseline-{}", existing.sync_id)),
            ],
            value: wire::ConflictValue::Vocabulary(Box::new(current)),
        },
        wire::ConflictBranch {
            op_ids: vec![op.op_id.clone()],
            value: wire::ConflictValue::Vocabulary(content.clone()),
        },
    )
}
