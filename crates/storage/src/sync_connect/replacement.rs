use super::*;

/// The host pauses its learning/audio workers for replacement and retains a complete backup before this returns.
pub fn replace_sync_checkpoint(
    db: &mut Connection,
    checkpoint: StagedSyncCheckpoint,
    retain_backup: impl FnOnce(&crate::LearningSnapshot) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    let at: i64 = db.query_row(
        "SELECT MAX(unixepoch(),COALESCE((SELECT MAX(reviewed_at) FROM review_ratings),0))",
        [],
        |r| r.get(0),
    )?;
    // The native host holds maintenance and audio pauses; backup can open its own connection.
    let backup = crate::export_learning_snapshot(db, at)?;
    retain_backup(&backup)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Old requests can survive a crash; cloud objects must never acquire their local IDs.
    let checkpoint = crate::sync_checkpoint::stage_sync_records(
        checkpoint.records(),
        crate::learning_identities(&tx)?,
    )?;
    let interval: i64 = tx.query_row(
        "SELECT auto_sync_interval_min FROM sync_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    let prefs=tx.prepare("SELECT key,value FROM app_metadata WHERE key NOT IN ('new-cards-ignore-review-limit','review-auto-enroll','review-scope','review-undo-blocked','review-last-undo')")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<Result<Vec<_>,_>>()?;
    let staged = checkpoint.connection();
    crate::preserve_deleted_grammar_operations(staged, &crate::deleted_grammar_operations(&tx)?)?;
    let binding = tx.query_row(
        "SELECT installation_id,remote_root_id,remote_root_name,provider FROM sync_state WHERE id=1",
        [],
        |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
            ))
        },
    )?;
    staged.execute(
        "UPDATE sync_state SET auto_sync_interval_min=?1,installation_id=?2,remote_root_id=?3,remote_root_name=?4,provider=?5 WHERE id=1",
        params![interval,binding.0,binding.1,binding.2,binding.3],
    )?;
    // Native binding and reserved IDs must survive cancellation at the next network await.
    for table in [
        "sync_upload_sessions",
        "sync_cycle_history",
        "sync_media_anomalies",
    ] {
        let mut statement = tx.prepare(&format!("SELECT * FROM {table}"))?;
        let columns = statement.column_count();
        let rows = statement
            .query_map([], |r| {
                (0..columns)
                    .map(|i| r.get::<_, rusqlite::types::Value>(i))
                    .collect::<Result<Vec<_>, _>>()
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let placeholders = (1..=columns)
            .map(|i| format!("?{i}"))
            .collect::<Vec<_>>()
            .join(",");
        for row in rows {
            staged.execute(
                &format!("INSERT INTO {table} VALUES({placeholders})"),
                rusqlite::params_from_iter(row),
            )?;
        }
    }
    for (key, value) in prefs {
        staged.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
    }
    crate::write_dictionary_catalog(staged, &backup.dictionary_catalog)?;
    tx.commit()?;
    let copier = rusqlite::backup::Backup::new(staged, db)?;
    copier.run_to_completion(128, std::time::Duration::ZERO, None)?;
    Ok(())
}
