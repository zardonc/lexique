use super::LearningError as StorageError;
use crate::dictionary::CORE_DICTIONARY_ID;
use serde::{Deserialize, Serialize};
pub const MAX_DICTIONARIES: usize = 18;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DictionaryCatalogEntry {
    pub id: String,
    pub title: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub content_hash: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DictionaryCatalog {
    pub next_id: u32,
    pub entries: Vec<DictionaryCatalogEntry>,
}

impl Default for DictionaryCatalog {
    fn default() -> Self {
        Self {
            next_id: 1,
            entries: vec![
                DictionaryCatalogEntry {
                    id: CORE_DICTIONARY_ID.into(),
                    title: "Lexique FR–EN–ZH".into(),
                    content_hash: None,
                },
                DictionaryCatalogEntry {
                    id: "builtin".into(),
                    title: "FreeDict fra-zho".into(),
                    content_hash: None,
                },
                DictionaryCatalogEntry {
                    id: "builtin-fra-eng".into(),
                    title: "FreeDict fra-eng 0.4.1".into(),
                    content_hash: None,
                },
            ],
        }
    }
}

pub fn custom_dictionary_number(id: &str) -> Option<u32> {
    id.strip_prefix("mdx-")
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value > 0 && id == format!("mdx-{value}"))
}

pub fn validate_dictionary_catalog(catalog: &DictionaryCatalog) -> Result<(), StorageError> {
    let entries = &catalog.entries;
    if entries.len() > MAX_DICTIONARIES
        || catalog.next_id == 0
        || [CORE_DICTIONARY_ID, "builtin", "builtin-fra-eng"]
            .iter()
            .any(|id| entries.iter().filter(|entry| entry.id == *id).count() != 1)
        || entries.iter().enumerate().any(|(index, entry)| {
            let custom = custom_dictionary_number(&entry.id);
            let builtin = matches!(
                entry.id.as_str(),
                CORE_DICTIONARY_ID | "builtin" | "builtin-fra-eng"
            );
            (!builtin && custom.is_none())
                || custom.is_some_and(|number| number >= catalog.next_id)
                || entry.title.trim().is_empty()
                || entry.title.chars().count() > 200
                || entry.title.chars().any(char::is_control)
                || entries[..index].iter().any(|other| other.id == entry.id)
                || entry.content_hash.as_ref().is_some_and(|hash| {
                    builtin
                        || hash.len() != 64
                        || !hash
                            .bytes()
                            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
                })
        })
    {
        return Err(StorageError::Invalid("Invalid dictionary catalog".into()));
    }
    Ok(())
}

pub fn upgrade_dictionary_catalog(catalog: &mut DictionaryCatalog) {
    let defaults = DictionaryCatalog::default().entries;
    for id in ["builtin-fra-eng", CORE_DICTIONARY_ID] {
        if !catalog.entries.iter().any(|entry| entry.id == id) {
            catalog.entries.push(
                defaults
                    .iter()
                    .find(|entry| entry.id == id)
                    .unwrap()
                    .clone(),
            );
        }
    }
}
