use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::StorageError;

pub(crate) const METADATA_KEY: &str = "dictionary-recent-lookups";

fn write_recent_lookups(db: &Connection, headwords: &[String]) -> Result<(), StorageError> {
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES(?1,?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [METADATA_KEY, &serde_json::to_string(headwords)?],
    )?;
    Ok(())
}

fn validate_headword(headword: &str) -> Result<(), StorageError> {
    if headword.trim().is_empty()
        || headword.chars().count() > 200
        || headword.chars().any(char::is_control)
    {
        return Err(StorageError::Invalid(
            "Recent lookup headword must be 1–200 characters on one line".into(),
        ));
    }
    Ok(())
}

/// Reads device-only history; malformed metadata is never replaced with an empty list.
pub fn dictionary_recent_lookups(db: &Connection) -> Result<Vec<String>, StorageError> {
    let value: Option<String> = db
        .query_row(
            "SELECT value FROM app_metadata WHERE key=?1",
            [METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    let Some(value) = value else {
        return Ok(vec![]);
    };
    let headwords: Vec<String> = serde_json::from_str(&value)
        .map_err(|error| StorageError::Invalid(format!("Invalid saved recent lookups: {error}")))?;
    if headwords.len() > 10
        || headwords.iter().enumerate().any(|(index, headword)| {
            validate_headword(headword).is_err()
                || crate::normalize_headword(headword) != *headword
                || headwords[..index].contains(headword)
        })
    {
        return Err(StorageError::Invalid("Invalid saved recent lookups".into()));
    }
    Ok(headwords)
}

/// Atomically moves a displayed canonical headword to the front of local history.
pub fn record_dictionary_lookup(
    db: &mut Connection,
    headword: &str,
) -> Result<Vec<String>, StorageError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_headword(headword)?;
    let headword = crate::normalize_headword(headword);
    let mut headwords = dictionary_recent_lookups(&tx)?;
    headwords.retain(|existing| existing != &headword);
    headwords.insert(0, headword);
    headwords.truncate(10);
    write_recent_lookups(&tx, &headwords)?;
    tx.commit()?;
    Ok(headwords)
}

/// Preserves validated local history from `source` into `destination` without replaying writes.
pub fn preserve_dictionary_recent_lookups(
    source: &Connection,
    destination: &Connection,
) -> Result<(), StorageError> {
    let headwords = dictionary_recent_lookups(source)?;
    if headwords.is_empty() {
        destination.execute("DELETE FROM app_metadata WHERE key=?1", [METADATA_KEY])?;
    } else {
        write_recent_lookups(destination, &headwords)?;
    }
    Ok(())
}
