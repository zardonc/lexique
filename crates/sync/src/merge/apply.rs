use crate::{CardState, Operation};
use serde::{Deserialize, Serialize};

/// Local identifiers are opaque host keys; the core never accesses their storage.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ApplyFacts {
    pub local: Option<i64>,
    pub same: Option<i64>,
    pub record: Option<i64>,
    pub category: Option<i64>,
    pub record_deleted: bool,
    pub category_deleted: bool,
    pub owner_deletion: Option<(String, i64)>,
    pub card: Option<i64>,
    pub card_owner: Option<i64>,
    pub progress: Option<CardState>,
    pub rating_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum RecordWrite {
    Insert,
    Update(i64),
    Merge(i64),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum ApplyPlan {
    Record(RecordWrite),
    Paused(i64),
    Category {
        write: RecordWrite,
        merge: Option<i64>,
    },
    Membership {
        record: i64,
        category: i64,
    },
    Ignore,
    DeleteCategory(Option<i64>),
    DeleteRecord(Option<i64>),
    EnsureCard {
        owner: i64,
        write: RecordWrite,
    },
    DeletedCard {
        operation: String,
        at: i64,
    },
    GrammarCard {
        note: i64,
        card: i64,
    },
    Rate(i64),
    Undo(i64),
}

pub fn plan_operation(op: &Operation, facts: &ApplyFacts) -> Result<ApplyPlan, String> {
    let plan = match op {
        Operation::VocabUpsert(_) => {
            let write = match (facts.local, facts.same) {
                (None, Some(id)) => RecordWrite::Merge(id),
                (Some(id), same) => {
                    if same.is_some_and(|other| other != id) {
                        return Err("Headword edit collides with another record".into());
                    }
                    RecordWrite::Update(id)
                }
                (None, None) => RecordWrite::Insert,
            };
            ApplyPlan::Record(write)
        }
        Operation::GrammarUpsert(_) => ApplyPlan::Record(
            facts
                .local
                .map(RecordWrite::Update)
                .unwrap_or(RecordWrite::Insert),
        ),
        Operation::VocabSetPaused(_) | Operation::GrammarSetPaused(_) => {
            ApplyPlan::Paused(facts.local.ok_or("Missing paused record")?)
        }
        Operation::CategoryCreate(_) | Operation::CategoryRename(_) => {
            let (write, merge) = match (facts.local, facts.same) {
                (Some(id), same) => (RecordWrite::Update(id), same.filter(|other| *other != id)),
                (None, Some(id)) => (RecordWrite::Merge(id), None),
                (None, None) => (RecordWrite::Insert, None),
            };
            ApplyPlan::Category { write, merge }
        }
        Operation::CategorySetMembership(_) => match (facts.record, facts.category) {
            (Some(record), Some(category)) => ApplyPlan::Membership { record, category },
            _ if facts.record_deleted || facts.category_deleted => ApplyPlan::Ignore,
            _ => return Err("Membership references a missing entity".into()),
        },
        Operation::CategoryDelete(_) => ApplyPlan::DeleteCategory(facts.local),
        Operation::VocabDelete(_) | Operation::GrammarDelete(_) => {
            ApplyPlan::DeleteRecord(facts.local)
        }
        Operation::CardEnsure(_) => {
            if let Some(owner) = facts.record {
                ApplyPlan::EnsureCard {
                    owner,
                    write: facts
                        .same
                        .map(RecordWrite::Merge)
                        .unwrap_or(RecordWrite::Insert),
                }
            } else if let Some((operation, at)) = &facts.owner_deletion {
                ApplyPlan::DeletedCard {
                    operation: operation.clone(),
                    at: *at,
                }
            } else {
                return Err("Card references a missing record".into());
            }
        }
        Operation::GrammarUpsertCard(_) => {
            let note = facts.local.ok_or("Missing grammar note")?;
            let card = facts.card.ok_or("Missing grammar card")?;
            if facts.card_owner != Some(note) {
                return Err("Grammar card belongs to another note".into());
            }
            ApplyPlan::GrammarCard { note, card }
        }
        Operation::CardRate(c) => {
            let id = facts.local.ok_or("Missing rated card")?;
            if facts.progress.as_ref() != Some(&c.before_state) {
                return Err("Rating does not descend from current card state".into());
            }
            ApplyPlan::Rate(id)
        }
        Operation::CardUndo(c) => {
            let id = facts.local.ok_or("Missing undone card")?;
            if !facts.rating_ids.contains(&c.rating_op_id) {
                return Err("Undo references a missing rating".into());
            }
            ApplyPlan::Undo(id)
        }
        _ => return Err("Unsupported operation family".into()),
    };
    Ok(plan)
}
