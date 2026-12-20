use super::{credentials::*, state::*, *};
use crate::translation_store::CredentialStore;
use rusqlite::Connection;
use std::collections::BTreeMap;

#[derive(Default)]
struct Credentials {
    slots: Mutex<BTreeMap<String, String>>,
    fail_write: bool,
    fail_clear: bool,
}

impl CredentialStore for Credentials {
    fn read(&self, slot: &str) -> Result<Option<String>, String> {
        Ok(self.slots.lock().unwrap().get(slot).cloned())
    }
    fn write(&self, slot: &str, value: &str) -> Result<(), String> {
        if self.fail_write {
            return Err("fixture write failed".into());
        }
        self.slots.lock().unwrap().insert(slot.into(), value.into());
        Ok(())
    }
    fn clear(&self, slot: &str) -> Result<(), String> {
        if self.fail_write && slot == "sync_client:google_drive" {
            return Err("fixture client clear failed".into());
        }
        if self.fail_clear && slot == "sync_oauth:google_drive" {
            return Err("fixture clear failed".into());
        }
        self.slots.lock().unwrap().remove(slot);
        Ok(())
    }
}

#[test]
fn legacy_google_client_moves_to_the_provider_slot_without_changing_configuration() {
    let credentials = Credentials::default();
    credentials
        .write("google_drive_client", "fixture.apps.googleusercontent.com")
        .unwrap();
    assert_eq!(
        read_client(&credentials).unwrap().as_deref(),
        Some("fixture.apps.googleusercontent.com")
    );
    assert_eq!(
        credentials
            .read("sync_client:google_drive")
            .unwrap()
            .as_deref(),
        Some("fixture.apps.googleusercontent.com")
    );
    assert!(credentials.read("google_drive_client").unwrap().is_none());
}

#[test]
fn failed_legacy_client_migration_keeps_the_original_slot_for_retry() {
    let credentials = Credentials {
        fail_write: true,
        ..Credentials::default()
    };
    credentials.slots.lock().unwrap().insert(
        "google_drive_client".into(),
        "fixture.apps.googleusercontent.com".into(),
    );
    assert!(read_client(&credentials).is_err());
    assert_eq!(
        credentials.read("google_drive_client").unwrap().as_deref(),
        Some("fixture.apps.googleusercontent.com")
    );
    assert!(
        credentials
            .read("sync_client:google_drive")
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn legacy_google_tokens_continue_without_authorization_and_move_to_the_provider_slot() {
    let credentials = Arc::new(Credentials::default());
    let client = "fixture.apps.googleusercontent.com";
    let tokens = serde_json::json!({"client_binding":wire::sha256(client.as_bytes()),"access_token":"retained-access","refresh_token":"retained-refresh","expires_at":4102444800_u64}).to_string();
    credentials.write("google_drive_oauth", &tokens).unwrap();
    let oauth = crate::google_drive::OAuth::new(
        crate::google_drive::OAuthConfig::byo(client.into()).unwrap(),
        credentials.clone(),
    )
    .unwrap();
    assert_eq!(
        oauth.access_token().await.unwrap().as_str(),
        "retained-access"
    );
    assert_eq!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .as_deref(),
        Some(tokens.as_str())
    );
    assert!(credentials.read("google_drive_oauth").unwrap().is_none());
}

#[test]
fn saved_json_requires_a_valid_secret_but_legacy_id_remains_readable() {
    let credentials = Credentials::default();
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    for secret in ["", "has space", "\n", &"s".repeat(4097)] {
        credentials
            .write(
                "sync_client:google_drive",
                &serde_json::json!({
                    "client_id": "fixture.apps.googleusercontent.com", "client_secret": secret,
                })
                .to_string(),
            )
            .unwrap();
        assert!(read_client(&credentials).is_err());
        assert!(read_oauth_config(&credentials).is_err());
        let mut view = read_view(&db, false).unwrap();
        load_client(&credentials, &mut view);
        assert_eq!(view.state, SyncState::ConfigurationNeeded);
        assert!(!view.error.unwrap().contains(secret) || secret.is_empty());
    }
    credentials
        .write(
            "sync_client:google_drive",
            "fixture.apps.googleusercontent.com",
        )
        .unwrap();
    assert!(read_oauth_config(&credentials).unwrap().is_some());
}

#[test]
fn failed_client_save_preserves_previous_client_and_tokens() {
    for (fail_write, fail_clear) in [(true, false), (false, true)] {
        let credentials = Credentials {
            fail_write,
            fail_clear,
            ..Credentials::default()
        };
        let original = BTreeMap::from([
            (
                "sync_client:google_drive".into(),
                "fixture.apps.googleusercontent.com".into(),
            ),
            ("sync_oauth:google_drive".into(), "retained-token".into()),
        ]);
        *credentials.slots.lock().unwrap() = original.clone();
        let result = save_client(
            &credentials,
            Some("replacement.apps.googleusercontent.com"),
            Some("replacement-secret"),
        );
        let error = result.unwrap_err();
        assert!(!error.to_string().contains("replacement-secret"));
        assert!(!error.to_string().contains("retained-token"));
        assert_eq!(*credentials.slots.lock().unwrap(), original);
        assert!(save_client(&credentials, None, None).is_err());
        assert_eq!(*credentials.slots.lock().unwrap(), original);
    }
}

#[test]
fn saved_client_clears_stale_authorization_feedback_and_discovery() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let mut view = read_view(&db, false).unwrap();
    view.state = SyncState::ConfigurationNeeded;
    view.error = Some("Previous configuration failure".into());
    view.account_email = Some("previous@example.test".into());
    view.created_folder_id = Some("previous-folder".into());
    view.datasets.push(crate::google_drive::DatasetRoot {
        folder_id: "previous-folder".into(),
        name: "Previous dataset".into(),
        dataset_id: "previous-dataset".into(),
        modified_time: None,
    });
    view.client_saved(true);
    assert_eq!(view.state, SyncState::Disconnected);
    assert_eq!(view.client_mode, ClientMode::Byo);
    assert!(view.error.is_none() && view.account_email.is_none());
    assert!(view.datasets.is_empty() && view.created_folder_id.is_none() && view.report.is_none());
}

#[tokio::test]
async fn provider_switch_rejects_active_connections_and_cleanup_before_dispatch() {
    for (connected, cleanup, code) in [
        (true, false, "sync_provider_connected"),
        (false, true, "sync_provider_cleanup_pending"),
        (false, false, "sync_provider_unavailable"),
    ] {
        let db = Connection::open_in_memory().unwrap();
        storage::initialize(&db).unwrap();
        let mut view = read_view(&db, false).unwrap();
        view.folder_id = connected.then(|| "google-root".into());
        view.cleanup_pending = cleanup;
        if code == "sync_provider_unavailable" {
            view.available_providers = vec![wire::SyncProvider::GoogleDrive];
        }
        let (commands, _receiver) = mpsc::channel(1);
        let (interrupt, _) = watch::channel(0);
        let runtime = SyncRuntime {
            view: Arc::new(Mutex::new(view)),
            commands,
            interrupt,
            manual: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicBool::new(false)),
            stopped: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(Notify::new()),
            thread: Mutex::new(None),
        };
        let action: SyncAction = serde_json::from_value(
            serde_json::json!({ "action": "provider", "provider": "onedrive" }),
        )
        .unwrap();
        assert_eq!(runtime.action(action).await.err().unwrap(), code);
    }
}

#[tokio::test]
async fn client_change_interrupts_authorization_before_dispatch() {
    let db = Connection::open_in_memory().unwrap();
    storage::initialize(&db).unwrap();
    let view = read_view(&db, false).unwrap();
    let (commands, mut receiver) = mpsc::channel::<Envelope>(1);
    let (interrupt, mut cancellation) = watch::channel(0);
    let runtime = SyncRuntime {
        view: Arc::new(Mutex::new(view.clone())),
        commands,
        interrupt,
        manual: Arc::new(AtomicBool::new(false)),
        running: Arc::new(AtomicBool::new(false)),
        stopped: Arc::new(AtomicBool::new(false)),
        notify: Arc::new(Notify::new()),
        thread: Mutex::new(None),
    };
    let worker = async {
        cancellation.changed().await.unwrap();
        let envelope = receiver.recv().await.unwrap();
        assert_eq!(envelope.generation, *cancellation.borrow());
        envelope
            .reply
            .send(Ok(SyncResponse::Status(view)))
            .unwrap_or_else(|_| panic!("reply dropped"));
    };
    let action = runtime.action(SyncAction::Client {
        client_id: Some("fixture.apps.googleusercontent.com".into()),
        client_secret: Some(zeroize::Zeroizing::new("fixture-secret".into())),
    });
    tokio::time::timeout(Duration::from_secs(1), async {
        let (result, ()) = tokio::join!(action, worker);
        assert!(result.is_ok());
    })
    .await
    .expect("configuration waited for authorization timeout");
}
#[test]
fn onedrive_public_client_requires_only_uuid_and_preserves_google_credentials() {
    use crate::translation_store::CredentialStore;
    let store = Credentials::default();
    store
        .write("sync_client:google_drive", "google-configuration")
        .unwrap();
    store
        .write("sync_oauth:google_drive", "google-token")
        .unwrap();
    let id = "12345678-1234-1234-1234-123456789abc";
    assert!(
        super::credentials::save_provider_client(
            &store,
            lexique_sync::SyncProvider::OneDrive,
            Some(id),
            None
        )
        .unwrap()
    );
    assert_eq!(
        store.read("sync_client:onedrive").unwrap().as_deref(),
        Some(id)
    );
    assert_eq!(
        store.read("sync_client:google_drive").unwrap().as_deref(),
        Some("google-configuration")
    );
    assert_eq!(
        store.read("sync_oauth:google_drive").unwrap().as_deref(),
        Some("google-token")
    );
    assert!(
        super::credentials::save_provider_client(
            &store,
            lexique_sync::SyncProvider::OneDrive,
            Some(id),
            Some("secret")
        )
        .is_err()
    );
    assert!(
        super::credentials::save_provider_client(
            &store,
            lexique_sync::SyncProvider::OneDrive,
            Some("bad"),
            None
        )
        .is_err()
    );
}
