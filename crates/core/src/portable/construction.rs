use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRequest {
    pub captured_at: i64,
    pub snapshot: Value,
}

/// Supplies desktop-only metadata for a web export; learning state is always required.
pub fn build_learning_snapshot(
    mut value: Value,
    captured_at: i64,
) -> Result<LearningSnapshot, LearningError> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| LearningError::Invalid("Snapshot must be an object".into()))?;
    if object.get("snapshot_version") != Some(&json!(6)) {
        return Err(LearningError::Invalid(
            "Snapshot construction requires version 6".into(),
        ));
    }
    for field in [
        "batches",
        "speech_sources",
        "speech_owners",
        "speech_tasks",
        "audio_versions",
        "audio_selections",
        "audio_imports",
        "legacy_audio",
        "audio_operations",
        "audio_publications",
        "audio_repairs",
    ] {
        object.entry(field).or_insert_with(|| json!([]));
    }
    object
        .entry("dictionary_catalog")
        .or_insert(serde_json::to_value(DictionaryCatalog::default())?);
    let preferences = object
        .get_mut("preferences")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| LearningError::Invalid("Snapshot requires preferences".into()))?;
    preferences
        .entry("speech")
        .or_insert(serde_json::to_value(SpeechPreferences::default())?);
    preferences
        .entry("interface")
        .or_insert(serde_json::to_value(InterfacePreferences::default())?);
    preferences
        .entry("conjugation")
        .or_insert(serde_json::to_value(SnapshotConjugationPreferences {
            mode: ConjugationMode::default(),
            block_order: ConjugationBlockOrder::default(),
        })?);
    snapshot_validation::read_learning_snapshot(serde_json::to_vec(&value)?.as_slice(), captured_at)
}

pub fn snapshot_build_json(input: &str) -> String {
    let result = snapshot_validation::unique_json(input.as_bytes())
        .and_then(|value| Ok(serde_json::from_value::<SnapshotRequest>(value)?))
        .and_then(|request| build_learning_snapshot(request.snapshot, request.captured_at));
    encode(result)
}

pub fn snapshot_read_json(input: &str) -> String {
    let result = snapshot_validation::unique_json(input.as_bytes())
        .and_then(|value| Ok(serde_json::from_value::<SnapshotRequest>(value)?))
        .and_then(|request| {
            snapshot_validation::read_learning_snapshot(
                serde_json::to_vec(&request.snapshot)?.as_slice(),
                request.captured_at,
            )
        });
    encode(result)
}

fn encode<T: Serialize>(result: Result<T, LearningError>) -> String {
    serde_json::to_string(&result.map_err(|error| error.to_string()))
        .expect("snapshot values are finite")
}

use std::collections::HashSet;

fn retain_confirmed_speech(snapshot: &mut LearningSnapshot) {
    let mut keys: HashSet<String> = snapshot
        .speech_owners
        .iter()
        .map(|owner| owner.semantic_key.clone())
        .collect();
    keys.extend(
        snapshot
            .batches
            .iter()
            .flat_map(|batch| batch.items.iter())
            .filter_map(|item| item.semantic_key.clone()),
    );
    keys.extend(
        snapshot
            .audio_operations
            .iter()
            .map(|operation| operation.semantic_key.clone()),
    );
    keys.extend(
        snapshot
            .audio_repairs
            .iter()
            .filter_map(|repair| repair.semantic_key.clone()),
    );
    keys.extend(
        snapshot
            .audio_selections
            .iter()
            .filter_map(|selection| selection.desired_key.clone()),
    );
    let mut locators: HashSet<String> = snapshot
        .audio_selections
        .iter()
        .flat_map(|selection| [&selection.current_version, &selection.previous_version])
        .filter_map(|locator| locator.clone())
        .collect();
    locators.extend(
        snapshot
            .audio_publications
            .iter()
            .map(|publication| publication.locator.clone()),
    );
    for version in &snapshot.audio_versions {
        if locators.contains(&version.locator) {
            keys.extend(version.semantic_key.clone());
        }
    }
    snapshot
        .speech_sources
        .retain(|source| keys.contains(&source.semantic_key));
    for source in &snapshot.speech_sources {
        locators.extend(source.current_version.clone());
        locators.extend(source.pending_version.clone());
    }
    snapshot
        .speech_tasks
        .retain(|task| keys.contains(&task.semantic_key));
    snapshot.audio_versions.retain(|version| {
        locators.contains(&version.locator)
            || version
                .semantic_key
                .as_ref()
                .is_some_and(|key| keys.contains(key))
    });
}

fn classify_snapshot_audio(snapshot: &mut LearningSnapshot, captured_at: i64) {
    let pending: HashSet<_> = snapshot
        .speech_sources
        .iter()
        .filter_map(|source| source.pending_version.clone())
        .collect();
    let mut included: HashSet<String> = snapshot
        .audio_selections
        .iter()
        .filter_map(|selection| selection.current_version.clone())
        .collect();
    included.extend(
        snapshot
            .audio_selections
            .iter()
            .filter(|selection| {
                selection
                    .previous_until
                    .is_some_and(|until| until > captured_at)
            })
            .filter_map(|selection| selection.previous_version.clone()),
    );
    let expired: HashSet<_> = snapshot
        .audio_selections
        .iter()
        .filter(|selection| {
            selection
                .previous_until
                .is_some_and(|until| until <= captured_at)
        })
        .filter_map(|selection| selection.previous_version.clone())
        .collect();
    for version in &mut snapshot.audio_versions {
        if included.contains(&version.locator)
            && version.context == "word"
            && version.gc_state == "live"
        {
            version.payload_status = match version.verification.as_str() {
                "missing" => AudioPayloadStatus::SourceMissing,
                "invalid" | "suspect" => AudioPayloadStatus::SourceInvalid,
                _ => AudioPayloadStatus::Included,
            };
            version.exclusion_reason = None;
        } else {
            version.exclusion_reason = Some(
                if expired.contains(&version.locator) || version.gc_state != "live" {
                    AudioExclusionReason::Expired
                } else if !version.sealed
                    || pending.contains(&version.locator)
                    || snapshot
                        .audio_publications
                        .iter()
                        .any(|publication| publication.locator == version.locator)
                {
                    AudioExclusionReason::Unpublished
                } else {
                    AudioExclusionReason::NotSelected
                },
            );
        }
    }
}

pub fn complete_capture(
    mut snapshot: LearningSnapshot,
    captured_at: i64,
) -> Result<LearningSnapshot, LearningError> {
    for (index, rating) in snapshot.ratings.iter_mut().enumerate() {
        rating.sequence = index as u64 + 1;
    }
    retain_confirmed_speech(&mut snapshot);
    classify_snapshot_audio(&mut snapshot, captured_at);
    snapshot_validation::validate_learning_snapshot(&snapshot, captured_at)?;
    Ok(snapshot)
}
