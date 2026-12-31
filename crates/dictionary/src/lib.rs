//! Read-only access to admitted dictionary resources, separate from learning data.

use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

pub mod conjugation;
pub mod core;
pub mod core_content;
mod entry;
pub mod frequency;
pub mod matching;
pub mod mdx;
mod snapshot;
pub use entry::{Entry, Sense};
pub use lexique_core::dictionary::CORE_DICTIONARY_ID;

const PROVENANCE: &str =
    include_str!("../../../resources/freedict-fra-zho-2025.11.23/provenance.json");

#[derive(Debug, Deserialize, Serialize)]
pub struct Source {
    pub title: String,
    pub version: String,
    pub attribution: Option<String>,
    pub license: Option<String>,
    pub source_url: Option<String>,
    pub license_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Lookup {
    pub match_kind: MatchKind,
    pub approximate_candidates: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dictionary_id: Option<String>,
    pub source: Source,
    pub sha256: String,
    pub entries: Vec<Entry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub core_content: Vec<core_content::Content>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<LookupWarning>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchKind {
    Exact,
    Approximate,
}

impl MatchKind {
    fn for_candidates(candidates: &[String]) -> Self {
        if candidates.is_empty() {
            Self::Exact
        } else {
            Self::Approximate
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupMode {
    ExactOnly,
    ExactThenApproximate,
}

#[derive(Clone, Debug, Serialize)]
pub struct LookupWarning {
    pub dictionary_id: String,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct DictionaryError {
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for DictionaryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for DictionaryError {}

fn failure(code: &'static str, context: &str, cause: impl std::fmt::Display) -> DictionaryError {
    DictionaryError {
        code,
        message: format!("{context}: {cause}"),
    }
}

fn validate_query(key: &str) -> Result<(), DictionaryError> {
    if key.trim().is_empty() || key.len() > 512 || key.chars().any(char::is_control) {
        return Err(failure(
            "invalid_query",
            "Invalid query",
            "enter 1–512 UTF-8 bytes without control characters",
        ));
    }
    Ok(())
}

pub fn lookup(path: &Path, key: &str, expected_sha256: &str) -> Result<Lookup, DictionaryError> {
    lookup_with_options(path, key, expected_sha256, LookupMode::ExactThenApproximate)
}

pub fn lookup_with_options(
    path: &Path,
    key: &str,
    expected_sha256: &str,
    mode: LookupMode,
) -> Result<Lookup, DictionaryError> {
    validate_query(key)?;
    let connection = snapshot::open(path, expected_sha256, 16_000_000)?;
    let normalized = key.trim().nfc().collect::<String>();
    let mut entries = read_entries(&connection, &normalized)?;
    let mut approximate_candidates = Vec::new();
    if entries.is_empty() && mode == LookupMode::ExactThenApproximate {
        approximate_candidates =
            matching::candidates(&connection, "SELECT DISTINCT key FROM entries", &normalized)?;
        if let Some(candidate) = approximate_candidates.first() {
            entries = read_entries(&connection, candidate)?;
        }
    }
    let lookup = Lookup {
        match_kind: MatchKind::for_candidates(&approximate_candidates),
        approximate_candidates,
        dictionary_id: None,
        source: serde_json::from_str(PROVENANCE)
            .map_err(|error| failure("corrupt", "Invalid source attribution", error))?,
        sha256: expected_sha256.to_owned(),
        entries,
        core_content: Vec::new(),
        warnings: Vec::new(),
    };
    validate_response(&lookup)?;
    Ok(lookup)
}

fn validate_response(lookup: &Lookup) -> Result<(), DictionaryError> {
    if lookup.entries.len() > 200
        || serde_json::to_vec(lookup)
            .map_err(|error| {
                failure(
                    "query_failed",
                    "Could not serialize dictionary response",
                    error,
                )
            })?
            .len()
            > mdx::MAX_RESPONSE_BYTES
    {
        return Err(failure(
            "limit",
            "Dictionary response exceeds the content limit",
            "maximum 200 records and 4 MiB response",
        ));
    }
    Ok(())
}

fn read_entries(connection: &Connection, key: &str) -> Result<Vec<Entry>, DictionaryError> {
    let mut statement = connection.prepare(
        "SELECT ordinal, key, entry_xml FROM entries WHERE key = ?1 COLLATE BINARY ORDER BY ordinal LIMIT 201",
    ).map_err(|error| failure("query_failed", "Could not prepare dictionary query", error))?;
    let rows = statement
        .query_map([key], |row| {
            Ok((
                row.get::<_, u32>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| failure("query_failed", "Dictionary query failed", error))?;
    rows.map(|row| {
        let (ordinal, key, xml) =
            row.map_err(|error| failure("query_failed", "Could not read dictionary entry", error))?;
        entry::parse(ordinal, key, &xml)
            .map_err(|error| failure("corrupt", "Invalid dictionary entry", error))
    })
    .collect()
}
pub mod cefr;
