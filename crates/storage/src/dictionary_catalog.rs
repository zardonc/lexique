use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use std::collections::BTreeSet;

use crate::StorageError;

pub use lexique_core::portable::dictionary_catalog::MAX_DICTIONARIES;

pub const DICTIONARY_CATALOG_KEY: &str = "dictionary-settings";
pub use lexique_core::portable::dictionary_catalog::{DictionaryCatalog, DictionaryCatalogEntry};

pub fn custom_dictionary_number(id: &str) -> Option<u32> {
    lexique_core::portable::dictionary_catalog::custom_dictionary_number(id)
}

pub fn validate_dictionary_catalog(catalog: &DictionaryCatalog) -> Result<(), StorageError> {
    lexique_core::portable::dictionary_catalog::validate_dictionary_catalog(catalog)
        .map_err(Into::into)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyEntry {
    id: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyCatalog {
    next_id: u32,
    dictionaries: Vec<LegacyEntry>,
}

pub(crate) fn upgrade_dictionary_catalog(catalog: &mut DictionaryCatalog) {
    lexique_core::portable::dictionary_catalog::upgrade_dictionary_catalog(catalog)
}

pub fn read_dictionary_catalog(connection: &Connection) -> Result<DictionaryCatalog, StorageError> {
    let json: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [DICTIONARY_CATALOG_KEY],
            |row| row.get(0),
        )
        .optional()?;
    let mut catalog = match json {
        None => DictionaryCatalog::default(),
        Some(json) => match serde_json::from_str::<DictionaryCatalog>(&json) {
            Ok(catalog) => catalog,
            Err(_) => {
                let legacy: LegacyCatalog = serde_json::from_str(&json)?;
                let entries: Vec<_> = legacy
                    .dictionaries
                    .into_iter()
                    .map(|entry| DictionaryCatalogEntry {
                        id: entry.id,
                        title: entry.title,
                        content_hash: None,
                    })
                    .collect();
                DictionaryCatalog {
                    next_id: legacy.next_id,
                    entries,
                }
            }
        },
    };
    upgrade_dictionary_catalog(&mut catalog);
    validate_dictionary_catalog(&catalog)?;
    Ok(catalog)
}

pub fn write_dictionary_catalog(
    connection: &Connection,
    catalog: &DictionaryCatalog,
) -> Result<(), StorageError> {
    validate_dictionary_catalog(catalog)?;
    connection.execute(
        "INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [DICTIONARY_CATALOG_KEY, &serde_json::to_string(catalog)?],
    )?;
    Ok(())
}

pub fn referenced_custom_dictionary_ids(
    connection: &Connection,
) -> Result<BTreeSet<u32>, StorageError> {
    fn collect(value: &serde_json::Value, ids: &mut BTreeSet<u32>) {
        match value {
            serde_json::Value::Object(object) => {
                if let Some(id) = object
                    .get("dictionary_id")
                    .and_then(serde_json::Value::as_str)
                    .and_then(custom_dictionary_number)
                {
                    ids.insert(id);
                }
                for value in object.values() {
                    collect(value, ids);
                }
            }
            serde_json::Value::Array(array) => {
                for value in array {
                    collect(value, ids);
                }
            }
            _ => {}
        }
    }
    let mut ids = BTreeSet::new();
    let mut statement = connection.prepare(
        "SELECT snapshot FROM vocabulary WHERE record_kind='vocabulary' UNION ALL SELECT example_source FROM vocabulary WHERE example_source IS NOT NULL UNION ALL SELECT more_examples FROM vocabulary WHERE record_kind='vocabulary' UNION ALL SELECT request FROM save_operations",
    )?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    for row in rows {
        collect(&serde_json::from_str(&row?)?, &mut ids);
    }
    Ok(ids)
}
