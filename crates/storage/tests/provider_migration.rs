use lexique_storage::*;
use rusqlite::Connection;

#[path = "fixtures/schema24.rs"]
mod schema24;

fn legacy_database() -> Connection {
    schema24::open_at(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations"))
}

#[test]
fn schema24_connected_and_cleanup_states_keep_provider_binding_and_reserved_uploads() {
    for cleanup in [false, true] {
        let db = legacy_database();
        db.execute_batch("UPDATE sync_state SET drive_folder_id='google-root',drive_folder_name='My learning',drive_changes_page_token='delta-token',status='pending_upload';
            INSERT INTO sync_upload_ids VALUES('google-root','commits/frozen.json','reserved-file');
            INSERT INTO app_metadata VALUES('sync-account-email','learner@example.test');
            INSERT INTO app_metadata VALUES('sync-drive-inventory:google-root','retained-cache');").unwrap();
        if cleanup {
            db.execute(
                "INSERT INTO app_metadata VALUES('sync-disconnect-pending','true')",
                [],
            )
            .unwrap();
        }
        let saved = save_grammar(
            &db,
            &GrammarSaveRequest {
                operation: "migration-note".into(),
                id: None,
                revision: None,
                title: "Saved offline".into(),
                body: "Keep my note".into(),
                category_ids: vec![],
            },
            100,
        )
        .unwrap()
        .record;
        let pending = sync_outbox(&db).unwrap();
        assert_eq!(initialize(&db).unwrap(), 25);
        let binding = db
            .query_row(
                "SELECT provider,remote_root_id,remote_root_name,remote_cursor FROM sync_state",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(
            binding,
            (
                "google_drive".into(),
                "google-root".into(),
                "My learning".into(),
                "delta-token".into()
            )
        );
        let session = db.query_row("SELECT provider,root_id,path,json_extract(remote_handle_json,'$.file_id') FROM sync_upload_sessions", [], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?))).unwrap();
        assert_eq!(
            session,
            (
                "google_drive".into(),
                "google-root".into(),
                "commits/frozen.json".into(),
                "reserved-file".into()
            )
        );
        assert_eq!(sync_outbox(&db).unwrap(), pending);
        assert_eq!(get_grammar(&db, saved.id).unwrap().body, "Keep my note");
        assert_eq!(db.query_row("SELECT value FROM app_metadata WHERE key='sync-inventory:google_drive:google-root'", [], |r| r.get::<_,String>(0)).unwrap(), "retained-cache");
        assert_eq!(
            db.query_row(
                "SELECT EXISTS(SELECT 1 FROM app_metadata WHERE key='sync-disconnect-pending')",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap(),
            cleanup
        );
    }
}

#[test]
fn failed_provider_migration_rolls_back_schema_and_keeps_google_binding() {
    let db = legacy_database();
    db.execute_batch("UPDATE sync_state SET drive_folder_id='retained-root',drive_changes_page_token='retained-cursor'; CREATE TABLE sync_upload_sessions(id INTEGER);").unwrap();
    assert!(initialize(&db).is_err());
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        24
    );
    assert_eq!(
        db.query_row(
            "SELECT drive_folder_id,drive_changes_page_token FROM sync_state",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        )
        .unwrap(),
        ("retained-root".into(), "retained-cursor".into())
    );
    assert_eq!(
        db.pragma_query_value(None, "foreign_keys", |r| r.get::<_, u32>(0))
            .unwrap(),
        1
    );
    db.execute_batch("DROP TABLE sync_upload_sessions").unwrap();
    assert_eq!(initialize(&db).unwrap(), 25);
}

#[test]
fn provider_sessions_are_isolated_by_provider_root_and_path() {
    let db = Connection::open_in_memory().unwrap();
    initialize(&db).unwrap();
    for (provider, root) in [
        ("google_drive", "root-a"),
        ("onedrive", "root-a"),
        ("google_drive", "root-b"),
    ] {
        db.execute(
            "INSERT INTO sync_upload_sessions VALUES(?1,?2,'oplogs/same.jsonl','{}')",
            rusqlite::params![provider, root],
        )
        .unwrap();
    }
    assert_eq!(
        db.query_row("SELECT count(*) FROM sync_upload_sessions", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        3
    );
    assert!(db.execute("INSERT INTO sync_upload_sessions VALUES('google_drive','root-a','oplogs/same.jsonl','{}')",[]).is_err());
}
