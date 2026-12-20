use super::*;
use super::{
    connection::bootstrap_empty_dataset,
    credentials::{load_client, read_client, read_oauth_config, save_client},
    drive::{DriveInventory, rescan_due, update_inventory},
    state::{append_error, persisted_failure_state, retain_sync_error},
    worker::native_cycle,
};
use crate::{
    google_drive::DriveError, sync_schedule::Schedule, translation_store::CredentialStore,
};
use lexique_sync as wire;
use rusqlite::Connection;
use std::sync::atomic::{AtomicUsize, Ordering};

struct PendingRemote(AtomicUsize);

#[test]
fn fallback_cleanup_failure_redacts_store_details() {
    let cause = SyncFailure::from(DriveError::ConfigurationNeeded);
    let error = cause.credential_cleanup_failed("private-credential-detail".into());
    assert_eq!(error.state, cause.state);
    assert!(error.message.contains(&cause.message));
    assert!(error.message.contains("clear Google credentials"));
    assert!(!error.to_string().contains("private-credential-detail"));
    assert!(!format!("{error:?}").contains("private-credential-detail"));
}

#[test]
fn disconnect_pending_survives_a_fresh_status_read() {
    let path = std::env::temp_dir().join(format!(
        "lexique-cleanup-{}.sqlite",
        credentials::random_id().unwrap()
    ));
    let db = Connection::open(&path).unwrap();
    storage::initialize(&db).unwrap();
    db.execute(
        "UPDATE sync_state SET remote_root_id='folder',status='synced' WHERE id=1",
        [],
    )
    .unwrap();
    let mut previous = read_view(&db, false).unwrap();
    assert!(previous.can_sync());
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES('sync-disconnect-pending','true')",
        [],
    )
    .unwrap();
    db.close().unwrap();
    let mut db = Connection::open(&path).unwrap();
    previous.refresh(read_view(&db, false).unwrap());
    assert!(previous.cleanup_pending);
    assert!(!previous.can_sync());
    let view = serde_json::to_value(read_view(&db, false).unwrap()).unwrap();
    assert_eq!(
        view.get("cleanup_pending"),
        Some(&serde_json::Value::Bool(true))
    );
    let snapshot = storage::export_learning_snapshot(&mut db, 100).unwrap();
    assert!(
        !serde_json::to_string(&snapshot)
            .unwrap()
            .contains(DISCONNECT_PENDING)
    );
    db.close().unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn disconnect_pending_blocks_remote_actions_but_keeps_local_actions() {
    for action in [
        SyncAction::Manual {},
        SyncAction::OAuthStart {},
        SyncAction::Datasets {},
        SyncAction::CreateDataset {},
        SyncAction::Preview {
            folder_id: Some("folder".into()),
        },
        SyncAction::Connect {
            folder_id: None,
            choice: storage::FirstConnectChoice::NewDataset,
        },
        SyncAction::Client {
            client_id: None,
            client_secret: None,
        },
        SyncAction::Repair {
            choice: RepairChoice::Recheck,
        },
        SyncAction::Repair {
            choice: RepairChoice::NewDataset,
        },
    ] {
        assert!(
            action
                .check_cleanup_pending(true)
                .unwrap_err()
                .message
                .contains("retry credential cleanup")
        );
        assert!(action.check_cleanup_pending(false).is_ok());
    }
    for action in [
        SyncAction::Disconnect {},
        SyncAction::OAuthCancel {},
        SyncAction::Interval { minutes: 5 },
        SyncAction::History { limit: 10 },
        SyncAction::Conflicts {},
        SyncAction::MediaAnomalies {},
        SyncAction::CardHistory {
            card_sync_id: "card".into(),
        },
        SyncAction::Resolve {
            conflict_id: "conflict".into(),
            selected_op_id: Some("branch".into()),
            result: None,
        },
        SyncAction::Preview { folder_id: None },
    ] {
        action.check_cleanup_pending(true).unwrap();
    }
}

#[test]
fn disconnect_pending_remains_when_database_commit_fails_after_local_cleanup() {
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES(?1,'saved@example.test'),(?2,'true')",
        [ACCOUNT_EMAIL, DISCONNECT_PENDING],
    )
    .unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES('sync-inventory:google_drive:folder','{}')",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE sync_state SET remote_root_id='folder',status='synced' WHERE id=1",
        [],
    )
    .unwrap();
    db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE cleanup_parent(id INTEGER PRIMARY KEY); CREATE TABLE cleanup_commit_guard(parent INTEGER REFERENCES cleanup_parent(id) DEFERRABLE INITIALLY DEFERRED); CREATE TRIGGER fail_cleanup_commit AFTER DELETE ON app_metadata WHEN old.key='sync-disconnect-pending' BEGIN INSERT INTO cleanup_commit_guard VALUES(1); END;").unwrap();
    assert!(commands::reset_connection_after_disconnect(&mut db, &Ok(())).is_err());
    let view = read_view(&db, false).unwrap();
    assert!(view.cleanup_pending);
    assert!(!view.can_sync());
    assert_eq!(view.account_email.as_deref(), Some("saved@example.test"));
    assert_eq!(view.folder_id.as_deref(), Some("folder"));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM app_metadata WHERE key LIKE ?1",
            [drive::INVENTORY_PATTERN],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    db.execute_batch("DROP TRIGGER fail_cleanup_commit")
        .unwrap();
    commands::reset_connection_after_disconnect(&mut db, &Ok(())).unwrap();
    assert!(!read_view(&db, false).unwrap().cleanup_pending);
}

#[tokio::test]
async fn disconnect_cleanup_failure_preserves_the_saved_binding() {
    struct LockedCredentials {
        locked: AtomicBool,
        saved: Mutex<Option<String>>,
    }
    impl CredentialStore for LockedCredentials {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            Ok(self.saved.lock().unwrap().clone())
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            if self.locked.load(Ordering::Acquire) {
                return Err("credential store locked".into());
            }
            self.saved.lock().unwrap().take();
            Ok(())
        }
    }
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    storage::create_category(&db, "Preserved local learning").unwrap();
    let pending = storage::sync_outbox(&db).unwrap();
    connection::set_metadata(&db, DISCONNECT_PENDING, "true").unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES(?1,'saved@example.test')",
        [ACCOUNT_EMAIL],
    )
    .unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES('sync-inventory:google_drive:folder','{}')",
        [],
    )
    .unwrap();
    db.execute("UPDATE sync_state SET remote_root_id='folder',remote_root_name='Cloud',remote_cursor='cursor',status='synced' WHERE id=1", []).unwrap();
    let credentials = Arc::new(LockedCredentials {
        locked: AtomicBool::new(true),
        saved: Mutex::new(Some("invalid-saved-token".into())),
    });
    let oauth = crate::google_drive::OAuth::new(
        crate::google_drive::OAuthConfig::byo("fixture.apps.googleusercontent.com".into()).unwrap(),
        credentials.clone(),
    )
    .unwrap();
    let result = oauth.disconnect().await;
    let reset = commands::reset_connection_after_disconnect(&mut db, &result);
    let view = read_view(&db, false).unwrap();
    assert_eq!(view.account_email.as_deref(), Some("saved@example.test"));
    assert_eq!(view.state, SyncState::PendingUpload);
    assert!(view.cleanup_pending);
    assert!(!view.can_sync());
    assert_eq!(
        db.query_row(
            "SELECT remote_root_id FROM sync_state WHERE id=1",
            [],
            |r| r.get::<_, Option<String>>(0)
        )
        .unwrap()
        .as_deref(),
        Some("folder")
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM app_metadata WHERE key LIKE ?1",
            [drive::INVENTORY_PATTERN],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert!(
        reset
            .unwrap_err()
            .message
            .contains("could not clear Google credentials")
    );
    credentials.locked.store(false, Ordering::Release);
    let result = oauth.disconnect().await;
    commands::reset_connection_after_disconnect(&mut db, &result).unwrap();
    assert!(credentials.saved.lock().unwrap().is_none());
    let view = read_view(&db, false).unwrap();
    assert!(!view.cleanup_pending);
    assert!(view.account_email.is_none());
    assert!(view.folder_id.is_none());
    assert!(!view.can_sync());
    assert_eq!(storage::sync_outbox(&db).unwrap(), pending);
    assert_eq!(oauth.disconnect().await, Ok(()));
}

#[test]
fn disconnect_resets_the_binding_after_local_cleanup_even_if_revocation_fails() {
    for result in [Ok(()), Err(DriveError::Http(400))] {
        let mut db = Connection::open_in_memory().unwrap();
        storage::initialize(&db).unwrap();
        connection::set_metadata(&db, DISCONNECT_PENDING, "true").unwrap();
        db.execute(
            "INSERT INTO app_metadata(key,value) VALUES(?1,'saved@example.test')",
            [ACCOUNT_EMAIL],
        )
        .unwrap();
        db.execute(
            "UPDATE sync_state SET remote_root_id='folder',status='synced' WHERE id=1",
            [],
        )
        .unwrap();
        commands::reset_connection_after_disconnect(&mut db, &result).unwrap();
        let view = read_view(&db, false).unwrap();
        assert_eq!(view.state, SyncState::Disconnected);
        assert!(!view.cleanup_pending);
        assert!(view.account_email.is_none());
        assert!(
            db.query_row(
                "SELECT remote_root_id FROM sync_state WHERE id=1",
                [],
                |r| r.get::<_, Option<String>>(0)
            )
            .unwrap()
            .is_none()
        );
    }
}

#[test]
fn reauthorization_resumes_matching_binding_and_detaches_on_account_switch() {
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    storage::create_category(&db, "Local outbox").unwrap();
    let pending = storage::sync_outbox(&db).unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES(?1,'first@example.test')",
        [ACCOUNT_EMAIL],
    )
    .unwrap();
    db.execute("UPDATE sync_state SET remote_root_id='existing',remote_root_name='Existing',status='reauthorization_needed' WHERE id=1", []).unwrap();
    let root = crate::google_drive::DatasetRoot {
        folder_id: "existing".into(),
        name: "Existing".into(),
        dataset_id: storage::sync_state(&db).unwrap().dataset_id,
        modified_time: None,
    };
    connection::retain_authorized_account(&mut db, "first@example.test").unwrap();
    assert_eq!(
        connection::authorization_state(&mut db, &[root]).unwrap(),
        SyncState::PendingUpload
    );
    connection::retain_authorized_account(&mut db, "second@example.test").unwrap();
    let view = read_view(&db, false).unwrap();
    assert!(view.folder_id.is_none());
    assert_eq!(view.state, SyncState::NeedsFirstConnect);
    assert_eq!(view.account_email.as_deref(), Some("second@example.test"));
    assert_eq!(storage::sync_outbox(&db).unwrap(), pending);
}

#[test]
fn reauthorization_detaches_missing_or_changed_datasets_without_touching_outbox() {
    for changed in [false, true] {
        let mut db = Connection::open_in_memory().unwrap();
        storage::initialize(&db).unwrap();
        storage::create_category(&db, "Pending").unwrap();
        let pending = storage::sync_outbox(&db).unwrap();
        db.execute("UPDATE sync_state SET remote_root_id='existing',remote_root_name='Existing',remote_cursor='old-cursor' WHERE id=1", []).unwrap();
        db.execute(
            "INSERT INTO app_metadata(key,value) VALUES(?1,'first@example.test')",
            [ACCOUNT_EMAIL],
        )
        .unwrap();
        connection::retain_authorized_account(&mut db, "first@example.test").unwrap();
        let datasets = if changed {
            vec![crate::google_drive::DatasetRoot {
                folder_id: "existing".into(),
                name: "Changed".into(),
                dataset_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
                modified_time: None,
            }]
        } else {
            vec![]
        };
        assert_eq!(
            connection::authorization_state(&mut db, &datasets).unwrap(),
            SyncState::NeedsFirstConnect
        );
        let view = read_view(&db, false).unwrap();
        assert!(view.folder_id.is_none() && view.folder_name.is_none());
        assert_eq!(view.account_email.as_deref(), Some("first@example.test"));
        assert_eq!(storage::sync_outbox(&db).unwrap(), pending);
    }
}

#[test]
fn cancelled_reauthorization_keeps_reconnect_required_and_outbox() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    storage::create_category(&db, "Pending").unwrap();
    let pending = storage::sync_outbox(&db).unwrap();
    db.execute("UPDATE sync_state SET remote_root_id='existing',status='reauthorization_needed' WHERE id=1", []).unwrap();
    for error in [
        SyncFailure::cancelled(),
        DriveError::AuthorizationDenied.into(),
        DriveError::Transport.into(),
        DriveError::ConfigurationNeeded.into(),
    ] {
        assert_eq!(
            persisted_failure_state(&db, &error).unwrap(),
            SyncState::ReauthorizationNeeded
        );
    }
    assert_eq!(storage::sync_outbox(&db).unwrap(), pending);
}

#[test]
fn missing_binding_never_autoconnects_a_newly_created_dataset() {
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    assert!(connection::initial_dataset_metadata(&db).unwrap().is_some());
    storage::create_category(&db, "Pending").unwrap();
    let pending = storage::sync_outbox(&db).unwrap();
    assert!(connection::initial_dataset_metadata(&db).unwrap().is_some());
    assert_eq!(storage::sync_outbox(&db).unwrap(), pending);
    db.execute(
        "UPDATE sync_state SET remote_root_id='deleted',status='reauthorization_needed' WHERE id=1",
        [],
    )
    .unwrap();
    let root = crate::google_drive::DatasetRoot {
        folder_id: "new-folder".into(),
        name: "New".into(),
        dataset_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        modified_time: None,
    };
    assert_eq!(
        connection::authorization_state(&mut db, &[root]).unwrap(),
        SyncState::NeedsFirstConnect
    );
}

#[test]
fn previously_authorized_empty_replica_requires_explicit_creation() {
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    db.execute(
        "UPDATE sync_state SET remote_root_id='deleted' WHERE id=1",
        [],
    )
    .unwrap();
    assert!(connection::initial_dataset_metadata(&db).unwrap().is_none());
    connection::retain_authorized_account(&mut db, "other@example.test").unwrap();
    assert!(connection::initial_dataset_metadata(&db).unwrap().is_none());
    assert_eq!(
        connection::authorization_state(&mut db, &[]).unwrap(),
        SyncState::NeedsFirstConnect
    );
}

#[test]
fn connection_reset_keeps_learning_and_rolls_back_metadata_on_failure() {
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    storage::create_category(&db, "Retained learning").unwrap();
    let pending = storage::sync_outbox(&db).unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES(?1,'provider@example.test')",
        [ACCOUNT_EMAIL],
    )
    .unwrap();
    db.execute("INSERT INTO app_metadata(key,value) VALUES('sync-inventory:google_drive:folder','{}'),('other-setting','kept')", []).unwrap();
    db.execute("UPDATE sync_state SET remote_root_id='folder',remote_root_name='Cloud',remote_cursor='cursor' WHERE id=1", []).unwrap();
    db.execute_batch("CREATE TEMP TRIGGER fail_connection_reset BEFORE UPDATE ON sync_state BEGIN SELECT RAISE(ABORT,'fixture reset failure'); END;").unwrap();
    let error = commands::reset_connection(&mut db, SyncState::Disconnected).unwrap_err();
    assert!(error.message.contains("fixture reset failure"));
    assert_eq!(
        read_view(&db, false).unwrap().account_email.as_deref(),
        Some("provider@example.test")
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM app_metadata WHERE key LIKE ?1",
            [drive::INVENTORY_PATTERN],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    db.execute_batch("DROP TRIGGER fail_connection_reset")
        .unwrap();
    for state in [SyncState::Disconnected, SyncState::ReauthorizationNeeded] {
        commands::reset_connection(&mut db, state).unwrap();
        let view = read_view(&db, false).unwrap();
        assert_eq!(view.state, state);
        assert!(
            view.account_email.is_none() && view.folder_id.is_none() && view.folder_name.is_none()
        );
        assert_eq!(
            db.query_row("SELECT remote_cursor FROM sync_state", [], |r| r
                .get::<_, Option<String>>(0))
                .unwrap(),
            None
        );
        assert_eq!(storage::sync_outbox(&db).unwrap(), pending);
    }
    assert_eq!(
        db.query_row(
            "SELECT value FROM app_metadata WHERE key='other-setting'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "kept"
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM app_metadata WHERE key LIKE ?1",
            [drive::INVENTORY_PATTERN],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn status_contract_serializes_existing_values_and_classifies_typed_errors() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let mut view = read_view(&db, false).unwrap();
    view.state = SyncState::PendingUpload;
    view.client_mode = super::state::ClientMode::Byo;
    let serialized = serde_json::to_value(view).unwrap();
    assert_eq!(serialized["state"], "pending_upload");
    assert_eq!(serialized["client_mode"], "byo");
    assert!(serialized["default_client_available"].is_boolean());
    assert!(SyncState::read("unsupported-status".into()).is_err());
    assert_eq!(
        SyncFailure::from("Google Drive requires signing in again").state,
        SyncState::Unavailable
    );
    let failure = SyncFailure::from(super::drive::DurableError::Retention {
        cause: DriveError::Conflict,
        detail: "fixture write failed".into(),
    });
    assert_eq!(failure.state, SyncState::Quarantined);
    assert!(failure.message.contains("fixture write failed"));
    for (error, expected) in [
        (DriveError::Transport, SyncState::Offline),
        (DriveError::Http(503), SyncState::Offline),
        (
            DriveError::ReauthorizationNeeded,
            SyncState::ReauthorizationNeeded,
        ),
        (
            DriveError::ConfigurationNeeded,
            SyncState::ConfigurationNeeded,
        ),
        (DriveError::Conflict, SyncState::Quarantined),
    ] {
        let failure = SyncFailure::from(storage::SyncError::Remote(error.clone()));
        assert_eq!(failure.state, expected);
        assert!(failure.message.contains(&error.to_string()));
    }
}

#[test]
fn local_edits_show_pending_upload_in_manual_only_mode_without_hiding_failures() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    db.execute(
        "UPDATE sync_state SET status='synced',auto_sync_interval_min=0 WHERE id=1",
        [],
    )
    .unwrap();
    let mut view = read_view(&db, false).unwrap();
    assert_eq!(view.state, SyncState::Synced);
    storage::create_category(&db, "Pending category").unwrap();
    view.refresh(read_view(&db, false).unwrap());
    assert_eq!(view.pending, 1);
    assert_eq!(view.state, SyncState::PendingUpload);
    for status in [
        "offline",
        "reauthorization_needed",
        "quarantined",
        "disconnected",
        "syncing",
    ] {
        db.execute("UPDATE sync_state SET status=?1 WHERE id=1", [status])
            .unwrap();
        assert_eq!(read_view(&db, false).unwrap().state.as_str(), status);
        view.state = SyncState::read(status.into()).unwrap();
        view.refresh(read_view(&db, false).unwrap());
        assert_eq!(view.state.as_str(), status);
    }
    db.execute("UPDATE sync_state SET status='synced' WHERE id=1", [])
        .unwrap();
    db.execute(
        "UPDATE sync_outbox SET published_at='2026-12-08T00:00:00Z'",
        [],
    )
    .unwrap();
    view.state = SyncState::PendingUpload;
    view.refresh(read_view(&db, false).unwrap());
    assert_eq!(view.pending, 0);
    assert_eq!(view.state, SyncState::Synced);
}

#[test]
fn incremental_inventory_keeps_unchanged_objects_and_applies_removals_and_rescans() {
    let object = |id: &str, path: &str, bytes| wire::RemoteObject {
        object_id: id.into(),
        path: path.into(),
        bytes: wire::Counter(bytes),
    };
    let mut objects = vec![
        object("metadata", "dataset.json", 1),
        object("old", "commits/old.json", 2),
    ];
    let page = crate::google_drive::ChangePage {
        objects: vec![object("new", "commits/new.json", 3)],
        removed_ids: vec!["old".into()],
        next_page_token: None,
        new_start_page_token: Some("cursor".into()),
        rescanned: false,
    };
    update_inventory(&mut objects, &page);
    assert_eq!(
        objects,
        vec![
            object("metadata", "dataset.json", 1),
            object("new", "commits/new.json", 3)
        ]
    );
    let cache = DriveInventory {
        objects,
        token: "cursor".into(),
        rescanned_at: Some(100),
    };
    let restored: DriveInventory =
        serde_json::from_str(&serde_json::to_string(&cache).unwrap()).unwrap();
    assert_eq!(restored.token, "cursor");
    assert!(!rescan_due(&restored, 86_499));
    assert!(rescan_due(&restored, 86_500));
    assert!(rescan_due(&restored, 99));
    let mut objects = restored.objects;
    update_inventory(
        &mut objects,
        &crate::google_drive::ChangePage {
            rescanned: true,
            ..page
        },
    );
    assert_eq!(objects, vec![object("new", "commits/new.json", 3)]);
}

#[test]
fn unchanged_byo_client_keeps_tokens_and_reloads_after_restart() {
    #[derive(Default)]
    struct Credentials(Mutex<std::collections::BTreeMap<String, String>>);
    impl CredentialStore for Credentials {
        fn read(&self, slot: &str) -> Result<Option<String>, String> {
            Ok(self.0.lock().unwrap().get(slot).cloned())
        }
        fn write(&self, slot: &str, value: &str) -> Result<(), String> {
            self.0.lock().unwrap().insert(slot.into(), value.into());
            Ok(())
        }
        fn clear(&self, slot: &str) -> Result<(), String> {
            self.0.lock().unwrap().remove(slot);
            Ok(())
        }
    }
    let credentials = Credentials::default();
    let client = "fixture.apps.googleusercontent.com";
    assert!(save_client(&credentials, Some(client), Some("fixture-secret")).unwrap());
    credentials
        .write("sync_oauth:google_drive", "retained-token")
        .unwrap();
    assert_eq!(read_client(&credentials).unwrap().as_deref(), Some(client));
    assert!(!save_client(&credentials, Some(client), Some("fixture-secret")).unwrap());
    assert_eq!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .as_deref(),
        Some("retained-token")
    );
    let config = read_oauth_config(&credentials).unwrap().unwrap();
    assert!(crate::google_drive::OAuth::new(config, Arc::new(Credentials::default())).is_ok());
    assert!(save_client(&credentials, Some(client), Some("")).is_err());
    assert_eq!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .as_deref(),
        Some("retained-token")
    );
    assert!(save_client(&credentials, Some(client), Some("replacement-secret")).unwrap());
    assert!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .is_none()
    );
    assert!(save_client(&credentials, None, None).unwrap());
    assert!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .is_none()
    );
    assert!(read_client(&credentials).unwrap().is_none());
}

#[test]
fn ipc_client_configuration_rejects_partial_or_invalid_secrets() {
    for input in [
        r#"{"action":"client","client_id":"fixture.apps.googleusercontent.com"}"#,
        r#"{"action":"client","client_id":"fixture.apps.googleusercontent.com","client_secret":""}"#,
        r#"{"action":"client","client_id":"fixture.apps.googleusercontent.com","client_secret":"has space"}"#,
        r#"{"action":"client","client_id":null,"client_secret":"fixture-secret"}"#,
    ] {
        assert!(
            serde_json::from_str::<SyncAction>(input)
                .unwrap()
                .validate()
                .is_err()
        );
    }
    let input = r#"{"action":"client","client_id":"fixture.apps.googleusercontent.com","client_secret":"fixture-secret"}"#;
    assert!(
        serde_json::from_str::<SyncAction>(input)
            .unwrap()
            .validate()
            .is_ok()
    );
}

#[test]
fn unrecognized_storage_errors_preserve_persisted_quarantine() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let error = retain_sync_error::<std::io::Error>(
        &db,
        storage::SyncError::Storage(storage::StorageError::Invalid(
            "Frozen batch bytes are incomplete".into(),
        )),
    );
    assert!(
        error
            .to_string()
            .contains("Frozen batch bytes are incomplete")
    );
    assert_eq!(
        persisted_failure_state(&db, &error).unwrap(),
        SyncState::Quarantined
    );
    db.execute("UPDATE sync_state SET status='synced' WHERE id=1", [])
        .unwrap();
    assert_eq!(
        persisted_failure_state(&db, &DriveError::Transport.into()).unwrap(),
        SyncState::Offline
    );
}

#[test]
fn unreadable_byo_can_be_replaced_or_cleared_and_local_errors_are_not_offline() {
    struct Unreadable;
    impl CredentialStore for Unreadable {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            Err("DPAPI cannot decrypt".into())
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }
    assert!(
        save_client(
            &Unreadable,
            Some("replacement.apps.googleusercontent.com"),
            Some("fixture-secret")
        )
        .unwrap()
    );
    assert!(save_client(&Unreadable, None, None).unwrap());
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let mut view = read_view(&db, false).unwrap();
    load_client(&Unreadable, &mut view);
    assert_eq!(view.state, SyncState::ConfigurationNeeded);
    assert!(view.error.unwrap().contains("DPAPI cannot decrypt"));
    let mut errors = Some("Original sync failure".into());
    append_error(&mut errors, "Secondary storage failure");
    assert_eq!(
        errors.as_ref().map(ToString::to_string).as_deref(),
        Some("Original sync failure; Secondary storage failure")
    );
    for error in [
        "maintenance_busy",
        "Invalid local backup",
        "Could not retain sync retry timer",
    ] {
        assert_eq!(SyncFailure::from(error).state, SyncState::Unavailable);
    }
}

#[cfg(windows)]
#[test]
fn damaged_dpapi_client_keeps_local_learning_and_other_credentials_during_recovery() {
    use base64::Engine;
    let root = std::env::temp_dir().join(format!("lexique-byo-recovery-{}", std::process::id()));
    assert!(!root.exists());
    std::fs::create_dir_all(root.join("Lexique-data/db")).unwrap();
    let path = root.join("Lexique-data/db/lexique.sqlite3");
    let db = Connection::open(&path).unwrap();
    storage::initialize(&db).unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES('local-learning-fixture','preserved')",
        [],
    )
    .unwrap();
    let credentials = crate::translation_credentials::WindowsCredentials::new(&path).unwrap();
    credentials
        .write("deepl", "retained-translation-key")
        .unwrap();
    credentials
        .write(
            "sync_client:google_drive",
            "fixture.apps.googleusercontent.com",
        )
        .unwrap();
    let file = root.join("Lexique-data/config/service-credentials.json");
    let mut slots: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    slots.insert(
        "sync_client:google_drive".into(),
        base64::engine::general_purpose::STANDARD.encode(b"damaged DPAPI"),
    );
    std::fs::write(&file, serde_json::to_vec(&slots).unwrap()).unwrap();
    let original = std::fs::read(&file).unwrap();
    let mut view = read_view(&db, false).unwrap();
    load_client(&credentials, &mut view);
    assert_eq!(view.state, SyncState::ConfigurationNeeded);
    assert_eq!(std::fs::read(&file).unwrap(), original);
    assert!(
        save_client(
            &credentials,
            Some("replacement.apps.googleusercontent.com"),
            Some("fixture-secret")
        )
        .unwrap()
    );
    assert_eq!(
        read_client(&credentials).unwrap().as_deref(),
        Some("replacement.apps.googleusercontent.com")
    );
    assert_eq!(
        credentials.read("deepl").unwrap().as_deref(),
        Some("retained-translation-key")
    );
    assert_eq!(
        db.query_row(
            "SELECT value FROM app_metadata WHERE key='local-learning-fixture'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "preserved"
    );
    drop(credentials);
    drop(db);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn ipc_accepts_renderer_oauth_actions() {
    assert!(matches!(
        serde_json::from_str::<SyncAction>(r#"{"action":"oauth_start"}"#).unwrap(),
        SyncAction::OAuthStart {}
    ));
    assert!(matches!(
        serde_json::from_str::<SyncAction>(r#"{"action":"oauth_cancel"}"#).unwrap(),
        SyncAction::OAuthCancel {}
    ));
}

#[test]
fn ipc_rejects_unknown_fields_invalid_intervals_and_unstable_branch_names() {
    assert!(serde_json::from_str::<SyncAction>(r#"{"action":"manual","path":"private"}"#).is_err());
    let invalid: SyncAction = serde_json::from_str(r#"{"action":"interval","minutes":1}"#).unwrap();
    assert!(invalid.validate().is_err());
    let valid: SyncAction = serde_json::from_str(r#"{"action":"interval","minutes":15}"#).unwrap();
    assert!(valid.validate().is_ok());
    assert!(local_main("main", "tauri://localhost/").is_ok());
    assert!(local_main("main", "https://example.org/").is_err());
    assert!(local_main("ocr-1", "tauri://localhost/").is_err());
    assert_eq!(
        local_main("main", "http://127.0.0.1:1420/").is_ok(),
        cfg!(debug_assertions)
    );
    assert!(local_main("main", "http://127.0.0.1:9000/").is_err());
}
#[test]
fn ipc_validates_all_payload_boundaries_and_provider_status_is_durable() {
    for input in [
        r#"{"action":"oauth_start","token":"forbidden"}"#,
        r#"{"action":"disconnect","path":"forbidden"}"#,
        r#"{"action":"preview","folder_id":"a","path":"forbidden"}"#,
        r#"{"action":"repair","choice":"delete"}"#,
        r#"{"action":"resolve","conflict_id":"a","selected_op_id":"a","secret":"forbidden"}"#,
    ] {
        assert!(
            serde_json::from_str::<SyncAction>(input).is_err(),
            "{input}"
        );
    }
    for input in [
        r#"{"action":"preview","folder_id":"../../private"}"#,
        r#"{"action":"connect","folder_id":null,"choice":"replace_local"}"#,
        r#"{"action":"history","limit":0}"#,
        r#"{"action":"history","limit":101}"#,
        r#"{"action":"card_history","card_sync_id":""}"#,
        r#"{"action":"resolve","conflict_id":"a","selected_op_id":null,"result":null}"#,
        r#"{"action":"client","client_id":"not-a-google-client"}"#,
    ] {
        assert!(
            serde_json::from_str::<SyncAction>(input)
                .unwrap()
                .validate()
                .is_err(),
            "{input}"
        );
    }
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    db.execute(
        "INSERT INTO app_metadata(key,value) VALUES('sync-account-email','provider@example.test')",
        [],
    )
    .unwrap();
    assert_eq!(
        read_view(&db, false).unwrap().account_email.as_deref(),
        Some("provider@example.test")
    );
    assert_eq!(
        SyncFailure::from(DriveError::ReauthorizationNeeded).state,
        SyncState::ReauthorizationNeeded
    );
    assert_eq!(
        SyncFailure::from(DriveError::ConfigurationNeeded).state,
        SyncState::ConfigurationNeeded
    );
    assert_eq!(
        SyncFailure::from(DriveError::Conflict).state,
        SyncState::Quarantined
    );
}

impl wire::RemoteSyncStore for PendingRemote {
    type Error = std::io::Error;
    async fn list(&self, _: &str, _: Option<&str>) -> Result<wire::RemotePage, Self::Error> {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::future::pending().await
    }
    async fn get(&self, _: &str, _: usize) -> Result<Vec<u8>, Self::Error> {
        std::future::pending().await
    }
    async fn put_immutable(&self, _: &str, _: &[u8]) -> Result<wire::PutOutcome, Self::Error> {
        std::future::pending().await
    }
}

#[tokio::test]
async fn shutdown_cancels_pending_native_network_without_losing_durable_outbox() {
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    lexique_storage::initialize(&db).unwrap();
    lexique_storage::save_grammar(
        &db,
        &lexique_storage::GrammarSaveRequest {
            operation: "cancel-fixture".into(),
            id: None,
            revision: None,
            title: "Saved before upload".into(),
            body: "Body".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap();
    let pending = lexique_storage::sync_outbox(&db).unwrap();
    let remote = PendingRemote(AtomicUsize::new(0));
    let (interrupt, mut cancellation) = tokio::sync::watch::channel(0_u64);
    let work = native_cycle(&mut db, &remote, true, &mut cancellation);
    let stop = async {
        tokio::task::yield_now().await;
        interrupt.send_replace(1);
    };
    let (result, _) = tokio::join!(work, stop);
    assert_eq!(result.unwrap_err().state, SyncState::Cancelled);
    assert_eq!(remote.0.load(Ordering::SeqCst), 1);
    assert_eq!(lexique_storage::sync_outbox(&db).unwrap(), pending);
}

#[test]
fn copied_databases_before_first_launch_get_distinct_replicas_and_keep_pending_records() {
    let root = std::env::temp_dir().join(format!("lexique-copy-runtime-{}", std::process::id()));
    std::fs::create_dir_all(root.join("first")).unwrap();
    std::fs::create_dir_all(root.join("second")).unwrap();
    let first = root.join("first/learning.sqlite3");
    let second = root.join("second/learning.sqlite3");
    let db = Connection::open(&first).unwrap();
    storage::initialize(&db).unwrap();
    storage::save_grammar(
        &db,
        &storage::GrammarSaveRequest {
            operation: "original-copy".into(),
            id: None,
            revision: None,
            title: "Original".into(),
            body: "Body".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap();
    let original = storage::sync_outbox(&db).unwrap();
    db.close().unwrap();
    std::fs::copy(&first, &second).unwrap();
    let mut a = Connection::open(&first).unwrap();
    let mut b = Connection::open(&second).unwrap();
    let markers = root.join("outside-portable-markers");
    installation(&mut a, &first, &markers).unwrap();
    installation(&mut b, &second, &markers).unwrap();
    assert_ne!(
        storage::sync_state(&a).unwrap().replica_id,
        storage::sync_state(&b).unwrap().replica_id
    );
    assert_eq!(storage::sync_outbox(&a).unwrap(), original);
    assert_eq!(storage::sync_outbox(&b).unwrap(), original);
    let before = storage::sync_state(&a).unwrap();
    assert!(!installation(&mut a, &first, &markers).unwrap());
    assert_eq!(
        storage::sync_state(&a).unwrap().replica_id,
        before.replica_id
    );
    drop(a);
    drop(b);
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn manual_triggers_coalesce_and_shutdown_rejects_new_actions_immediately() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let (commands, mut receiver) = mpsc::channel(32);
    let (interrupt, _cancellation) = watch::channel(0);
    let runtime = SyncRuntime {
        view: Arc::new(Mutex::new(read_view(&db, false).unwrap())),
        commands,
        manual: Arc::new(AtomicBool::new(false)),
        running: Arc::new(AtomicBool::new(false)),
        stopped: Arc::new(AtomicBool::new(false)),
        notify: Arc::new(Notify::new()),
        interrupt,
        thread: Mutex::new(None),
    };
    runtime.view.lock().unwrap().cleanup_pending = true;
    for action in [
        SyncAction::Manual {},
        SyncAction::OAuthStart {},
        SyncAction::Client {
            client_id: None,
            client_secret: None,
        },
    ] {
        let result = tokio::time::timeout(Duration::from_secs(1), runtime.action(action))
            .await
            .unwrap();
        assert!(result.err().unwrap().contains("retry credential cleanup"));
    }
    assert!(!runtime.manual.load(Ordering::Acquire));
    assert_eq!(*runtime.interrupt.borrow(), 0);
    assert!(receiver.try_recv().is_err());
    runtime.view.lock().unwrap().cleanup_pending = false;
    assert!(matches!(
        runtime.action(SyncAction::Manual {}).await.unwrap(),
        SyncResponse::Accepted { started: true }
    ));
    assert!(matches!(
        runtime.action(SyncAction::Manual {}).await.unwrap(),
        SyncResponse::Accepted { started: false }
    ));
    let start = Instant::now();
    runtime.stop();
    assert!(start.elapsed() < Duration::from_millis(100));
    assert!(runtime.action(SyncAction::Manual {}).await.is_err());
}

#[derive(Default)]
struct BatchRemote {
    files: Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
    requests: AtomicUsize,
    uploads: AtomicUsize,
    fail_upload: AtomicBool,
}

#[tokio::test]
async fn upgraded_google_connection_continues_its_frozen_batch_in_the_native_cycle() {
    mod schema24 {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../crates/storage/tests/fixtures/schema24.rs"
        ));
    }
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates/storage/migrations");
    let mut db = schema24::open_at(&root);
    let remote = BatchRemote::default();
    storage::synchronize(&mut db, &remote).await.unwrap();
    storage::create_category(&db, "Saved before upgrading").unwrap();
    let batch = storage::freeze_sync_batch(&mut db).unwrap().unwrap();
    db.execute_batch("UPDATE sync_state SET drive_folder_id='old-google-root',drive_folder_name='My learning',drive_changes_page_token='old-cursor',status='pending_upload'; INSERT INTO app_metadata VALUES('sync-account-email','learner@example.test');").unwrap();
    storage::initialize(&db).unwrap();
    let before = read_view(&db, false).unwrap();
    assert_eq!(before.provider, wire::SyncProvider::GoogleDrive);
    assert_eq!(before.folder_id.as_deref(), Some("old-google-root"));
    let (_interrupt, mut cancellation) = watch::channel(0);
    let report = native_cycle(&mut db, &remote, true, &mut cancellation)
        .await
        .unwrap();
    assert_eq!(report.pending, 0);
    let published = remote
        .files
        .lock()
        .unwrap()
        .get(&format!("commits/{}.json", batch.manifest.commit_id))
        .unwrap()
        .clone();
    let manifest: wire::CommitManifest = wire::decode_json(published.as_slice()).unwrap();
    assert_eq!(manifest, batch.manifest);
    assert_eq!(read_view(&db, false).unwrap().state, SyncState::Synced);
}

#[tokio::test]
async fn joined_replica_can_explicitly_create_its_own_dataset() {
    let cloud = BatchRemote::default();
    let mut creator = Connection::open_in_memory().unwrap();
    storage::initialize(&creator).unwrap();
    storage::create_category(&creator, "From creator").unwrap();
    storage::synchronize(&mut creator, &cloud).await.unwrap();
    let mut joined = Connection::open_in_memory().unwrap();
    storage::initialize(&joined).unwrap();
    bootstrap_empty_dataset(&mut joined, &cloud)
        .await
        .unwrap()
        .unwrap();
    let old = storage::sync_dataset_metadata(&joined).unwrap();
    let replica = storage::sync_state(&joined).unwrap().replica_id;
    assert_ne!(old.created_by_replica, replica);
    storage::create_category(&joined, "Local pending").unwrap();
    let fresh = connection::new_dataset_metadata(&joined).unwrap();
    assert_eq!(fresh.created_by_replica, replica);
    assert_ne!(fresh.dataset_id, old.dataset_id);
    let remote = BatchRemote::default();
    remote
        .files
        .lock()
        .unwrap()
        .insert("dataset.json".into(), wire::encode_json(&fresh).unwrap());
    let report = storage::connect_sync_dataset(
        &mut joined,
        &remote,
        storage::FirstConnectChoice::NewDataset,
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(report.status, storage::SyncStatus::UpToDate);
    assert_eq!(storage::learning_categories(&joined).unwrap().len(), 2);
    assert_eq!(
        storage::sync_state(&joined).unwrap().dataset_id,
        fresh.dataset_id
    );
    assert_eq!(
        storage::sync_state(&creator).unwrap().dataset_id,
        old.dataset_id
    );
}
impl wire::RemoteSyncStore for BatchRemote {
    type Error = std::io::Error;
    async fn list(&self, prefix: &str, _: Option<&str>) -> Result<wire::RemotePage, Self::Error> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        Ok(wire::RemotePage {
            objects: self
                .files
                .lock()
                .unwrap()
                .iter()
                .filter(|(path, _)| path.starts_with(prefix))
                .map(|(path, bytes)| wire::RemoteObject {
                    path: path.clone(),
                    object_id: path.clone(),
                    bytes: wire::Counter(bytes.len() as u64),
                })
                .collect(),
            next_cursor: None,
        })
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, Self::Error> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        let bytes = self
            .files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or(std::io::ErrorKind::NotFound)?;
        assert!(bytes.len() <= max);
        Ok(bytes)
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, Self::Error> {
        if self.fail_upload.load(Ordering::SeqCst) {
            return Err(std::io::ErrorKind::ConnectionReset.into());
        }
        self.requests.fetch_add(1, Ordering::SeqCst);
        self.uploads.fetch_add(1, Ordering::SeqCst);
        let mut files = self.files.lock().unwrap();
        if let Some(previous) = files.get(path) {
            assert_eq!(previous, bytes);
            return Ok(wire::PutOutcome::AlreadyPresent);
        }
        files.insert(path.into(), bytes.into());
        Ok(wire::PutOutcome::Created)
    }
}

#[tokio::test]
async fn failed_first_merge_preserves_connect_controls_after_restart() {
    let remote = BatchRemote::default();
    let mut cloud = Connection::open_in_memory().unwrap();
    storage::initialize(&cloud).unwrap();
    let save = |db: &Connection, title: &str| {
        storage::save_grammar(
            db,
            &storage::GrammarSaveRequest {
                operation: title.replace(' ', "-"),
                id: None,
                revision: None,
                title: title.into(),
                body: title.into(),
                category_ids: vec![],
            },
            100,
        )
        .unwrap();
    };
    save(&cloud, "Cloud note");
    storage::synchronize(&mut cloud, &remote).await.unwrap();
    let root = std::env::temp_dir().join(format!("lexique-first-merge-{}", std::process::id()));
    assert!(!root.exists());
    std::fs::create_dir(&root).unwrap();
    let path = root.join("learning.sqlite3");
    let mut local = Connection::open(&path).unwrap();
    storage::initialize(&local).unwrap();
    save(&local, "Local note");
    local.execute("INSERT INTO app_metadata(key,value) VALUES('sync-account-email','provider@example.test')", []).unwrap();
    remote.fail_upload.store(true, Ordering::SeqCst);
    assert!(matches!(
        storage::connect_sync_dataset(
            &mut local,
            &remote,
            storage::FirstConnectChoice::Merge,
            |_| Ok(())
        )
        .await,
        Err(storage::SyncError::Remote(_))
    ));
    assert_eq!(
        persisted_failure_state(&local, &DriveError::Transport.into()).unwrap(),
        SyncState::NeedsFirstConnect
    );
    assert_eq!(
        persisted_failure_state(&local, &DriveError::ReauthorizationNeeded.into()).unwrap(),
        SyncState::ReauthorizationNeeded
    );
    assert_eq!(
        local
            .query_row("SELECT status FROM sync_state WHERE id=1", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        "disconnected"
    );
    for status in ["synced", "pending_upload", "offline"] {
        local
            .execute("UPDATE sync_state SET status=?1 WHERE id=1", [status])
            .unwrap();
        assert_eq!(
            read_view(&local, false).unwrap().state,
            SyncState::NeedsFirstConnect
        );
    }
    drop(local);
    let local = Connection::open(&path).unwrap();
    let view = read_view(&local, false).unwrap();
    let notes = storage::list_grammar(&local, "", "created-asc").unwrap();
    drop(local);
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(view.state, SyncState::NeedsFirstConnect);
    assert!(view.last_sync_at.is_none());
    assert!(view.folder_id.is_none());
    assert!(view.account_email.is_some());
    assert!(view.pending > 0);
    assert_eq!(notes.len(), 2);
}

#[tokio::test]
async fn native_cycle_blocks_unsupported_formats_and_quarantines_damaged_media() {
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let remote = BatchRemote::default();
    storage::synchronize(&mut db, &remote).await.unwrap();
    storage::save_grammar(
        &db,
        &storage::GrammarSaveRequest {
            operation: "quarantine-pending".into(),
            id: None,
            revision: None,
            title: "Preserve pending learning".into(),
            body: "Exact body".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap();
    let pending = storage::sync_outbox(&db).unwrap();
    let uploads = remote.uploads.load(Ordering::SeqCst);
    let original = remote.files.lock().unwrap()["dataset.json"].clone();
    let (_interrupt, mut cancellation) = watch::channel(0);
    for mutation in ["truncated", "protocol_version", "encryption"] {
        let mut metadata: serde_json::Value = serde_json::from_slice(&original).unwrap();
        let bytes = match mutation {
            "truncated" => b"{".to_vec(),
            "protocol_version" => {
                metadata[mutation] = 2.into();
                serde_json::to_vec(&metadata).unwrap()
            }
            _ => {
                metadata[mutation] = "future".into();
                serde_json::to_vec(&metadata).unwrap()
            }
        };
        remote
            .files
            .lock()
            .unwrap()
            .insert("dataset.json".into(), bytes);
        let error = native_cycle(&mut db, &remote, true, &mut cancellation)
            .await
            .unwrap_err();
        let expected = if mutation == "truncated" {
            SyncState::Quarantined
        } else {
            SyncState::UpgradeRequired
        };
        assert_eq!(error.state, expected, "{error}");
        assert_eq!(persisted_failure_state(&db, &error).unwrap(), expected);
        assert_eq!(read_view(&db, false).unwrap().state, expected);
        assert_eq!(storage::sync_outbox(&db).unwrap(), pending);
        assert_eq!(
            storage::list_grammar(&db, "", "created-asc").unwrap().len(),
            1
        );
        assert_eq!(remote.uploads.load(Ordering::SeqCst), uploads);
    }
}

#[tokio::test]
async fn empty_bootstrap_verifies_checkpoint_and_incrementals_without_upload_or_nonempty_replacement()
 {
    let remote = BatchRemote::default();
    let mut source = Connection::open_in_memory().unwrap();
    storage::initialize(&source).unwrap();
    storage::synchronize(&mut source, &remote).await.unwrap();
    storage::save_grammar(
        &source,
        &storage::GrammarSaveRequest {
            operation: "incremental".into(),
            id: None,
            revision: None,
            title: "After complete checkpoint".into(),
            body: "Exact incremental content".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap();
    storage::synchronize(&mut source, &remote).await.unwrap();
    let uploads = remote.uploads.load(Ordering::SeqCst);
    let mut empty = Connection::open_in_memory().unwrap();
    storage::initialize(&empty).unwrap();
    let report = bootstrap_empty_dataset(&mut empty, &remote)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(report.status, storage::SyncStatus::UpToDate);
    assert_eq!(
        storage::list_grammar(&empty, "", "created-asc").unwrap()[0].body,
        "Exact incremental content"
    );
    assert_eq!(remote.uploads.load(Ordering::SeqCst), uploads);
    assert!(storage::sync_outbox(&empty).unwrap().is_empty());
    let view = read_view(&empty, false).unwrap();
    assert_eq!(view.state, SyncState::Synced);
    assert!(view.last_sync_at.is_some());
    let requests = remote.requests.load(Ordering::SeqCst);
    assert!(
        bootstrap_empty_dataset(&mut empty, &remote)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(remote.requests.load(Ordering::SeqCst), requests);
    for corrupt in [false, true] {
        let mut empty = Connection::open_in_memory().unwrap();
        storage::initialize(&empty).unwrap();
        let path = remote
            .files
            .lock()
            .unwrap()
            .keys()
            .find(|p| p.starts_with("snapshots/"))
            .unwrap()
            .clone();
        let bytes = remote.files.lock().unwrap().remove(&path).unwrap();
        if corrupt {
            remote
                .files
                .lock()
                .unwrap()
                .insert(path.clone(), b"invalid checkpoint".to_vec());
        }
        let report = bootstrap_empty_dataset(&mut empty, &remote)
            .await
            .unwrap()
            .unwrap();
        assert_ne!(report.status, storage::SyncStatus::UpToDate);
        assert!(
            storage::list_grammar(&empty, "", "created-asc")
                .unwrap()
                .is_empty()
        );
        assert!(storage::sync_outbox(&empty).unwrap().is_empty());
        remote.files.lock().unwrap().insert(path, bytes);
    }
    let mut deleted = Connection::open_in_memory().unwrap();
    storage::initialize(&deleted).unwrap();
    let note = storage::save_grammar(
        &deleted,
        &storage::GrammarSaveRequest {
            operation: "deleted".into(),
            id: None,
            revision: None,
            title: "Removed".into(),
            body: "Body".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap()
    .record;
    storage::delete_grammar(&deleted, note.id, note.revision).unwrap();
    assert!(!storage::sync_local_is_empty(&deleted).unwrap());
    assert!(
        bootstrap_empty_dataset(&mut deleted, &remote)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn native_rating_bursts_debounce_into_one_batch_and_empty_cycles_do_not_upload() {
    let mut db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let remote = BatchRemote::default();
    let (_interrupt, mut cancellation) = watch::channel(0);
    let mut cards = vec![];
    for index in 0..3 {
        let note = storage::save_grammar(
            &db,
            &storage::GrammarSaveRequest {
                operation: format!("note-{index}"),
                id: None,
                revision: None,
                title: format!("Note {index}"),
                body: "Body".into(),
                category_ids: vec![],
            },
            100,
        )
        .unwrap()
        .record;
        let note = storage::save_grammar_card(
            &db,
            &storage::GrammarCardRequest {
                operation: format!("card-{index}"),
                id: note.id,
                revision: note.revision,
                question: "Question".into(),
                answer: "Answer".into(),
            },
            101,
        )
        .unwrap()
        .record;
        cards.push(note.card.unwrap().id);
    }
    native_cycle(&mut db, &remote, true, &mut cancellation)
        .await
        .unwrap();
    let start = Instant::now();
    let mut schedule = Schedule::new(start, 5);
    assert_eq!(
        schedule.due(start + Duration::from_secs(5), false),
        Some(false)
    );
    schedule.completed(start + Duration::from_secs(5), false, true, 0);
    let requests = remote.requests.load(Ordering::SeqCst);
    for (index, card) in cards.into_iter().enumerate() {
        storage::rate_card(
            &mut db,
            &storage::RatingRequest {
                operation: format!("rating-{index}"),
                card_id: card,
                expected_revision: 0,
                rating: storage::Rating::Good,
                now: 1_800_000_100,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        let pending = db
            .query_row(
                "SELECT max(rowid) FROM sync_outbox WHERE published_at IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        schedule.observe(start + Duration::from_secs(index as u64 * 10), pending);
        assert_eq!(remote.requests.load(Ordering::SeqCst), requests);
    }
    assert_eq!(schedule.due(start + Duration::from_secs(49), false), None);
    assert_eq!(
        schedule.due(start + Duration::from_secs(50), false),
        Some(true)
    );
    db.execute("UPDATE sync_state SET remote_root_id='connected-folder',last_sync_at='2026-12-01T00:00:00Z' WHERE id=1", []).unwrap();
    let uploads = remote.uploads.load(Ordering::SeqCst);
    let pulled = native_cycle(&mut db, &remote, false, &mut cancellation)
        .await
        .unwrap();
    assert_eq!(pulled.status, storage::SyncStatus::PendingUpload);
    assert_eq!(remote.uploads.load(Ordering::SeqCst), uploads);
    let view = read_view(&db, false).unwrap();
    assert_eq!(view.state, SyncState::PendingUpload);
    assert_ne!(view.last_sync_at.as_deref(), Some("2026-12-01T00:00:00Z"));
    let report = native_cycle(&mut db, &remote, true, &mut cancellation)
        .await
        .unwrap();
    assert_eq!(report.published, 1);
    assert_eq!(report.pending, 0);
    let batches = remote
        .files
        .lock()
        .unwrap()
        .iter()
        .filter(|(path, _)| path.starts_with("commits/"))
        .map(|(_, bytes)| wire::decode_json::<wire::CommitManifest>(bytes.as_slice()).unwrap())
        .filter(|manifest| manifest.commit_type == wire::CommitType::OplogBatch)
        .collect::<Vec<_>>();
    assert_eq!(batches.len(), 1);
    assert_eq!(
        batches[0]
            .objects
            .iter()
            .map(|object| object.record_count)
            .sum::<u32>(),
        3
    );
    let uploads = remote.uploads.load(Ordering::SeqCst);
    assert_eq!(
        native_cycle(&mut db, &remote, true, &mut cancellation)
            .await
            .unwrap()
            .published,
        0
    );
    assert_eq!(remote.uploads.load(Ordering::SeqCst), uploads);
}

#[test]
fn local_sqlite_sync_failure_is_unavailable_and_preserves_context() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let sqlite = db
        .execute("SELECT * FROM missing_fixture_table", [])
        .unwrap_err();
    let error = retain_sync_error::<std::io::Error>(
        &db,
        storage::SyncError::Storage(storage::StorageError::Database(sqlite)),
    );
    assert_eq!(error.state, SyncState::Unavailable);
    assert!(error.to_string().contains("missing_fixture_table"));
    assert_ne!(
        db.query_row("SELECT status FROM sync_state WHERE id=1", [], |row| row
            .get::<_, String>(
            0
        ))
        .unwrap(),
        "quarantined"
    );
}

#[test]
fn persisted_failure_read_errors_preserve_the_original_failure() {
    let db = Connection::open_in_memory().unwrap();
    let error = SyncFailure::from(DriveError::Transport);
    let result = persisted_failure_state(&db, &error).unwrap_err();
    assert_eq!(result.state, SyncState::Unavailable);
    assert!(result.to_string().contains("sync_state"));
    assert!(result.to_string().contains("Google transport failed"));
}

#[tokio::test]
async fn durable_upload_id_and_batch_id_roll_back_together() {
    use wire::RemoteSyncStore;
    let service =
        crate::google_drive::tests::mock(vec![(200, "", r#"{"ids":["reserved-id"]}"#.into())])
            .await;
    let seed = Connection::open_in_memory().unwrap();
    storage::initialize(&seed).unwrap();
    let root = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!(
            "drive-id-fixture-{}",
            storage::sync_state(&seed).unwrap().replica_id
        ));
    std::fs::create_dir_all(&root).unwrap();
    let database = root.join("learning.sqlite3");
    let mut db = Connection::open(&database).unwrap();
    storage::initialize(&db).unwrap();
    storage::create_category(&db, "Pending upload").unwrap();
    let batch = storage::freeze_sync_batch(&mut db).unwrap().unwrap();
    db.execute_batch("CREATE TRIGGER fail_batch_id BEFORE UPDATE OF remote_file_id ON sync_batches BEGIN SELECT RAISE(ABORT,'batch-id-fixture'); END;").unwrap();
    let remote = drive::DurableDrive {
        store: crate::google_drive::tests::drive(&service)
            .bind("root")
            .unwrap(),
        folder: "root".into(),
        database,
    };
    let error = remote
        .put_immutable(&batch.manifest.objects[0].path, &batch.objects[0])
        .await
        .unwrap_err();
    assert!(error.to_string().contains("batch-id-fixture"));
    let ids: i64 = db
        .query_row("SELECT count(*) FROM sync_upload_sessions", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(
        ids, 0,
        "failed batch ID retention must roll back the reserved upload ID"
    );
    drop(remote);
    drop(db);
    std::fs::remove_dir_all(root).unwrap();
}
