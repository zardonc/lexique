use super::LearningError as StorageError;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LearningCategory {
    pub id: i64,
    pub name: String,
}

pub fn category_name_key(name: &str) -> String {
    name.trim()
        .nfc()
        .flat_map(char::to_lowercase)
        .nfc()
        .collect()
}

pub fn validate_category_ids(ids: &[i64]) -> Result<(), StorageError> {
    let mut unique = std::collections::HashSet::new();
    if ids
        .iter()
        .any(|id| *id <= 0 || *id > 9_007_199_254_740_991 || !unique.insert(id))
    {
        return Err(StorageError::Invalid(
            "Invalid or duplicate category identity".into(),
        ));
    }
    Ok(())
}
