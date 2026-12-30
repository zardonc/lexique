use crate::StorageError;
use rusqlite::{Connection, OptionalExtension, params};

pub fn read_sync_upload_session(
    db: &Connection,
    provider: &str,
    root: &str,
    path: &str,
) -> Result<Option<String>, StorageError> {
    Ok(db
        .query_row(
            "SELECT remote_handle_json FROM sync_upload_sessions WHERE provider=?1 AND root_id=?2 AND path=?3",
            params![provider, root, path],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn write_sync_upload_session(
    db: &Connection,
    provider: &str,
    root: &str,
    path: &str,
    handle: Option<&str>,
) -> Result<(), StorageError> {
    match handle {
        Some(handle) => db.execute(
            "INSERT INTO sync_upload_sessions(provider,root_id,path,remote_handle_json) VALUES(?1,?2,?3,?4) ON CONFLICT(provider,root_id,path) DO UPDATE SET remote_handle_json=excluded.remote_handle_json",
            params![provider, root, path, handle],
        ),
        None => db.execute(
            "DELETE FROM sync_upload_sessions WHERE provider=?1 AND root_id=?2 AND path=?3",
            params![provider, root, path],
        ),
    }?;
    Ok(())
}

pub fn create_sync_upload_session(
    db: &Connection,
    provider: &str,
    root: &str,
    path: &str,
    handle: &str,
) -> Result<(), StorageError> {
    db.execute(
        "INSERT INTO sync_upload_sessions(provider,root_id,path,remote_handle_json) VALUES(?1,?2,?3,?4)",
        params![provider, root, path, handle],
    )?;
    Ok(())
}
