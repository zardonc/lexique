use lexique_storage::{
    create_sync_upload_session, read_sync_upload_session, write_sync_upload_session,
};
use rusqlite::Connection;

#[path = "fixtures/database.rs"]
mod database;

#[test]
fn upload_sessions_are_scoped_and_replaced_without_affecting_other_objects() {
    let db = database::open();
    for (provider, root, path, value) in [
        ("onedrive", "root-a", "object", "{\"offset\":1}"),
        ("google_drive", "root-a", "object", "{\"offset\":2}"),
        ("onedrive", "root-b", "object", "{\"offset\":3}"),
        ("onedrive", "root-a", "other", "{\"offset\":4}"),
    ] {
        write_sync_upload_session(&db, provider, root, path, Some(value)).unwrap();
    }
    write_sync_upload_session(&db, "onedrive", "root-a", "object", Some("{\"offset\":5}")).unwrap();
    assert_eq!(
        read_sync_upload_session(&db, "onedrive", "root-a", "object")
            .unwrap()
            .as_deref(),
        Some("{\"offset\":5}")
    );
    write_sync_upload_session(&db, "onedrive", "root-a", "object", None).unwrap();
    assert_eq!(
        read_sync_upload_session(&db, "onedrive", "root-a", "object").unwrap(),
        None
    );
    for (provider, root, path) in [
        ("google_drive", "root-a", "object"),
        ("onedrive", "root-b", "object"),
        ("onedrive", "root-a", "other"),
    ] {
        assert!(
            read_sync_upload_session(&db, provider, root, path)
                .unwrap()
                .is_some()
        );
    }
}

#[test]
fn invalid_session_json_preserves_the_previous_resumable_handle() {
    let db = database::open();
    write_sync_upload_session(&db, "onedrive", "root", "object", Some("{}")).unwrap();
    assert!(
        write_sync_upload_session(&db, "onedrive", "root", "object", Some("not json")).is_err()
    );
    assert_eq!(
        read_sync_upload_session(&db, "onedrive", "root", "object")
            .unwrap()
            .as_deref(),
        Some("{}")
    );
}

#[test]
fn upload_session_database_failures_remain_visible() {
    let db = Connection::open_in_memory().unwrap();
    assert!(read_sync_upload_session(&db, "onedrive", "root", "object").is_err());
    assert!(write_sync_upload_session(&db, "onedrive", "root", "object", None).is_err());
}

#[test]
fn reserved_upload_identity_cannot_be_replaced_by_a_second_creation() {
    let db = database::open();
    let first = r#"{"file_id":"reserved-a"}"#;
    create_sync_upload_session(&db, "google_drive", "root", "object", first).unwrap();
    assert!(
        create_sync_upload_session(
            &db,
            "google_drive",
            "root",
            "object",
            r#"{"file_id":"reserved-b"}"#
        )
        .is_err()
    );
    assert_eq!(
        read_sync_upload_session(&db, "google_drive", "root", "object")
            .unwrap()
            .as_deref(),
        Some(first)
    );
}
