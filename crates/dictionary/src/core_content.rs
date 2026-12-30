//! Read-only grades and examples, separate from the persisted core sense shape.

use std::collections::{BTreeSet, HashSet};

use lexique_core::dictionary::FieldSource;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{
    DictionaryError,
    cefr::{Level, Query},
    failure,
    mdx::MAX_RESPONSE_BYTES,
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Grade {
    pub value: Level,
    pub source: FieldSource,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub fr: String,
    pub zh: Option<String>,
    pub en: Option<String>,
    pub source: FieldSource,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    Checked,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub sense_id: String,
    pub level: Option<Grade>,
    pub examples: Vec<Example>,
    pub review_status: ReviewStatus,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuiltinGrade {
    sense_id: String,
    key: String,
    pos: String,
    source_headword: String,
    level: Option<Level>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinGrades {
    format_version: u32,
    content_version: String,
    entries: Vec<BuiltinGrade>,
}

impl BuiltinGrades {
    pub fn parse(value: &str) -> Result<Self, DictionaryError> {
        let result: Self = serde_json::from_str(value)
            .map_err(|error| failure("corrupt", "Invalid built-in CEFR resource", error))?;
        let mut identities = HashSet::new();
        if result.format_version != 1
            || !text(&result.content_version, 200)
            || result.entries.iter().any(|entry| {
                !text(&entry.sense_id, 128)
                    || !text(&entry.key, 200)
                    || !text(&entry.source_headword, 200)
                    || !text(&entry.pos, 16)
                    || !identities.insert(entry.sense_id.clone())
            })
        {
            return Err(failure(
                "corrupt",
                "Invalid built-in CEFR bindings",
                "unsupported format or invalid identity",
            ));
        }
        Ok(result)
    }

    pub fn graded_senses(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.level.is_some())
            .count()
    }

    pub fn lookup(&self, query: &Query) -> Option<Level> {
        let levels: BTreeSet<_> = self
            .entries
            .iter()
            .filter(|entry| {
                entry.key == query.key.trim()
                    && query.sense.as_ref().is_none_or(|sense| {
                        entry.sense_id == sense.sense_id
                            && entry.pos == sense.pos
                            && entry.source_headword == sense.source_headword
                    })
            })
            .filter_map(|entry| entry.level)
            .collect();
        (levels.len() == 1).then(|| *levels.first().unwrap())
    }
}

fn text(value: &str, maximum: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= maximum
        && !value.chars().any(char::is_control)
}

impl Content {
    fn validate(&self) -> Result<(), String> {
        if !text(&self.sense_id, 128) || self.examples.len() > 3 {
            return Err("Invalid core content identity or example count".into());
        }
        if let Some(level) = &self.level {
            level.source.validate()?;
        }
        for example in &self.examples {
            if !text(&example.fr, 200)
                || [&example.zh, &example.en]
                    .iter()
                    .any(|value| value.as_ref().is_some_and(|value| !text(value, 1000)))
            {
                return Err("Invalid core example text".into());
            }
            example.source.validate()?;
        }
        Ok(())
    }
}

pub(crate) fn load(
    connection: &Connection,
    identities: &HashSet<String>,
) -> Result<Vec<Content>, DictionaryError> {
    let format: Option<String> = connection
        .query_row(
            "SELECT value FROM metadata WHERE key='core_content_format'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failure("corrupt", "Invalid core content metadata", error))?;
    match format.as_deref() {
        None => return Ok(Vec::new()),
        Some("1") => {}
        _ => {
            return Err(failure(
                "unsupported",
                "Unsupported core content format",
                "expected version 1",
            ));
        }
    }
    let mut statement = connection
        .prepare("SELECT payload FROM core_content WHERE sense_id=?1")
        .map_err(|error| failure("corrupt", "Could not read core content", error))?;
    let mut result = Vec::new();
    let mut bytes = 0;
    for identity in identities {
        let payload: Option<String> = statement
            .query_row([identity], |row| row.get(0))
            .optional()
            .map_err(|error| failure("corrupt", "Invalid core content record", error))?;
        let Some(payload) = payload else { continue };
        bytes += payload.len();
        if bytes > MAX_RESPONSE_BYTES {
            return Err(failure(
                "limit",
                "Core content exceeds the response limit",
                "maximum 4 MiB",
            ));
        }
        let content: Content = serde_json::from_str(&payload)
            .map_err(|error| failure("corrupt", "Invalid core content", error))?;
        content
            .validate()
            .map_err(|error| failure("corrupt", "Invalid core content", error))?;
        if &content.sense_id != identity {
            return Err(failure(
                "corrupt",
                "Invalid core content binding",
                "sense identity differs",
            ));
        }
        result.push(content);
    }
    result.sort_by(|left, right| left.sense_id.cmp(&right.sense_id));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cefr::Sense;

    #[test]
    fn built_in_grades_require_the_saved_sense_binding_and_keep_unknowns() {
        let grades = BuiltinGrades::parse(r#"{"format_version":1,"content_version":"test-v1","entries":[
            {"sense_id":"etre-aux","key":"être","source_headword":"être","pos":"AUX","level":"A1"},
            {"sense_id":"etre-noun","key":"être","source_headword":"être","pos":"NOM","level":null}] }"#).unwrap();
        let mut query = Query {
            key: "être".into(),
            sense: Some(Sense {
                sense_id: "etre-aux".into(),
                pos: "AUX".into(),
                source_headword: "être".into(),
            }),
        };
        assert_eq!(grades.lookup(&query), Some(Level::A1));
        query.key = "avoir".into();
        assert_eq!(grades.lookup(&query), None);
        query.key = "être".into();
        query.sense.as_mut().unwrap().sense_id = "etre-noun".into();
        query.sense.as_mut().unwrap().pos = "NOM".into();
        assert_eq!(grades.lookup(&query), None);
        assert_eq!(grades.graded_senses(), 1);
    }
}
