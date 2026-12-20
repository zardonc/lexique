use super::LearningError as StorageError;
use crate::scheduling::{Card, Scheduled};
use lexique_sync as wire;
pub fn local_scheduled(result: &wire::Scheduled) -> Result<Scheduled, StorageError> {
    Ok(Scheduled {
        card: local_card(&result.card)?,
        elapsed_days: result.elapsed_days,
        step_seconds: result.step_seconds,
        interval_days: result.interval_days,
        model: convert(&result.model)?,
        retention_percent: result.retention_percent,
        timezone_database: result.timezone_database.clone(),
    })
}
pub fn validate_vocabulary(
    content: &wire::VocabularyContent,
) -> Result<super::vocabulary::StoredSnapshot, StorageError> {
    let stored = super::vocabulary::StoredSnapshot {
        reference: convert(&content.reference)?,
        digest: convert(&content.digest)?,
        import_source: convert(&content.import_source)?,
    };
    let headword = super::normalize_headword(&content.headword);
    super::vocabulary::validate(&super::SaveRequest {
        operation: "checkpoint-import".into(),
        headword: headword.clone(),
        notes: content.notes.clone(),
        example_fr: content.example_fr.clone(),
        example_zh: content.example_zh.clone(),
        example_source: convert(&content.example_source)?,
        example_sense: content.example_sense,
        more_examples: convert(&content.more_examples)?,
        id: None,
        revision: None,
        category_ids: vec![],
    })?;
    if let Some(reference) = &stored.reference {
        super::vocabulary::validate_core_digest(&headword, reference, &stored.digest)?;
        if stored.digest.is_empty() {
            return Err(invalid("Checkpoint dictionary digest is empty"));
        }
    } else if stored.import_source.is_none() || !stored.digest.is_empty() {
        return Err(invalid(
            "Checkpoint record needs a dictionary reference or import source",
        ));
    }
    if let Some(source) = &stored.import_source {
        source.validate()?;
    }
    if content
        .example_sense
        .is_some_and(|v| v as usize >= stored.digest.len())
        || content
            .more_examples
            .iter()
            .any(|e| e.sense.is_some_and(|v| v as usize >= stored.digest.len()))
    {
        return Err(invalid("Checkpoint example sense is outside its digest"));
    }
    validate_record_time(content.created_at.0, content.updated_at.0)?;
    Ok(stored)
}
pub fn validate_record_time(created: i64, updated: i64) -> Result<(), StorageError> {
    if !(0..=9_007_199_254_740_991).contains(&created)
        || !(created..=9_007_199_254_740_991).contains(&updated)
    {
        return Err(invalid("Invalid checkpoint record timestamps"));
    }
    Ok(())
}
pub fn local_card(card: &wire::CardState) -> Result<Card, StorageError> {
    let card = Card {
        phase: convert(&card.phase)?,
        memory: convert(&card.memory)?,
        last_review_at: card.last_review_at.map(|t| t.0),
        due_at: card.due_at.map(|t| t.0),
    };
    crate::scheduling::validate_card(&card).map_err(StorageError::Invalid)?;
    Ok(card)
}
pub fn invalid(message: &str) -> StorageError {
    StorageError::Invalid(message.into())
}
pub fn protocol_error(error: wire::ProtocolError) -> StorageError {
    invalid(&error.to_string())
}
pub fn convert<T: serde::Serialize, U: serde::de::DeserializeOwned>(
    value: &T,
) -> Result<U, StorageError> {
    Ok(serde_json::from_value(serde_json::to_value(value)?)?)
}
pub fn sql_counter(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| invalid("Counter exceeds SQLite range"))
}
pub fn kind_key(kind: wire::EntityKind) -> &'static str {
    match kind {
        wire::EntityKind::Vocabulary => "vocabulary",
        wire::EntityKind::Grammar => "grammar",
        wire::EntityKind::Card => "card",
        wire::EntityKind::Category => "category",
    }
}
