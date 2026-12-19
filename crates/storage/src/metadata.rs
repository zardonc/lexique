use rusqlite::{Connection, OptionalExtension};

use crate::StorageError;

pub(crate) fn preserve_metadata_key(
    source: &Connection,
    destination: &Connection,
    key: &str,
) -> Result<(), StorageError> {
    let value: Option<String> = source
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(value) = value {
        destination.execute(
            "INSERT INTO app_metadata (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, &value],
        )?;
    } else {
        destination.execute("DELETE FROM app_metadata WHERE key = ?1", [key])?;
    }
    Ok(())
}
