//! Bounded JSON boundary shared by native hosts and the single WebAssembly module.
use crate::{learning, portable, scheduling};
use lexique_sync::{self as wire, ProtocolRecord};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

pub fn input_limit(entry: u32) -> Option<usize> {
    match entry {
        1..=3 | 11 | 13 => Some(16 * 1024),
        4 | 12 | 15 | 17..=21 | 25 => Some(1024 * 1024),
        5 | 6 => Some(16 * 1024 * 1024),
        7..=10 | 14 | 16 | 22..=24 | 26 => Some(64 * 1024 * 1024),
        _ => None,
    }
}
pub fn output_limit(entry: u32) -> Option<usize> {
    match entry {
        1 | 11 | 13 => Some(64 * 1024),
        2 | 3 => Some(1024 * 1024),
        4 | 12 | 15 | 17..=26 => Some(2 * 1024 * 1024),
        5 | 6 => Some(32 * 1024 * 1024),
        7..=10 | 14 | 16 => Some(64 * 1024 * 1024),
        _ => None,
    }
}
pub fn error(message: impl Into<String>) -> Vec<u8> {
    serde_json::to_vec(&Result::<(), String>::Err(message.into())).expect("error is finite")
}
fn parse<T: DeserializeOwned>(input: &str) -> Result<T, String> {
    portable::snapshot_validation::unique_json(input.as_bytes())
        .map_err(|e| e.to_string())
        .and_then(|value| serde_json::from_value(value).map_err(|e| e.to_string()))
}
fn encode<T: Serialize>(result: Result<T, String>) -> Vec<u8> {
    serde_json::to_vec(&result).unwrap_or_else(|e| error(format!("Invalid output: {e}")))
}
pub fn execute_json(entry: u32, input: &[u8]) -> Vec<u8> {
    let Some(limit) = input_limit(entry) else {
        return error("Unknown JSON entry");
    };
    if input.len() > limit {
        return error(format!("Input exceeds {limit} byte limit"));
    }
    if entry == 14 {
        let output = portable::web_backup_json(input);
        return if output.len() > output_limit(entry).unwrap() {
            error("Output exceeds entry byte limit")
        } else {
            output
        };
    }
    let Ok(input) = std::str::from_utf8(input) else {
        return error("Request is not UTF-8");
    };
    let output = match entry {
        1 => scheduling::schedule_json(input).into_bytes(),
        2 => learning::usage_json(input).into_bytes(),
        3 => learning::queue_json(input).into_bytes(),
        4 => encode(
            wire::decode_current_json::<wire::CommitManifest>(input.as_bytes())
                .map_err(|e| e.to_string()),
        ),
        5 => encode(
            wire::decode_current_jsonl::<wire::OplogRecord>(
                input.as_bytes(),
                wire::ObjectRole::Oplog,
            )
            .map_err(|e| e.to_string()),
        ),
        6 => encode(parse::<MergeRequest>(input).and_then(merge)),
        7 => portable::snapshot_read_json(input).into_bytes(),
        8 => portable::snapshot_build_json(input).into_bytes(),
        9 => encode(parse::<CheckpointRequest>(input).and_then(|r| {
            r.verify()
                .map(|c| serde_json::to_value(c.records()).expect("validated checkpoint"))
        })),
        10 => encode(parse::<CheckpointSelection>(input).and_then(|r| {
            let checkpoints = r
                .candidates
                .iter()
                .map(CheckpointRequest::verify)
                .collect::<Result<Vec<_>, _>>()?;
            let references = checkpoints.iter().collect::<Vec<_>>();
            wire::select_checkpoint(&references)
                .map(|selected| selected.map(|c| c.manifest().commit_id.clone()))
                .map_err(|e| e.to_string())
        })),
        17 => encode(
            wire::decode_current_json::<wire::MembershipTransition>(input.as_bytes())
                .map_err(|e| e.to_string()),
        ),
        21 => encode(
            wire::decode_current_json::<wire::GcReplacement>(input.as_bytes())
                .map_err(|e| e.to_string()),
        ),
        22 => encode(parse::<GcProofSelection>(input).and_then(|r| {
            wire::select_replacement(&r.dataset_id, &r.replacements)
                .map(|p| p.cloned())
                .map_err(|e| e.to_string())
        })),
        23 => encode(parse::<GcPlanningRequest>(input).and_then(|r| {
            let checkpoints = r
                .candidates
                .iter()
                .map(CheckpointRequest::verify)
                .collect::<Result<Vec<_>, _>>()?;
            wire::plan_gc(&r.request, &checkpoints.iter().collect::<Vec<_>>())
                .map_err(|e| e.to_string())
        })),
        24 => encode(parse::<GcRecoveryRequest>(input).and_then(|r| {
            wire::verify_gc_recovery(&r.replacement, &r.manifests, &r.checkpoints)
                .map_err(|e| e.to_string())
        })),
        25 => encode(
            wire::decode_current_json::<wire::GcReplacement>(input.as_bytes())
                .and_then(|p| p.deletions())
                .map_err(|e| e.to_string()),
        ),
        26 => encode(parse::<GcReplayRequest>(input).and_then(|r| {
            wire::verify_gc_replay(&r.replacement, &r.latest.verify()?, &r.records, &r.frontier)
                .map_err(|e| e.to_string())
        })),
        18 => encode(parse::<MembershipRequest>(input).and_then(|r| {
            wire::select_membership(&r.dataset_id, &r.transitions)
                .map(|m| m.cloned())
                .map_err(|e| e.to_string())
        })),
        19 => encode(
            wire::decode_current_json::<wire::ReplicaAck>(input.as_bytes())
                .map_err(|e| e.to_string()),
        ),
        20 => encode(parse::<RosterRequest>(input).and_then(|r| {
            for ack in &r.acks {
                ack.validate().map_err(|e| e.to_string())?;
            }
            if let Some(m) = &r.membership {
                m.validate().map_err(|e| e.to_string())?;
            }
            Ok(wire::replica_roster(
                r.known,
                &r.acks,
                r.membership.as_ref(),
            ))
        })),
        11 => encode(parse::<HostContext>(input).and_then(|host| {
            host.validate()?;
            Ok(host)
        })),
        12 => encode(parse::<OperationRequest>(input).and_then(OperationRequest::build)),
        13 => encode(
            parse::<crate::learning_host::Request>(input).and_then(crate::learning_host::execute),
        ),
        15 => encode(
            wire::decode_json::<wire::DatasetMetadata>(input.as_bytes()).map_err(|e| e.to_string()),
        ),
        16 => encode(parse::<OplogRequest>(input).and_then(|r| {
            let objects = r.objects.iter().map(|s| s.as_bytes()).collect::<Vec<_>>();
            wire::verify_oplog_batch(&r.manifest, &objects, &r.base)
                .map(|batch| batch.records().to_vec())
                .map_err(|e| e.to_string())
        })),
        _ => unreachable!(),
    };
    if output.len() > output_limit(entry).unwrap() {
        error("Output exceeds entry byte limit")
    } else {
        output
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HostContext {
    pub now: i64,
    pub id: String,
}
impl HostContext {
    pub fn validate(&self) -> Result<(), String> {
        wire::validate_identity(&self.id).map_err(|e| e.to_string())?;
        scheduling::learning_day_for(self.now, "UTC")?;
        if !(0..=9_007_199_254_740_991).contains(&self.now) {
            return Err("Invalid host time".into());
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MembershipRequest {
    dataset_id: String,
    transitions: Vec<wire::MembershipTransition>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RosterRequest {
    known: Vec<String>,
    acks: Vec<wire::ReplicaAck>,
    membership: Option<wire::MembershipTransition>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationRequest {
    host: HostContext,
    dataset_id: String,
    epoch: u32,
    replica_id: String,
    seq: wire::Counter,
    tx_group_id: String,
    entity: Option<wire::EntityIdentity>,
    operation: wire::Operation,
}
impl OperationRequest {
    fn build(self) -> Result<wire::OplogRecord, String> {
        self.host.validate()?;
        wire::validate_identity(&self.tx_group_id).map_err(|e| e.to_string())?;
        let created_at = chrono::DateTime::from_timestamp(self.host.now, 0)
            .ok_or("Invalid host time")?
            .to_rfc3339();
        let record = wire::OplogRecord {
            protocol_version: if self.epoch > 1 { 2 } else { 1 },
            dataset_id: self.dataset_id,
            epoch: self.epoch,
            replica_id: self.replica_id,
            seq: self.seq,
            op_id: self.host.id,
            tx_group_id: self.tx_group_id,
            entity: self.entity,
            created_at,
            operation: self.operation,
        };
        validate_operation(&record)?;
        Ok(record)
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum MergeRequest {
    Conflict {
        context: wire::merge::MergeContext,
        incoming: wire::OplogRecord,
        local: Option<wire::EntityIdentity>,
        candidates: Vec<wire::OplogRecord>,
    },
    HeadwordConflict {
        existing: wire::EntityIdentity,
        canonical: String,
        current: Box<wire::VocabularyContent>,
        incoming: wire::OplogRecord,
    },
    Clock {
        incoming: wire::SettingsClock,
        current: wire::SettingsClock,
        now: i64,
    },
    Delete {
        generation: wire::Counter,
        deleted_generation: Option<wire::Counter>,
    },
    Plan {
        incoming: wire::OplogRecord,
        facts: wire::merge::ApplyFacts,
    },
    History {
        records: Vec<wire::SnapshotRecord>,
    },
    Identity {
        existing: wire::EntityIdentity,
        incoming: wire::EntityIdentity,
    },
    DeletionConflict {
        context: wire::merge::MergeContext,
        incoming: wire::OplogRecord,
        local: Option<wire::EntityIdentity>,
    },
    DeletedConflict {
        context: wire::merge::MergeContext,
        incoming: wire::OplogRecord,
        deletion: String,
    },
    Resolve {
        context: wire::merge::MergeContext,
        incoming: Box<wire::OplogRecord>,
        conflict: wire::SnapshotConflict,
        deleted: bool,
    },
}
fn validate_operation(op: &wire::OplogRecord) -> Result<(), String> {
    op.validate().map_err(|e| e.to_string())?;
    if let Some(content) = wire::merge::value(&op.operation) {
        portable::snapshot_sync::validate_value(&content, content.entity_kind())
            .map_err(|e| e.to_string())?;
    }
    if let wire::Operation::CardRate(r) = &op.operation {
        portable::sync_checkpoint_import::local_card(&r.before_state).map_err(|e| e.to_string())?;
        portable::sync_checkpoint_import::local_scheduled(&r.result).map_err(|e| e.to_string())?;
        if scheduling::learning_day_for(r.reviewed_at.0, &r.timezone)? != r.learning_day {
            return Err("Invalid original rating learning day".into());
        }
    }
    Ok(())
}
fn value<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}
fn validate_merge_context(context: &wire::merge::MergeContext) -> Result<(), String> {
    for op in context.operations.values() {
        validate_operation(op)?;
    }
    for record in context.history.values() {
        record.validate().map_err(|e| e.to_string())?;
    }
    for values in context.baselines.values() {
        for content in values {
            portable::snapshot_sync::validate_value(content, content.entity_kind())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
fn merge(request: MergeRequest) -> Result<Value, String> {
    match request {
        MergeRequest::Conflict {
            context,
            incoming,
            local,
            candidates,
        } => {
            validate_operation(&incoming)?;
            validate_merge_context(&context)?;
            for op in &candidates {
                validate_operation(op)?;
            }
            if let Some(local) = &local {
                local.validate().map_err(|e| e.to_string())?;
            }
            let decision =
                wire::merge::detect_conflict(&context, &incoming, local.as_ref(), &candidates)?;
            for conflict in &decision.conflicts {
                portable::snapshot_sync::validate_conflict(conflict).map_err(|e| e.to_string())?;
            }
            value(decision)
        }
        MergeRequest::HeadwordConflict {
            existing,
            canonical,
            current,
            incoming,
        } => {
            existing.validate().map_err(|e| e.to_string())?;
            wire::validate_identity(&canonical).map_err(|e| e.to_string())?;
            validate_operation(&incoming)?;
            portable::sync_checkpoint_import::validate_vocabulary(&current)
                .map_err(|e| e.to_string())?;
            let conflict =
                wire::merge::headword_conflict(&existing, &canonical, *current, &incoming)?;
            conflict.validate().map_err(|e| e.to_string())?;
            value(conflict)
        }
        MergeRequest::Clock {
            incoming,
            current,
            now,
        } => {
            for clock in [&incoming, &current] {
                wire::validate_identity(&clock.replica_id).map_err(|e| e.to_string())?;
                if clock.hlc_ms.0 > 9_007_199_254_740_991
                    || clock.hlc_counter.0 > 9_007_199_254_740_991
                {
                    return Err("Invalid scheduling clock".into());
                }
            }
            scheduling::learning_day_for(now / 1000, "UTC")?;
            if now < 0 {
                return Err("Invalid host time".into());
            }
            value(
                serde_json::json!({"incoming_wins":wire::merge::scheduling_wins(&incoming,&current),"next_clock":wire::merge::next_scheduling_clock(current.hlc_ms.0 as i64,current.hlc_counter.0 as i64,now)?}),
            )
        }
        MergeRequest::Delete {
            generation,
            deleted_generation,
        } => value(wire::merge::deletion_blocks(generation, deleted_generation)),
        MergeRequest::Plan { incoming, facts } => {
            validate_operation(&incoming)?;
            value(wire::merge::plan_operation(&incoming.operation, &facts)?)
        }
        MergeRequest::History { records } => {
            for record in &records {
                record.validate().map_err(|e| e.to_string())?;
            }
            value(wire::merge::project_history(&records))
        }
        MergeRequest::Identity { existing, incoming } => {
            existing.validate().map_err(|e| e.to_string())?;
            incoming.validate().map_err(|e| e.to_string())?;
            if existing.entity_kind != incoming.entity_kind {
                return Err("Identity kind mismatch".into());
            }
            value(wire::merge::merge_identity(
                &existing,
                &incoming,
                &incoming.sync_id,
            ))
        }
        MergeRequest::DeletionConflict {
            context,
            incoming,
            local,
        } => {
            validate_operation(&incoming)?;
            validate_merge_context(&context)?;
            if let Some(local) = &local {
                local.validate().map_err(|e| e.to_string())?;
            }
            value(wire::merge::deletion_conflict(
                &context,
                &incoming,
                local.as_ref(),
            )?)
        }
        MergeRequest::DeletedConflict {
            context,
            incoming,
            deletion,
        } => {
            validate_operation(&incoming)?;
            validate_merge_context(&context)?;
            portable::snapshot_validation::operation(&deletion).map_err(|e| e.to_string())?;
            let content = wire::merge::value(&incoming.operation).ok_or("No incoming content")?;
            let entity = incoming.entity.as_ref().ok_or("No incoming entity")?;
            value(wire::merge::deleted_conflict(
                &context,
                entity,
                &incoming.op_id,
                content,
                &deletion,
            )?)
        }
        MergeRequest::Resolve {
            context,
            incoming,
            conflict,
            deleted,
        } => {
            validate_operation(&incoming)?;
            validate_merge_context(&context)?;
            portable::snapshot_sync::validate_conflict(&conflict).map_err(|e| e.to_string())?;
            let wire::Operation::ConflictResolve(result) = &incoming.operation else {
                return Err("Expected conflict resolution".into());
            };
            let entity = incoming.entity.as_ref().ok_or("No resolution entity")?;
            wire::merge::validate_resolution(&conflict, result, entity)?;
            wire::merge::resolution_write_allowed(&conflict, &result.result, !deleted)?;
            let decision = wire::merge::resolution(&conflict, result, deleted)?;
            let active = match &decision {
                wire::merge::Resolution::CardProgress { branch, .. } => {
                    wire::merge::active_history(&context, &branch.op_ids[0])?
                }
                _ => Vec::new(),
            };
            value(serde_json::json!({"decision": decision, "active_history": active}))
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckpointRequest {
    manifest: wire::CommitManifest,
    objects: Vec<String>,
}
impl CheckpointRequest {
    fn verify(&self) -> Result<wire::VerifiedCheckpoint, String> {
        let objects = self
            .objects
            .iter()
            .map(|s| s.as_bytes())
            .collect::<Vec<_>>();
        wire::verify_checkpoint(&self.manifest, &objects).map_err(|e| e.to_string())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckpointSelection {
    candidates: Vec<CheckpointRequest>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GcPlanningRequest {
    request: wire::GcRequest,
    candidates: Vec<CheckpointRequest>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GcProofSelection {
    dataset_id: String,
    replacements: Vec<wire::GcReplacement>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GcRecoveryRequest {
    replacement: wire::GcReplacement,
    manifests: Vec<wire::CommitManifest>,
    checkpoints: std::collections::BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GcReplayRequest {
    replacement: wire::GcReplacement,
    latest: CheckpointRequest,
    records: Vec<wire::SnapshotRecord>,
    frontier: wire::Frontier,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OplogRequest {
    manifest: wire::CommitManifest,
    objects: Vec<String>,
    base: wire::Frontier,
}
