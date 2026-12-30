use rusqlite::{Connection, OptionalExtension};

use crate::StorageError;

pub use lexique_core::portable::speech::{SpeechPreferences, SpeechVoice};

pub fn speech_preferences(connection: &Connection) -> Result<SpeechPreferences, StorageError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'speech-preferences'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match value {
        Some(value) => serde_json::from_str(&value).map_err(|error| {
            StorageError::Invalid(format!("Invalid saved speech preferences: {error}"))
        }),
        None => Ok(SpeechPreferences::default()),
    }
}

pub fn set_speech_preferences(
    connection: &Connection,
    preferences: &SpeechPreferences,
) -> Result<(), StorageError> {
    preferences.validate()?;
    connection.execute(
        "INSERT INTO app_metadata (key, value) VALUES ('speech-preferences', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [serde_json::to_string(preferences)?],
    )?;
    Ok(())
}
