use rusqlite::{Connection, OptionalExtension};

use crate::StorageError;

pub use lexique_core::portable::conjugation::{ConjugationMode, ConjugationPreferences};

pub fn conjugation_preferences(
    connection: &Connection,
) -> Result<ConjugationPreferences, StorageError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'conjugation-preferences'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match value {
        Some(value) => serde_json::from_str(&value).map_err(|error| {
            StorageError::Invalid(format!("Invalid saved conjugation preferences: {error}"))
        }),
        None => Ok(ConjugationPreferences::default()),
    }
}

pub fn set_conjugation_preferences(
    connection: &Connection,
    preferences: &ConjugationPreferences,
) -> Result<(), StorageError> {
    connection.execute(
        "INSERT INTO app_metadata (key, value) VALUES ('conjugation-preferences', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [serde_json::to_string(preferences)?],
    )?;
    Ok(())
}

pub use lexique_core::portable::conjugation::ConjugationBlockOrder;

pub fn conjugation_block_order(
    connection: &Connection,
) -> Result<ConjugationBlockOrder, StorageError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'conjugation-block-order'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match value {
        Some(value) => serde_json::from_str(&value).map_err(|error| {
            StorageError::Invalid(format!("Invalid saved conjugation block order: {error}"))
        }),
        None => Ok(ConjugationBlockOrder::default()),
    }
}

pub fn set_conjugation_block_order(
    connection: &Connection,
    order: &ConjugationBlockOrder,
) -> Result<(), StorageError> {
    connection.execute(
        "INSERT INTO app_metadata (key, value) VALUES ('conjugation-block-order', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [serde_json::to_string(order)?],
    )?;
    Ok(())
}
