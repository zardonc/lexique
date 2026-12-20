use super::{baseline_values, canonical_sync_id, journal};
use crate::{StorageError, sync};
use lexique_sync as wire;
use rusqlite::{Connection, params};
use wire::{EntityIdentity, OplogRecord};

pub(super) fn candidates(
    db: &Connection,
    local: &EntityIdentity,
) -> Result<Vec<OplogRecord>, StorageError> {
    let rows = db.prepare("SELECT record_json FROM (SELECT record_json FROM sync_operation_records WHERE record_json IS NOT NULL UNION ALL SELECT payload_json AS record_json FROM sync_outbox) WHERE json_extract(record_json,?3)=?1 AND (json_extract(record_json,?4)=?2 OR json_extract(record_json,?4) IN (SELECT alias_sync_id FROM sync_identity_aliases WHERE entity_kind=?1 AND canonical_sync_id=?2))")?
        .query_map(params![sync::kind_key(local.entity_kind),local.sync_id,sync::JSON_ENTITY_KIND,sync::JSON_ENTITY_SYNC_ID],|r|r.get::<_,String>(0))?
        .collect::<Result<Vec<_>,_>>()?;
    let mut candidates = Vec::new();
    for json in rows {
        let candidate = sync::decode_local_operation(&json)?;
        if let Some(identity) = &candidate.entity
            && identity.entity_kind == local.entity_kind
            && canonical_sync_id(db, identity.entity_kind, &identity.sync_id)? == local.sync_id
        {
            candidates.push(candidate);
        }
    }
    Ok(candidates)
}

pub(super) fn context(
    db: &Connection,
    roots: impl IntoIterator<Item = String>,
) -> Result<wire::merge::MergeContext, StorageError> {
    let mut context = wire::merge::MergeContext::default();
    let mut pending: Vec<_> = roots.into_iter().collect();
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let baselines = baseline_values(db, &id)?;
        if !baselines.is_empty() {
            context.baselines.insert(id.clone(), baselines);
        }
        if let Some(op) = journal(db, &id)? {
            pending.extend(op.entity.as_ref().and_then(|e| e.parent_op_id.clone()));
            pending.extend(wire::merge::ancestry_parent(&op));
            if let wire::Operation::ConflictResolve(r) = &op.operation {
                pending.extend(r.branch_a_op_ids.iter().chain(&r.branch_b_op_ids).cloned());
            }
            context.operations.insert(id, op);
        }
    }
    Ok(context)
}

pub(super) fn operation_roots(op: &OplogRecord) -> Vec<String> {
    op.entity
        .as_ref()
        .and_then(|e| e.parent_op_id.clone())
        .into_iter()
        .collect()
}
