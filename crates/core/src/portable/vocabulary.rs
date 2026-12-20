use super::LearningError as StorageError;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dictionary_id: Option<String>,
    pub dictionary: String,
    pub lookup_key: String,
    pub version: String,
    pub attribution: Option<String>,
    pub license: Option<String>,
    pub source_url: Option<String>,
    pub license_url: Option<String>,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DigestEntry {
    pub pronunciations: Vec<String>,
    pub grammar: Vec<String>,
    pub translation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<crate::dictionary::CoreSense>,
}

pub fn validate_core_digest(
    headword: &str,
    reference: &Reference,
    digest: &[DigestEntry],
) -> Result<(), StorageError> {
    let is_core = reference.dictionary_id.as_deref() == Some(crate::dictionary::CORE_DICTIONARY_ID);
    if is_core && (digest.is_empty() || digest.len() > 200) {
        return Err(StorageError::Invalid(
            "Core records require 1–200 complete senses".into(),
        ));
    }
    let mut senses = std::collections::HashSet::new();
    for entry in digest {
        if let Some(core) = &entry.core {
            if !is_core
                || core.headword.nfc().collect::<String>() != headword
                || reference.lookup_key.nfc().collect::<String>() != headword
                || entry.translation.is_some()
                || entry.pronunciations != [core.ipa.clone()]
                || entry.grammar != [core.pos.clone()]
                || !senses.insert(&core.sense_id)
            {
                return Err(StorageError::Invalid(
                    "Core sense disagrees with its frozen record, provider or digest".into(),
                ));
            }
            core.validate().map_err(StorageError::Invalid)?;
        } else if is_core {
            return Err(StorageError::Invalid(
                "Core record is missing four-field senses".into(),
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub reference: Reference,
    pub digest: Vec<DigestEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ImportSource {
    pub format: NoteFormat,
    pub filename: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NoteFormat {
    Csv,
    Markdown,
    Zip,
}

impl ImportSource {
    pub fn validate(&self) -> Result<(), StorageError> {
        if self.filename.trim().is_empty()
            || self.filename.chars().count() > 255
            || self
                .filename
                .chars()
                .any(|ch| ch.is_control() || ch == '/' || ch == '\\')
        {
            return Err(StorageError::Invalid("Invalid import filename".into()));
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredSnapshot {
    pub reference: Option<Reference>,
    pub digest: Vec<DigestEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_source: Option<ImportSource>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub fr: String,
    pub zh: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Reference>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SaveRequest {
    pub operation: String,
    pub headword: String,
    pub notes: String,
    pub example_fr: String,
    pub example_zh: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example_source: Option<Reference>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub example_sense: Option<u32>,
    pub more_examples: Vec<Example>,
    pub id: Option<i64>,
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub category_ids: Vec<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VocabularyRecord {
    pub id: i64,
    pub headword: String,
    pub reference: Option<Reference>,
    pub digest: Vec<DigestEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_source: Option<ImportSource>,
    pub notes: String,
    pub example_fr: String,
    pub example_zh: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example_source: Option<Reference>,
    pub example_sense: Option<u32>,
    pub more_examples: Vec<Example>,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub category_ids: Vec<i64>,
}

#[derive(Debug, Serialize)]
pub struct SaveResult {
    pub outcome: &'static str,
    pub record: VocabularyRecord,
}

pub fn validate(request: &SaveRequest) -> Result<(), StorageError> {
    super::categories::validate_category_ids(&request.category_ids)?;
    super::grammar::validate_operation(&request.operation)?;
    if request.headword.trim().is_empty()
        || request.headword.chars().count() > 200
        || request.headword.chars().any(char::is_control)
    {
        return Err(StorageError::Invalid(
            "Headword must be 1–200 characters on one line".into(),
        ));
    }
    if request.notes.chars().count() > 20_000 {
        return Err(StorageError::Invalid(
            "Notes exceed 20,000 Unicode characters".into(),
        ));
    }
    if request.example_fr.chars().count() > 20_000 || request.example_zh.chars().count() > 20_000 {
        return Err(StorageError::Invalid(
            "Example exceeds 20,000 Unicode characters".into(),
        ));
    }
    if request.more_examples.len() > 100
        || request
            .more_examples
            .iter()
            .any(|e| e.fr.chars().count() > 20_000 || e.zh.chars().count() > 20_000)
    {
        return Err(StorageError::Invalid(
            "Too many or oversized examples".into(),
        ));
    }
    if request.id.is_some() != request.revision.is_some()
        || request.id.is_some_and(|id| id <= 0)
        || request.revision.is_some_and(|revision| revision <= 0)
    {
        return Err(StorageError::Invalid(
            "Invalid record identity or revision".into(),
        ));
    }
    Ok(())
}

pub fn normalize_save_request_fields(value: &mut serde_json::Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.entry("example_fr").or_insert_with(|| "".into());
        fields.entry("example_zh").or_insert_with(|| "".into());
        fields
            .entry("example_source")
            .or_insert(serde_json::Value::Null);
        fields
            .entry("example_sense")
            .or_insert(serde_json::Value::Null);
        fields
            .entry("more_examples")
            .or_insert_with(|| serde_json::json!([]));
        fields
            .entry("category_ids")
            .or_insert_with(|| serde_json::json!([]));
    }
}

pub fn validate_sort(sort: &str) -> Result<(), StorageError> {
    if [
        "headword-asc",
        "headword-desc",
        "created-asc",
        "created-desc",
        "updated-asc",
        "updated-desc",
        "review-due-asc",
    ]
    .contains(&sort)
    {
        Ok(())
    } else {
        Err(StorageError::Invalid("Invalid vocabulary sort".into()))
    }
}
