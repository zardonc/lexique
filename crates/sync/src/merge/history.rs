use super::MergeContext;
use crate::{Operation, OplogRecord, SnapshotRating, SnapshotRecord};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub fn history_parent(row: &SnapshotRecord) -> Option<String> {
    match row {
        SnapshotRecord::Rating(r) => r.parent_op_id.clone(),
        SnapshotRecord::Undo(r) => r.parent_op_id.clone(),
        _ => None,
    }
}

pub fn history_operation_parent(op: &OplogRecord) -> Option<String> {
    match &op.operation {
        Operation::ConflictResolve(r) => r.selected_branch.clone(),
        _ => op.entity.as_ref().and_then(|e| e.parent_op_id.clone()),
    }
}

pub fn active_history(ctx: &MergeContext, head: &str) -> Result<Vec<String>, String> {
    let mut active = Vec::new();
    let mut next = Some(head.to_owned());
    let mut seen = HashSet::new();
    while let Some(id) = next {
        if !seen.insert(id.clone()) {
            return Err("Review history ancestry cycle".into());
        }
        active.push(id.clone());
        next = if let Some(row) = ctx.history.get(&id) {
            history_parent(row)
        } else if let Some(op) = ctx.operations.get(&id) {
            history_operation_parent(op)
        } else {
            if let Some(baseline) = ctx.baseline_history.get(&id) {
                active.extend(baseline.iter().cloned());
            }
            None
        };
    }
    Ok(active)
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProjectedRating {
    pub rating: SnapshotRating,
    pub undo_operation: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HistoryProjection {
    pub inactive_ratings: Vec<String>,
    pub ratings: Vec<ProjectedRating>,
}

pub fn project_history(rows: &[SnapshotRecord]) -> HistoryProjection {
    let undos: BTreeMap<_, _> = rows
        .iter()
        .filter_map(|r| match r {
            SnapshotRecord::Undo(u) if u.active => {
                Some((u.undo.rating_op_id.clone(), u.op_id.clone()))
            }
            _ => None,
        })
        .collect();
    let ratings = rows
        .iter()
        .filter_map(|row| match row {
            SnapshotRecord::Rating(r) => Some(ProjectedRating {
                rating: r.clone(),
                undo_operation: undos
                    .get(&r.op_id)
                    .cloned()
                    .or_else(|| (!r.active).then(|| format!("sync-inactive:{}", r.op_id))),
            }),
            _ => None,
        })
        .collect();
    HistoryProjection {
        inactive_ratings: undos.into_keys().collect(),
        ratings,
    }
}
