use super::LearningError as StorageError;
use super::categories::validate_category_ids;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GrammarCard {
    pub id: i64,
    pub question: String,
    pub answer: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GrammarRecord {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub category_ids: Vec<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub card: Option<GrammarCard>,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GrammarSaveRequest {
    pub operation: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub id: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub revision: Option<i64>,
    pub title: String,
    pub body: String,
    pub category_ids: Vec<i64>,
}

#[derive(Debug, Serialize)]
pub struct GrammarSaveResult {
    pub outcome: &'static str,
    pub record: GrammarRecord,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GrammarCardRequest {
    pub operation: String,
    pub id: i64,
    pub revision: i64,
    pub question: String,
    pub answer: String,
}

fn is_ascii_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

pub fn validate_operation(operation: &str) -> Result<(), StorageError> {
    if !is_ascii_identifier(operation) {
        return Err(StorageError::Invalid(
            "Invalid save operation identifier".into(),
        ));
    }
    Ok(())
}

pub fn validate_exchange_id(identity: &str) -> Result<(), StorageError> {
    if !is_ascii_identifier(identity) {
        return Err(StorageError::Invalid(
            "Invalid grammar exchange identity".into(),
        ));
    }
    Ok(())
}

pub fn validate_title(title: &str) -> Result<(), StorageError> {
    if title.trim().is_empty()
        || title.trim().chars().count() > 200
        || title
            .chars()
            .any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}'))
    {
        return Err(StorageError::Invalid(
            "Title must be 1–200 characters on one line".into(),
        ));
    }
    Ok(())
}

pub fn validate_grammar_request(request: &GrammarSaveRequest) -> Result<(), StorageError> {
    validate_operation(&request.operation)?;
    validate_title(&request.title)?;
    validate_category_ids(&request.category_ids)?;
    if request.body.chars().count() > 20_000
        || request.id.is_some() != request.revision.is_some()
        || request
            .id
            .is_some_and(|id| id <= 0 || id > 9_007_199_254_740_991)
        || request
            .revision
            .is_some_and(|revision| revision <= 0 || revision > 9_007_199_254_740_991)
    {
        return Err(StorageError::Invalid(
            "Invalid grammar note content or revision".into(),
        ));
    }
    Ok(())
}

pub fn validate_grammar_card_request(request: &GrammarCardRequest) -> Result<(), StorageError> {
    validate_operation(&request.operation)?;
    if request.id <= 0
        || request.revision <= 0
        || request.id > 9_007_199_254_740_991
        || request.revision > 9_007_199_254_740_991
        || [&request.question, &request.answer]
            .iter()
            .any(|text| text.trim().is_empty() || text.chars().count() > 20_000)
    {
        return Err(StorageError::Invalid(
            "Question and answer must contain 1–20,000 characters".into(),
        ));
    }
    Ok(())
}
