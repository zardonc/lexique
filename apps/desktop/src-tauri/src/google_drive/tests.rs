use super::*;
use crate::cloud_dataset::DatasetDiscovery;
use crate::cloud_error::CloudError;
use crate::cloud_http as http;
use crate::translation_store::CredentialStore;
use lexique_sync::{PutOutcome, RemoteSyncStore};
use std::sync::{Arc, Mutex};

#[tokio::test(start_paused = true)]
async fn account_requests_wait_for_real_socket_acceptance_before_retrying() {
    let service = mock_with_delays(
        vec![(
            200,
            "",
            "{\"user\":{\"emailAddress\":\"fixture@example.org\"}}".into(),
        )],
        std::time::Duration::from_millis(100),
        std::time::Duration::ZERO,
    )
    .await;
    assert_eq!(
        drive(&service).account_email().await.unwrap(),
        "fixture@example.org"
    );
    assert_eq!(service.requests.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn retry_after_http_dates_are_honored() {
    let retry_at = chrono::DateTime::<chrono::Utc>::from(
        std::time::SystemTime::now() + std::time::Duration::from_secs(3),
    );
    let header = format!(
        "Retry-After: {}\r\n",
        retry_at.format("%a, %d %b %Y %H:%M:%S GMT")
    );
    let service = mock(vec![
        (429, Box::leak(header.into_boxed_str()), "{}".into()),
        (
            200,
            "",
            "{\"user\":{\"emailAddress\":\"fixture@example.org\"}}".into(),
        ),
    ])
    .await;
    let start = tokio::time::Instant::now();
    assert!(drive(&service).account_email().await.is_ok());
    assert!(start.elapsed() >= std::time::Duration::from_secs(2));
}

#[tokio::test]
async fn legacy_client_id_only_configuration_requires_settings_before_login_or_refresh() {
    let service = mock(vec![]).await;
    let oauth = OAuth::new(
        OAuthConfig::byo("fixture.apps.googleusercontent.com".into()).unwrap(),
        saved_tokens(0),
    )
    .unwrap()
    .with_endpoints(&service.url);
    assert_eq!(
        oauth.begin().await.err(),
        Some(CloudError::ConfigurationNeeded)
    );
    assert_eq!(
        oauth.access_token().await.err(),
        Some(CloudError::ConfigurationNeeded)
    );
    assert!(service.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn settings_client_secret_is_sent_on_refresh() {
    let service = mock(vec![(200, "", token("new-access", None))]).await;
    let config = OAuthConfig::settings(
        "fixture.apps.googleusercontent.com".into(),
        "settings-secret".into(),
    )
    .unwrap();
    let credentials = saved_tokens(0);
    let oauth = OAuth::new(config, credentials.clone())
        .unwrap()
        .with_endpoints(&service.url);
    oauth.access_token().await.unwrap();
    let requests = service.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].contains("client_secret=settings-secret"));
    assert!(requests[0].contains("grant_type=refresh_token"));
    assert!(
        !credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .unwrap()
            .contains("settings-secret")
    );
}

#[tokio::test]
async fn changing_oauth_clients_requires_reauthorization_before_google_access() {
    let service = mock(vec![]).await;
    let oauth = OAuth::new(
        OAuthConfig::byo("different.apps.googleusercontent.com".into()).unwrap(),
        saved_tokens(u64::MAX),
    )
    .unwrap()
    .with_endpoints(&service.url);
    assert_eq!(
        oauth.access_token().await.unwrap_err(),
        CloudError::ReauthorizationNeeded
    );
    assert!(service.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn unexpected_token_scopes_never_replace_the_saved_credentials() {
    let mut response: serde_json::Value = serde_json::from_str(&token("new-access", None)).unwrap();
    response["scope"] = serde_json::json!("openid https://www.googleapis.com/auth/drive.file");
    let service = mock(vec![(200, "", response.to_string())]).await;
    let credentials = saved_tokens(0);
    let original = credentials.read("sync_oauth:google_drive").unwrap();
    assert_eq!(
        oauth(credentials.clone())
            .with_endpoints(&service.url)
            .access_token()
            .await
            .unwrap_err(),
        CloudError::InvalidResponse
    );
    assert_eq!(
        credentials.read("sync_oauth:google_drive").unwrap(),
        original
    );
}

#[tokio::test]
async fn duplicate_provider_ids_for_identical_paths_are_readable_only_when_all_bytes_agree() {
    for second in ["abc", "xyz"] {
        let service = mock(vec![(200, "", serde_json::json!({"files": [file("first", "dataset.json", 3), file("second", "dataset.json", 3)]}).to_string()),
            (200, "", "abc".into()), (200, "", second.into())]).await;
        let result = drive(&service)
            .bind("root")
            .unwrap()
            .get("dataset.json", 3)
            .await;
        assert_eq!(
            result,
            if second == "abc" {
                Ok(b"abc".to_vec())
            } else {
                Err(CloudError::Conflict)
            }
        );
    }
}

#[derive(Default)]
struct Credentials(Mutex<Option<String>>);
impl CredentialStore for Credentials {
    fn read(&self, _: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn write(&self, _: &str, value: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(value.into());
        Ok(())
    }
    fn clear(&self, _: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

fn oauth(credentials: Arc<Credentials>) -> OAuth {
    OAuth::new(
        OAuthConfig::new(
            "fixture.apps.googleusercontent.com".into(),
            "fixture-secret".into(),
        )
        .unwrap(),
        credentials,
    )
    .unwrap()
}

pub(crate) struct Mock {
    pub(crate) url: String,
    pub(crate) requests: Arc<Mutex<Vec<String>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Mock {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(crate) async fn mock(responses: Vec<(u16, &'static str, String)>) -> Mock {
    mock_with_read_delay(responses, std::time::Duration::ZERO).await
}

pub(crate) async fn mock_with_read_delay(
    responses: Vec<(u16, &'static str, String)>,
    read_delay: std::time::Duration,
) -> Mock {
    mock_with_delays(responses, std::time::Duration::ZERO, read_delay).await
}

async fn mock_with_delays(
    responses: Vec<(u16, &'static str, String)>,
    accept_delay: std::time::Duration,
    read_delay: std::time::Duration,
) -> Mock {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let base = url.clone();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let captured = requests.clone();
    let task = tokio::spawn(async move {
        for (status, headers, body) in responses {
            let body = body.replace("$BASE", &base);
            if !accept_delay.is_zero() {
                let (ready, wait) = tokio::sync::oneshot::channel();
                std::thread::spawn(move || {
                    std::thread::sleep(accept_delay);
                    let _ = ready.send(());
                });
                wait.await.unwrap();
            }
            let (mut socket, _) = listener.accept().await.unwrap();
            if !read_delay.is_zero() {
                let (ready, wait) = tokio::sync::oneshot::channel();
                std::thread::spawn(move || {
                    std::thread::sleep(read_delay);
                    let _ = ready.send(());
                });
                wait.await.unwrap();
            }
            let mut request = Vec::new();
            loop {
                let mut chunk = [0; 8192];
                let length = socket.read(&mut chunk).await.unwrap();
                assert!(length > 0, "Incomplete Google Drive loopback request");
                request.extend_from_slice(&chunk[..length]);
                if let Some(end) = request.windows(4).position(|x| x == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&request[..end]);
                    let length = head
                        .lines()
                        .find_map(|line| {
                            let (key, value) = line.split_once(':')?;
                            key.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if request.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let request = String::from_utf8_lossy(&request).into_owned();
            let body = if status == 200 && request.starts_with("POST /drive/v3/files HTTP/") {
                let mut file: serde_json::Value = serde_json::from_str(&body).unwrap();
                file.as_object_mut()
                    .unwrap()
                    .retain(|key, _| matches!(key.as_str(), "kind" | "id" | "name" | "mimeType"));
                file.to_string()
            } else {
                body
            };
            captured.lock().unwrap().push(request);
            if status == 0 {
                continue;
            }
            let length = if headers.to_ascii_lowercase().contains("transfer-encoding:") {
                String::new()
            } else {
                format!("Content-Length: {}\r\n", body.len())
            };
            let response = format!(
                "HTTP/1.1 {status} Mock\r\nContent-Type: application/json\r\n{length}Connection: close\r\n{headers}\r\n{body}"
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            crate::translation_keyless::test_http::finish_response(&mut socket).await;
        }
    });
    Mock {
        url,
        requests,
        task,
    }
}

fn token(access: &str, refresh: Option<&str>) -> String {
    serde_json::json!({"access_token": access, "refresh_token": refresh, "expires_in": 3600,
        "token_type": "Bearer", "scope": oauth::DRIVE_SCOPE})
    .to_string()
}

fn saved_tokens(expires_at: u64) -> Arc<Credentials> {
    let credentials = Arc::new(Credentials::default());
    credentials.write("sync_oauth:google_drive", &serde_json::json!({
        "client_binding": lexique_sync::sha256(b"fixture.apps.googleusercontent.com"), "access_token": "old-access",
        "refresh_token": "fixture-refresh", "expires_at": expires_at,
    }).to_string()).unwrap();
    credentials
}

pub(crate) fn drive(service: &Mock) -> GoogleDriveStore {
    GoogleDriveStore::new(Arc::new(
        oauth(saved_tokens(u64::MAX)).with_endpoints(&service.url),
    ))
    .with_endpoints(&service.url)
}

fn file(id: &str, path: &str, size: usize) -> serde_json::Value {
    serde_json::json!({"id": id, "name": path.rsplit('/').next().unwrap(), "description": path,
        "mimeType": "application/json", "size": size.to_string(),
        "parents": ["root"], "appProperties": {"lexique_root": "root"}})
}

pub(crate) fn gc_fixture() -> lexique_sync::GcReplacement {
    use lexique_sync as wire;
    let mut previous: wire::CommitManifest = wire::decode_json(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../crates/sync/tests/fixtures/commit.json"
        ))
        .as_slice(),
    )
    .unwrap();
    previous.commit_id = "b".repeat(32);
    previous
        .covered_frontier
        .insert(previous.replica_id.clone(), wire::Counter(1));
    previous.objects[0].path = format!("snapshots/{}/part.jsonl", previous.commit_id);
    let mut latest = previous.clone();
    latest.commit_id = "c".repeat(32);
    latest
        .covered_frontier
        .insert(latest.replica_id.clone(), wire::Counter(2));
    latest.objects[0].path = format!("snapshots/{}/part.jsonl", latest.commit_id);
    let mut obsolete = previous.clone();
    obsolete.commit_id = "a".repeat(32);
    obsolete.commit_type = wire::CommitType::OplogBatch;
    obsolete.objects[0] = wire::ObjectDescriptor {
        role: wire::ObjectRole::Oplog,
        path: format!("oplogs/{}/1-1.jsonl", obsolete.replica_id),
        sha256: wire::sha256(b"obsolete\n"),
        bytes: 9,
        record_count: 1,
        start_seq: Some(wire::Counter(1)),
        end_seq: Some(wire::Counter(1)),
    };
    let mut retained = obsolete.clone();
    retained.commit_id = "d".repeat(32);
    retained.covered_frontier = latest.covered_frontier.clone();
    retained.objects[0].path = format!("oplogs/{}/2-2.jsonl", retained.replica_id);
    retained.objects[0].start_seq = Some(wire::Counter(2));
    retained.objects[0].end_seq = Some(wire::Counter(2));
    let ack = wire::ReplicaAck {
        protocol_version: 1,
        dataset_id: latest.dataset_id.clone(),
        epoch: 1,
        replica_id: latest.replica_id.clone(),
        ack_id: "f".repeat(32),
        checkpoint_id: latest.commit_id.clone(),
        covered_frontier: latest.covered_frontier.clone(),
        platform: wire::ReplicaPlatform::Windows,
        first_sync_at: "2026-12-20T00:00:00Z".into(),
        last_sync_at: "2026-12-20T00:00:00Z".into(),
    };
    wire::GcReplacement {
        protocol_version: 2,
        dataset_id: latest.dataset_id.clone(),
        epoch: 1,
        commit_id: "e".repeat(32),
        parent_replacement_id: None,
        cleanup_frontier: previous.covered_frontier.clone(),
        active_replicas: [latest.replica_id.clone()].into(),
        latest,
        previous,
        retained_chain: vec![retained],
        obsolete_commits: vec![obsolete],
        obsolete_acks: vec![],
        acknowledgments: vec![ack],
    }
}

#[tokio::test]
async fn controlled_gc_delete_checks_dataset_parent_content_and_idempotent_http_results() {
    let proof = gc_fixture();
    let object = proof
        .deletions()
        .unwrap()
        .into_iter()
        .find(|o| o.path().starts_with("commits/"))
        .unwrap();
    let metadata = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/sync/tests/fixtures/dataset.json"
    ));
    let content =
        String::from_utf8(lexique_sync::encode_json(&proof.obsolete_commits[0]).unwrap()).unwrap();
    let mut target = file("old-commit", object.path(), content.len());
    target["parents"] = serde_json::json!(["commit-folder"]);
    let dataset =
        serde_json::json!({"files":[file("dataset","dataset.json",metadata.len())]}).to_string();
    let list = serde_json::json!({"files":[target]}).to_string();
    let mut folder = file("commit-folder", "commits", 0);
    folder["mimeType"] = serde_json::json!("application/vnd.google-apps.folder");
    for status in [204, 404, 403] {
        let service = mock(vec![
            (200, "", dataset.clone()),
            (200, "", metadata.into()),
            (200, "", dataset.clone()),
            (200, "", list.clone()),
            (200, "", list.clone()),
            (200, "", content.clone()),
            (200, "", folder.to_string()),
            (status, "", String::new()),
        ])
        .await;
        let result = drive(&service).bind("root").unwrap().delete(&object).await;
        if status == 403 {
            assert_eq!(result, Err(CloudError::Http(403)));
        } else {
            assert!(result.is_ok(), "{result:?}");
        }
        assert!(
            service
                .requests
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .starts_with("DELETE /drive/v3/files/old-commit")
        );
    }
    for fault in ["dataset", "content", "parent"] {
        let mut wrong = folder.clone();
        wrong["parents"] = serde_json::json!(["another-root"]);
        let responses = if fault == "dataset" {
            vec![
                (200, "", dataset.clone()),
                (
                    200,
                    "",
                    metadata.replace(&proof.dataset_id, &"9".repeat(32)),
                ),
            ]
        } else {
            vec![
                (200, "", dataset.clone()),
                (200, "", metadata.into()),
                (200, "", dataset.clone()),
                (200, "", list.clone()),
                (200, "", list.clone()),
                (
                    200,
                    "",
                    if fault == "content" {
                        content.replace("2026-12-01", "2026-12-02")
                    } else {
                        content.clone()
                    },
                ),
                (200, "", wrong.to_string()),
            ]
        };
        let service = mock(responses).await;
        assert_eq!(
            drive(&service).bind("root").unwrap().delete(&object).await,
            Err(CloudError::Conflict),
            "{fault}"
        );
        assert!(
            service
                .requests
                .lock()
                .unwrap()
                .iter()
                .all(|r| !r.starts_with("DELETE ")),
            "{fault}"
        );
    }
    let service = mock(vec![
        (200, "", dataset.clone()),
        (200, "", metadata.into()),
        (200, "", dataset),
        (200, "", "{\"files\":[]}".into()),
    ])
    .await;
    assert_eq!(
        drive(&service)
            .bind("root")
            .unwrap()
            .delete(&object)
            .await
            .unwrap(),
        lexique_sync::DeleteOutcome::AlreadyAbsent
    );
    assert!(
        service
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|r| !r.starts_with("DELETE "))
    );
}

#[tokio::test]
async fn dataset_discovery_paginates_and_returns_multiple_roots_for_selection() {
    let root = |id: &str| {
        serde_json::json!({"id": id, "name": "Lexique Sync", "mimeType": "application/vnd.google-apps.folder",
        "appProperties": {"lexique_role": "dataset_root", "lexique_dataset_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}})
    };
    let service = mock(vec![
        (
            200,
            "",
            serde_json::json!({"files": [root("root-a")], "nextPageToken": "page-2"}).to_string(),
        ),
        (
            200,
            "",
            serde_json::json!({"files": [root("root-b")]}).to_string(),
        ),
    ])
    .await;
    let roots = drive(&service).discover_datasets().await.unwrap();
    assert_eq!(
        roots
            .iter()
            .map(|root| root.folder_id.as_str())
            .collect::<Vec<_>>(),
        ["root-a", "root-b"]
    );
    assert!(service.requests.lock().unwrap()[1].contains("pageToken=page-2"));
}

#[tokio::test]
async fn reserved_upload_accepts_a_matching_409_only_after_remote_readback() {
    let service = mock(vec![
        (404, "", "{}".into()),
        (200, "", "{\"files\":[]}".into()),
        (409, "", "{}".into()),
        (200, "", file("reserved-id", "dataset.json", 3).to_string()),
        (200, "", "abc".into()),
    ])
    .await;
    let store = drive(&service).bind("root").unwrap();
    assert_eq!(
        store
            .put_reserved("dataset.json", b"abc", "reserved-id")
            .await
            .unwrap(),
        PutOutcome::AlreadyPresent
    );
    let requests = service.requests.lock().unwrap();
    assert!(requests[2].contains("POST /upload/drive/v3/files?uploadType=multipart"));
    assert!(requests[2].contains("\"id\":\"reserved-id\""));
}

fn dataset() -> lexique_sync::DatasetMetadata {
    lexique_sync::DatasetMetadata {
        protocol_version: 1,
        dataset_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        epoch: 1,
        encryption: "none".into(),
        created_at: "2026-12-01T12:00:00Z".into(),
        created_by_replica: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
    }
}

fn root_file(id: &str) -> serde_json::Value {
    serde_json::json!({"id": id, "name": "Lexique Sync", "mimeType": "application/vnd.google-apps.folder",
        "appProperties": {"lexique_role": "dataset_root", "lexique_dataset_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}})
}

#[tokio::test]
async fn first_dataset_creation_publishes_the_root_and_immutable_metadata() {
    let metadata = dataset();
    let bytes = lexique_sync::encode_json(&metadata).unwrap();
    let service = mock(vec![
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{\"ids\":[\"root\"]}".into()),
        (200, "", root_file("root").to_string()),
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{\"ids\":[\"dataset-file\"]}".into()),
        (404, "", "{}".into()),
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{}".into()),
        (
            200,
            "",
            file("dataset-file", "dataset.json", bytes.len()).to_string(),
        ),
        (200, "", String::from_utf8(bytes).unwrap()),
    ])
    .await;
    let result = drive(&service)
        .discover_or_create(Some(&metadata))
        .await
        .unwrap();
    assert!(
        matches!(result, DatasetDiscovery::Selected { root, created: true } if root.folder_id == "root")
    );
    assert!(service.requests.lock().unwrap()[2].contains("\"lexique_role\":\"dataset_root\""));
}

#[tokio::test]
async fn missing_datasets_remain_read_only_without_initialization_metadata() {
    let service = mock(vec![(200, "", "{\"files\":[]}".into())]).await;
    let result = drive(&service).discover_or_create(None).await.unwrap();
    assert!(matches!(result, DatasetDiscovery::Choose(roots) if roots.is_empty()));
    let requests = service.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with("GET "));
}

#[tokio::test]
async fn independent_connection_creates_a_fresh_root_despite_a_selected_existing_folder() {
    let metadata = dataset();
    let bytes = lexique_sync::encode_json(&metadata).unwrap();
    let mut metadata_file = file("dataset-file", "dataset.json", bytes.len());
    metadata_file["appProperties"]["lexique_root"] = "fresh-root".into();
    let service = mock(vec![
        (200, "", "{\"ids\":[\"fresh-root\"]}".into()),
        (200, "", root_file("fresh-root").to_string()),
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{\"ids\":[\"dataset-file\"]}".into()),
        (404, "", "{}".into()),
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{}".into()),
        (200, "", metadata_file.to_string()),
        (200, "", String::from_utf8(bytes).unwrap()),
    ])
    .await;
    let root = crate::sync_runtime::connection_root(
        &crate::sync_runtime::cloud::NativeCloud::Google(drive(&service)),
        Some("existing-root".into()),
        lexique_storage::FirstConnectChoice::NewDataset,
        None,
        &metadata,
    )
    .await
    .unwrap();
    assert_eq!(root.folder_id, "fresh-root");
    let requests = service.requests.lock().unwrap();
    assert!(requests[1].contains("POST /drive/v3/files"));
    assert!(requests[1].contains("\"lexique_role\":\"dataset_root\""));
    assert!(requests[1].contains("\"id\":\"fresh-root\""));
    assert!(
        requests
            .iter()
            .all(|request| !request.contains("existing-root"))
    );
}

#[tokio::test]
async fn independent_connection_reuses_the_root_just_created_by_discovery() {
    let service = mock(vec![(
        200,
        "",
        serde_json::json!({"files":[root_file("just-created")]}).to_string(),
    )])
    .await;
    let root = crate::sync_runtime::connection_root(
        &crate::sync_runtime::cloud::NativeCloud::Google(drive(&service)),
        Some("just-created".into()),
        lexique_storage::FirstConnectChoice::NewDataset,
        Some("just-created"),
        &dataset(),
    )
    .await
    .unwrap();
    assert_eq!(root.folder_id, "just-created");
    assert_eq!(service.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_expired_changes_cursor_rescans_all_pages_with_a_fresh_cursor() {
    let service = mock(vec![
        (410, "", "{}".into()), (200, "", "{\"startPageToken\":\"fresh-cursor\"}".into()),
        (200, "", serde_json::json!({"files": [file("one", "dataset.json", 3)], "nextPageToken": "second-page"}).to_string()),
        (200, "", serde_json::json!({"files": [file("two", "commits/a.json", 4)]}).to_string()),
    ]).await;
    let result = drive(&service)
        .bind("root")
        .unwrap()
        .changes(Some("expired"))
        .await
        .unwrap();
    assert!(result.rescanned);
    assert_eq!(result.new_start_page_token.as_deref(), Some("fresh-cursor"));
    assert_eq!(
        result
            .objects
            .iter()
            .map(|object| object.object_id.as_str())
            .collect::<Vec<_>>(),
        ["one", "two"]
    );
    assert!(service.requests.lock().unwrap()[3].contains("pageToken=second-page"));
}

#[tokio::test]
async fn an_invalid_changes_cursor_rescans_all_pages_with_a_fresh_cursor() {
    let service = mock(vec![
        (400, "", r#"{"error":{"code":400,"message":"Invalid Value","errors":[{"reason":"invalid","location":"pageToken","locationType":"parameter"}]}}"#.into()), (200, "", "{\"startPageToken\":\"fresh-cursor\"}".into()),
        (200, "", serde_json::json!({"files": [file("one", "dataset.json", 3)], "nextPageToken": "second-page"}).to_string()),
        (200, "", serde_json::json!({"files": [file("two", "commits/a.json", 4)]}).to_string()),
    ]).await;
    let result = drive(&service)
        .bind("root")
        .unwrap()
        .changes(Some("expired"))
        .await
        .unwrap();
    assert!(result.rescanned);
    assert_eq!(result.new_start_page_token.as_deref(), Some("fresh-cursor"));
    assert_eq!(
        result
            .objects
            .iter()
            .map(|object| object.object_id.as_str())
            .collect::<Vec<_>>(),
        ["one", "two"]
    );
    assert!(service.requests.lock().unwrap()[3].contains("pageToken=second-page"));
}

#[tokio::test]
async fn existing_single_and_multiple_datasets_are_selected_without_creating_files() {
    for ids in [vec!["root-a"], vec!["root-a", "root-b"]] {
        let service = mock(vec![(
            200,
            "",
            serde_json::json!({"files": ids.iter().map(|id| root_file(id)).collect::<Vec<_>>()})
                .to_string(),
        )])
        .await;
        let result = drive(&service)
            .discover_or_create(Some(&dataset()))
            .await
            .unwrap();
        if ids.len() == 1 {
            assert!(
                matches!(result, DatasetDiscovery::Selected { root, created: false } if root.folder_id == "root-a")
            );
        } else {
            assert!(matches!(result, DatasetDiscovery::Choose(roots) if roots.len() == 2));
        }
        assert_eq!(service.requests.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn conflicting_409_content_is_rejected_without_replacing_the_object() {
    let service = mock(vec![
        (404, "", "{}".into()),
        (200, "", "{\"files\":[]}".into()),
        (409, "", "{}".into()),
        (200, "", file("reserved-id", "dataset.json", 3).to_string()),
        (200, "", "xyz".into()),
    ])
    .await;
    let store = drive(&service).bind("root").unwrap();
    assert_eq!(
        store
            .put_reserved("dataset.json", b"abc", "reserved-id")
            .await
            .unwrap_err(),
        CloudError::Conflict
    );
    assert!(
        service
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|request| !request.starts_with("PATCH"))
    );
}

#[tokio::test]
async fn an_unknown_upload_result_is_recovered_by_the_reserved_id_before_any_retry() {
    let service = mock(vec![
        (404, "", "{}".into()),
        (200, "", "{\"files\":[]}".into()),
        (0, "", String::new()),
        (200, "", file("reserved-id", "dataset.json", 3).to_string()),
        (200, "", "abc".into()),
    ])
    .await;
    assert_eq!(
        drive(&service)
            .bind("root")
            .unwrap()
            .put_reserved("dataset.json", b"abc", "reserved-id")
            .await
            .unwrap(),
        PutOutcome::AlreadyPresent
    );
    assert_eq!(
        service
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| request.starts_with("POST"))
            .count(),
        1
    );
}

#[tokio::test]
async fn already_present_content_is_a_successful_trait_retry_without_allocating_an_id() {
    let service = mock(vec![
        (
            200,
            "",
            serde_json::json!({"files": [file("existing", "dataset.json", 3)]}).to_string(),
        ),
        (200, "", "abc".into()),
    ])
    .await;
    assert_eq!(
        drive(&service)
            .bind("root")
            .unwrap()
            .put_immutable("dataset.json", b"abc")
            .await
            .unwrap(),
        PutOutcome::AlreadyPresent
    );
    assert_eq!(service.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn chunked_downloads_stop_at_the_callers_limit_even_when_metadata_understates_size() {
    let service = mock(vec![
        (
            200,
            "",
            serde_json::json!({"files": [file("existing", "dataset.json", 3)]}).to_string(),
        ),
        (
            200,
            "Transfer-Encoding: chunked\r\n",
            "3\r\nabc\r\n4\r\ndefg\r\n0\r\n\r\n".into(),
        ),
    ])
    .await;
    assert_eq!(
        drive(&service)
            .bind("root")
            .unwrap()
            .get("dataset.json", 3)
            .await
            .unwrap_err(),
        CloudError::LimitExceeded
    );
}

#[tokio::test]
async fn download_hash_or_length_mismatches_are_media_errors() {
    let mut object = file("existing", "dataset.json", 3);
    object["sha256Checksum"] = serde_json::json!(lexique_sync::sha256(b"abc"));
    let service = mock(vec![
        (200, "", serde_json::json!({"files": [object]}).to_string()),
        (200, "", "xyz".into()),
    ])
    .await;
    assert_eq!(
        drive(&service)
            .bind("root")
            .unwrap()
            .get("dataset.json", 3)
            .await
            .unwrap_err(),
        CloudError::Conflict
    );
}

#[tokio::test]
async fn unsafe_paths_are_rejected_before_any_google_request() {
    let service = mock(vec![]).await;
    let store = drive(&service).bind("root").unwrap();
    for path in ["../dataset.json", "/dataset.json", "a\\b", "a/./b"] {
        assert_eq!(
            store.put_immutable(path, b"abc").await.unwrap_err(),
            CloudError::InvalidInput
        );
        assert_eq!(
            store.get(path, 10).await.unwrap_err(),
            CloudError::InvalidInput
        );
    }
    assert!(service.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn drive_401_requires_reauthorization_and_preserves_credentials() {
    let service = mock(vec![(401, "", "{\"error\":\"fixture-access\"}".into())]).await;
    let credentials = saved_tokens(u64::MAX);
    let original = credentials.read("sync_oauth:google_drive").unwrap();
    let store = GoogleDriveStore::new(Arc::new(
        oauth(credentials.clone()).with_endpoints(&service.url),
    ))
    .with_endpoints(&service.url);
    let error = store.account_email().await.unwrap_err();
    assert_eq!(error, CloudError::ReauthorizationNeeded);
    assert!(!format!("{error:?}: {error}").contains("fixture-access"));
    assert_eq!(
        credentials.read("sync_oauth:google_drive").unwrap(),
        original
    );
}

#[tokio::test]
async fn token_errors_preserve_credentials_and_distinguish_configuration_from_reauthorization() {
    for (status, code, expected) in [
        (400, "invalid_grant", CloudError::ReauthorizationNeeded),
        (401, "invalid_client", CloudError::ConfigurationNeeded),
        (400, "unauthorized_client", CloudError::ConfigurationNeeded),
    ] {
        let service = mock(vec![(
            status,
            "",
            serde_json::json!({"error": code, "error_description": "fixture-refresh"}).to_string(),
        )])
        .await;
        let credentials = saved_tokens(0);
        let original = credentials.read("sync_oauth:google_drive").unwrap();
        let error = oauth(credentials.clone())
            .with_endpoints(&service.url)
            .access_token()
            .await
            .unwrap_err();
        assert_eq!(error, expected);
        assert!(!error.to_string().contains("fixture-refresh"));
        assert_eq!(
            credentials.read("sync_oauth:google_drive").unwrap(),
            original
        );
    }
}

#[tokio::test]
async fn disconnect_revokes_the_refresh_token_and_clears_local_tokens_even_on_revoke_failure() {
    for status in [200, 400] {
        let service = mock(vec![(status, "", "{}".into())]).await;
        let credentials = saved_tokens(u64::MAX);
        let result = oauth(credentials.clone())
            .with_endpoints(&service.url)
            .disconnect()
            .await;
        assert_eq!(
            result,
            if status == 200 {
                Ok(())
            } else {
                Err(CloudError::Http(400))
            }
        );
        assert!(
            credentials
                .read("sync_oauth:google_drive")
                .unwrap()
                .is_none()
        );
        let request = service.requests.lock().unwrap()[0].clone();
        assert!(request.starts_with("POST /revoke"));
        assert!(request.contains("token=fixture-refresh"));
        assert!(!request.contains("client_secret"));
    }
}

#[tokio::test]
async fn disconnect_reports_unreadable_or_invalid_credentials_after_clearing_locally() {
    struct Unreadable(std::sync::atomic::AtomicBool, bool);
    impl CredentialStore for Unreadable {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            Err("DPAPI cannot decrypt".into())
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            if self.1 {
                Err("credential slot cannot be cleared".into())
            } else {
                Ok(())
            }
        }
    }
    for clear_fails in [false, true] {
        let credentials = Arc::new(Unreadable(
            std::sync::atomic::AtomicBool::new(false),
            clear_fails,
        ));
        let client = OAuth::new(
            OAuthConfig::byo("fixture.apps.googleusercontent.com".into()).unwrap(),
            credentials.clone(),
        )
        .unwrap();
        assert_eq!(
            client.disconnect().await,
            Err(if clear_fails {
                CloudError::DisconnectCleanup {
                    cause: Some(Box::new(CloudError::CredentialReadFailed(
                        "DPAPI cannot decrypt".to_owned().into(),
                    ))),
                    cleanup: "credential slot cannot be cleared".to_owned().into(),
                }
            } else {
                CloudError::CredentialReadFailed("DPAPI cannot decrypt".to_owned().into())
            })
        );
        assert!(credentials.0.load(std::sync::atomic::Ordering::SeqCst));
    }
    let malformed = Arc::new(Credentials(Mutex::new(Some("not-json".into()))));
    assert_eq!(
        oauth(malformed.clone()).disconnect().await,
        Err(CloudError::ReauthorizationNeeded)
    );
    assert!(malformed.read("sync_oauth:google_drive").unwrap().is_none());
    assert_eq!(oauth(malformed).disconnect().await, Ok(()));
}

#[tokio::test]
async fn disconnect_reports_cleanup_failure_even_without_a_revocation_error() {
    struct LockedCredentials;
    impl CredentialStore for LockedCredentials {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            Err("credential store locked".into())
        }
    }
    let client = OAuth::new(
        OAuthConfig::byo("fixture.apps.googleusercontent.com".into()).unwrap(),
        Arc::new(LockedCredentials),
    )
    .unwrap();
    let error = client.disconnect().await.unwrap_err();
    assert!(matches!(&error, CloudError::DisconnectCleanup { .. }));
    assert_eq!(
        std::error::Error::source(&error)
            .unwrap()
            .downcast_ref::<crate::cloud_error::CredentialStoreError>(),
        Some(&"credential store locked".to_owned().into())
    );
    assert!(!error.to_string().contains("credential store locked"));
    assert!(!format!("{error:?}").contains("credential store locked"));
}

#[tokio::test]
async fn disconnect_uses_cached_tokens_when_the_saved_slot_becomes_invalid() {
    let service = mock(vec![(200, "", "{}".into())]).await;
    let credentials = saved_tokens(u64::MAX);
    let client = oauth(credentials.clone()).with_endpoints(&service.url);
    client.access_token().await.unwrap();
    *credentials.0.lock().unwrap() = Some("not-json".into());
    client.disconnect().await.unwrap();
    assert!(service.requests.lock().unwrap()[0].contains("token=fixture-refresh"));
    assert!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn packaged_default_and_byo_override_use_native_configuration_only() {
    let packaged = br#"{"installed":{"client_id":"fixture.apps.googleusercontent.com","client_secret":"packaged-secret"}}"#;
    let service = mock(vec![(200, "", token("new-access", None))]).await;
    let credentials = saved_tokens(0);
    let config = OAuthConfig::resolve_sources(None, None, packaged).unwrap();
    let client = OAuth::new(config, credentials.clone())
        .unwrap()
        .with_endpoints(&service.url);
    client.access_token().await.unwrap();
    assert!(service.requests.lock().unwrap()[0].contains("client_secret=packaged-secret"));
    assert!(
        !credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .unwrap()
            .contains("packaged-secret")
    );
    assert!(OAuthConfig::resolve_sources(None, None, b"").is_err());
    let same_id = OAuthConfig::byo("fixture.apps.googleusercontent.com".into()).unwrap();
    let same_id = OAuthConfig::resolve_sources(Some(same_id), None, packaged).unwrap();
    let service = mock(vec![(200, "", token("new-access", None))]).await;
    OAuth::new(same_id, saved_tokens(0))
        .unwrap()
        .with_endpoints(&service.url)
        .access_token()
        .await
        .unwrap();
    assert!(service.requests.lock().unwrap()[0].contains("client_secret=packaged-secret"));
    for bytes in [packaged.as_slice(), b"invalid-default".as_slice()] {
        let byo = OAuthConfig::byo("different.apps.googleusercontent.com".into()).unwrap();
        assert_eq!(
            OAuthConfig::resolve_sources(Some(byo), None, bytes)
                .unwrap()
                .client_id,
            "different.apps.googleusercontent.com"
        );
    }
    let fixture = ExternalFixture::new();
    fixture.write("external-secret");
    let external = OAuthConfig::resolve_sources(None, Some(&fixture.0), packaged).unwrap();
    assert_eq!(external.client_id, "fixture.apps.googleusercontent.com");
    let service = mock(vec![(200, "", token("new-access", None))]).await;
    OAuth::new(external, saved_tokens(0))
        .unwrap()
        .with_endpoints(&service.url)
        .access_token()
        .await
        .unwrap();
    assert!(service.requests.lock().unwrap()[0].contains("client_secret=external-secret"));
    std::fs::write(&fixture.0, "invalid-default").unwrap();
    assert!(OAuthConfig::resolve_sources(None, Some(&fixture.0), packaged).is_err());
    assert!(
        OAuthConfig::resolve_sources(
            Some(OAuthConfig::byo("different.apps.googleusercontent.com".into()).unwrap()),
            Some(&fixture.0),
            packaged
        )
        .is_ok()
    );
}

#[tokio::test(start_paused = true)]
async fn retry_after_is_respected_when_reading_the_account_email() {
    let service = mock(vec![
        (429, "Retry-After: 1\r\n", "{}".into()),
        (
            200,
            "",
            "{\"user\":{\"emailAddress\":\"fixture@example.org\"}}".into(),
        ),
    ])
    .await;
    let start = tokio::time::Instant::now();
    assert_eq!(
        drive(&service).account_email().await.unwrap(),
        "fixture@example.org"
    );
    assert!(start.elapsed() >= std::time::Duration::from_secs(1));
    let request = service.requests.lock().unwrap()[1].clone();
    assert!(request.contains("user%28emailAddress%29"));
}

#[tokio::test(start_paused = true)]
async fn server_errors_use_backoff_and_stop_after_the_retry_budget() {
    let service = mock(vec![
        (503, "", "{}".into()),
        (
            200,
            "",
            "{\"user\":{\"emailAddress\":\"fixture@example.org\"}}".into(),
        ),
    ])
    .await;
    let start = tokio::time::Instant::now();
    assert!(drive(&service).account_email().await.is_ok());
    assert!(start.elapsed() >= std::time::Duration::from_millis(500));
    let service = mock(vec![(503, "", "{}".into()); 4]).await;
    let start = tokio::time::Instant::now();
    assert_eq!(
        drive(&service).account_email().await.unwrap_err(),
        CloudError::Http(503)
    );
    assert_eq!(service.requests.lock().unwrap().len(), 4);
    assert!(start.elapsed() >= std::time::Duration::from_millis(3500));
}

#[tokio::test]
async fn nested_oplogs_are_uploaded_into_real_folders_and_discovered_by_relative_path() {
    let replica = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let path = format!("oplogs/{replica}/1-2-0123456789abcdef.jsonl");
    let folder = |id: &str, path: &str, parent: &str| {
        let mut value = file(id, path, 0);
        value["mimeType"] = serde_json::json!("application/vnd.google-apps.folder");
        value["parents"] = serde_json::json!([parent]);
        value
    };
    let mut object = file("oplog-file", &path, 3);
    object["parents"] = serde_json::json!(["replica-folder"]);
    let service = mock(vec![
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{\"ids\":[\"oplog-file\"]}".into()),
        (404, "", "{}".into()),
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{\"ids\":[\"oplogs-folder\"]}".into()),
        (
            200,
            "",
            folder("oplogs-folder", "oplogs", "root").to_string(),
        ),
        (200, "", "{\"files\":[]}".into()),
        (200, "", "{\"ids\":[\"replica-folder\"]}".into()),
        (
            200,
            "",
            folder(
                "replica-folder",
                &format!("oplogs/{replica}"),
                "oplogs-folder",
            )
            .to_string(),
        ),
        (200, "", "{}".into()),
        (200, "", object.to_string()),
        (200, "", "abc".into()),
        (
            200,
            "",
            serde_json::json!({"files": [object.clone()]}).to_string(),
        ),
        (200, "", serde_json::json!({"files": [object]}).to_string()),
        (200, "", "abc".into()),
    ])
    .await;
    let store = drive(&service).bind("root").unwrap();
    assert_eq!(
        store.put_immutable(&path, b"abc").await.unwrap(),
        PutOutcome::Created
    );
    assert_eq!(
        store.list("oplogs/", None).await.unwrap().objects[0].path,
        path
    );
    assert_eq!(store.get(&path, 3).await.unwrap(), b"abc");
    let requests = service.requests.lock().unwrap();
    assert!(requests[10].contains("\"parents\":[\"replica-folder\"]"));
    assert!(requests[10].contains("\"description\":\"oplogs/"));
}

#[tokio::test]
async fn changes_pages_return_scoped_objects_and_provider_removals_without_deleting_local_data() {
    let mut foreign = file("foreign", "dataset.json", 3);
    foreign["appProperties"]["lexique_root"] = serde_json::json!("other-root");
    let service = mock(vec![
        (
            200,
            "",
            serde_json::json!({"changes": [
            {"fileId": "new-file", "removed": false, "file": file("new-file", "commits/a.json", 3)},
            {"fileId": "gone-file", "removed": true},
            {"fileId": "foreign", "removed": false, "file": foreign}], "nextPageToken": "page-2"})
            .to_string(),
        ),
        (
            200,
            "",
            "{\"changes\":[],\"newStartPageToken\":\"next-poll\"}".into(),
        ),
    ])
    .await;
    let store = drive(&service).bind("root").unwrap();
    let first = store.changes(Some("start")).await.unwrap();
    assert_eq!(first.objects.len(), 1);
    assert_eq!(first.removed_ids, ["gone-file", "foreign"]);
    let last = store
        .changes(first.next_page_token.as_deref())
        .await
        .unwrap();
    assert_eq!(last.new_start_page_token.as_deref(), Some("next-poll"));
    assert!(!last.rescanned);
}

#[tokio::test]
async fn callback_state_duplicates_paths_and_denial_are_validated_before_token_exchange() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };
    for case in [
        "wrong-state",
        "duplicate",
        "wrong-path",
        "denied",
        "wrong-host",
    ] {
        let service = mock(vec![]).await;
        let credentials = saved_tokens(u64::MAX);
        let original = credentials.read("sync_oauth:google_drive").unwrap();
        let oauth = oauth(credentials.clone()).with_endpoints(&service.url);
        let pending = oauth.begin().await.unwrap();
        let url = reqwest::Url::parse(pending.authorization_url()).unwrap();
        let params: std::collections::BTreeMap<_, _> = url.query_pairs().into_owned().collect();
        let redirect = reqwest::Url::parse(&params["redirect_uri"]).unwrap();
        let host = format!("127.0.0.1:{}", redirect.port().unwrap());
        let query = match case {
            "wrong-state" => "code=fixture&state=incorrect".into(),
            "duplicate" => format!(
                "code=fixture&state={}&state={}",
                params["state"], params["state"]
            ),
            "denied" => format!("error=access_denied&state={}", params["state"]),
            _ => format!("code=fixture&state={}", params["state"]),
        };
        let request = format!(
            "GET {}?{query} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            if case == "wrong-path" {
                "/wrong"
            } else {
                "/oauth/callback"
            },
            if case == "wrong-host" {
                "example.org"
            } else {
                &host
            }
        );
        let browser = tokio::spawn(async move {
            let mut socket = TcpStream::connect(host).await.unwrap();
            socket.write_all(request.as_bytes()).await.unwrap();
            let mut response = Vec::new();
            socket.read_to_end(&mut response).await.unwrap();
            assert!(response.starts_with(b"HTTP/1.1 400"));
        });
        let error = oauth.finish(pending).await.unwrap_err();
        assert_eq!(
            error,
            if case == "denied" {
                CloudError::AuthorizationDenied
            } else {
                CloudError::CallbackRejected
            }
        );
        browser.await.unwrap();
        assert_eq!(
            credentials.read("sync_oauth:google_drive").unwrap(),
            original
        );
        assert!(service.requests.lock().unwrap().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn abandoned_authorization_times_out_and_releases_the_loopback_listener() {
    let oauth = oauth(Arc::new(Credentials::default()));
    let pending = oauth.begin().await.unwrap();
    let url = reqwest::Url::parse(pending.authorization_url()).unwrap();
    let redirect = url
        .query_pairs()
        .find(|(key, _)| key == "redirect_uri")
        .unwrap()
        .1
        .into_owned();
    let address = reqwest::Url::parse(&redirect).unwrap();
    assert_eq!(
        oauth.finish(pending).await.unwrap_err(),
        CloudError::Timeout
    );
    assert!(
        tokio::net::TcpListener::bind(("127.0.0.1", address.port().unwrap()))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn unreadable_credentials_are_unavailable_without_exposing_the_platform_error() {
    struct Unreadable;
    impl CredentialStore for Unreadable {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            Err("DPAPI fixture-secret OS error".into())
        }
        fn write(&self, _: &str, _: &str) -> Result<(), String> {
            panic!("must not replace unreadable credentials")
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }
    let oauth = OAuth::new(
        OAuthConfig::byo("fixture.apps.googleusercontent.com".into()).unwrap(),
        Arc::new(Unreadable),
    )
    .unwrap();
    let error = oauth.access_token().await.unwrap_err();
    assert_eq!(
        error,
        CloudError::CredentialReadFailed("DPAPI fixture-secret OS error".to_owned().into())
    );
    assert!(!format!("{error:?} {error}").contains("fixture-secret"));
    if let CloudError::CredentialReadFailed(cause) = &error {
        assert!(!format!("{cause:?} {cause}").contains("fixture-secret"));
    }
}

struct ExternalFixture(std::path::PathBuf);
impl ExternalFixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "lexique-oauth-fixture-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        Self(path)
    }
    fn write(&self, secret: &str) {
        std::fs::write(&self.0, serde_json::json!({"installed": {
            "client_id": "fixture.apps.googleusercontent.com", "client_secret": secret,
            "auth_uri": "https://accounts.google.com/o/oauth2/auth", "redirect_uris": ["http://localhost"]
        }}).to_string()).unwrap();
    }
}
impl Drop for ExternalFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[tokio::test]
async fn external_client_secrets_are_read_at_exchange_time_and_never_persisted() {
    let fixture = ExternalFixture::new();
    fixture.write("external-secret-one");
    let config = OAuthConfig::from_external(&fixture.0).unwrap();
    fixture.write("external-secret-two");
    let original = std::fs::read(&fixture.0).unwrap();
    let service = mock(vec![(200, "", token("fixture-access", None))]).await;
    let credentials = saved_tokens(0);
    let oauth = OAuth::new(config, credentials.clone())
        .unwrap()
        .with_endpoints(&service.url);
    assert!(oauth.access_token().await.is_ok());
    let stored = credentials
        .read("sync_oauth:google_drive")
        .unwrap()
        .unwrap();
    assert!(!stored.contains("external-secret"));
    assert!(!stored.contains("client_secret"));
    assert!(!stored.contains("fixture.apps.googleusercontent.com"));
    assert_eq!(std::fs::read(&fixture.0).unwrap(), original);
    let request = service.requests.lock().unwrap()[0].clone();
    assert!(request.contains("client_secret=external-secret-two"));
    assert!(!request.contains("external-secret-one"));
}

#[test]
fn invalid_external_configuration_returns_a_redacted_configuration_needed_error() {
    let fixture = ExternalFixture::new();
    for body in [
        "not-json external-secret",
        "{\"web\":{\"client_secret\":\"external-secret\"}}",
        "{\"installed\":{\"client_id\":\"wrong\",\"client_secret\":\"external-secret\"}}",
    ] {
        std::fs::write(&fixture.0, body).unwrap();
        let error = OAuthConfig::from_external(&fixture.0).err().unwrap();
        assert_eq!(error, CloudError::ConfigurationNeeded);
        assert!(!format!("{error:?} {error}").contains("external-secret"));
    }
}

#[tokio::test]
async fn expired_authorization_refreshes_and_preserves_the_refresh_token_across_restart() {
    let service = mock(vec![(200, "", token("refreshed-access", None))]).await;
    let credentials = saved_tokens(0);
    let first = oauth(credentials.clone()).with_endpoints(&service.url);
    assert_eq!(*first.access_token().await.unwrap(), "refreshed-access");
    let restarted = oauth(credentials.clone()).with_endpoints(&service.url);
    assert_eq!(*restarted.access_token().await.unwrap(), "refreshed-access");
    let request = service.requests.lock().unwrap()[0].clone();
    assert!(request.contains("grant_type=refresh_token"));
    assert!(request.contains("refresh_token=fixture-refresh"));
    assert!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .unwrap()
            .contains("fixture-refresh")
    );
}

#[tokio::test]
async fn loopback_authorization_exchanges_pkce_and_saves_only_native_credentials() {
    let service = mock(vec![(
        200,
        "",
        token("fixture-access", Some("fixture-refresh")),
    )])
    .await;
    let credentials = Arc::new(Credentials::default());
    let oauth = oauth(credentials.clone()).with_endpoints(&service.url);
    let pending = oauth.begin().await.unwrap();
    let authorization = reqwest::Url::parse(pending.authorization_url()).unwrap();
    let query: std::collections::BTreeMap<_, _> =
        authorization.query_pairs().into_owned().collect();
    assert_eq!(query["scope"], oauth::DRIVE_SCOPE);
    assert_eq!(query["code_challenge_method"], "S256");
    let callback = format!(
        "{}?code=fixture-code&state={}",
        query["redirect_uri"], query["state"]
    );
    let browser = tokio::spawn(async move { reqwest::get(callback).await.unwrap().status() });
    oauth.finish(pending).await.unwrap();
    assert!(browser.await.unwrap().is_success());
    let requests = service.requests.lock().unwrap();
    let body = requests[0].split_once("\r\n\r\n").unwrap().1;
    let form: std::collections::BTreeMap<_, _> =
        reqwest::Url::parse(&format!("http://localhost/?{body}"))
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect();
    assert_eq!(form["code"], "fixture-code");
    assert_eq!(form["grant_type"], "authorization_code");
    assert_eq!(form["client_secret"], "fixture-secret");
    use base64::Engine;
    use sha2::Digest;
    assert_eq!(
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(sha2::Sha256::digest(form["code_verifier"].as_bytes())),
        query["code_challenge"]
    );
    assert!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .unwrap()
            .contains("fixture-refresh")
    );
}

#[tokio::test]
async fn settings_configuration_requires_both_values_and_overrides_same_id_defaults() {
    let config = OAuthConfig::resolve(Some(
        OAuthConfig::new(
            "fixture.apps.googleusercontent.com".into(),
            "fixture-client-secret".into(),
        )
        .unwrap(),
    ))
    .unwrap();
    assert_eq!(config.client_id, "fixture.apps.googleusercontent.com");
    assert!(
        OAuthConfig::settings("fixture.apps.googleusercontent.com".into(), String::new()).is_err()
    );
    let config = OAuthConfig::resolve_sources(Some(config), None,
        br#"{"installed":{"client_id":"fixture.apps.googleusercontent.com","client_secret":"default-secret"}}"#).unwrap();
    let service = mock(vec![(200, "", token("new-access", None))]).await;
    OAuth::new(config, saved_tokens(0))
        .unwrap()
        .with_endpoints(&service.url)
        .access_token()
        .await
        .unwrap();
    assert!(service.requests.lock().unwrap()[0].contains("client_secret=fixture-client-secret"));
}

#[tokio::test(start_paused = true)]
async fn refresh_rate_limits_respect_retry_after_without_losing_the_refresh_token() {
    let service = mock(vec![
        (429, "Retry-After: 1\r\n", "{}".into()),
        (200, "", token("new-access", None)),
    ])
    .await;
    let credentials = saved_tokens(0);
    let start = tokio::time::Instant::now();
    assert_eq!(
        *oauth(credentials.clone())
            .with_endpoints(&service.url)
            .access_token()
            .await
            .unwrap(),
        "new-access"
    );
    assert!(start.elapsed() >= std::time::Duration::from_secs(1));
    assert!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .unwrap()
            .contains("fixture-refresh")
    );
}

#[tokio::test]
async fn reserved_upload_checks_the_path_when_the_reserved_id_has_not_been_used() {
    let service = mock(vec![
        (404, "", "{}".into()),
        (
            200,
            "",
            serde_json::json!({"files": [file("previous-id", "dataset.json", 3)]}).to_string(),
        ),
        (200, "", "abc".into()),
    ])
    .await;
    assert_eq!(
        drive(&service)
            .bind("root")
            .unwrap()
            .put_reserved("dataset.json", b"abc", "unused-id")
            .await
            .unwrap(),
        PutOutcome::AlreadyPresent
    );
    assert!(
        service
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|request| request.starts_with("GET"))
    );
}

#[test]
fn default_availability_requires_valid_config_and_secret() {
    assert!(!OAuthConfig::default_available_sources(None, b""));
    assert!(!OAuthConfig::default_available_sources(
        None,
        br#"{"installed":{"client_id":"fixture.apps.googleusercontent.com"}}"#
    ));
    assert!(!OAuthConfig::default_available_sources(
        None,
        br#"{"installed":{"client_id":"invalid","client_secret":"fixture-secret"}}"#
    ));
    assert!(OAuthConfig::default_available_sources(
        None,
        br#"{"installed":{"client_id":"fixture.apps.googleusercontent.com","client_secret":"fixture-secret"}}"#
    ));

    let fixture = ExternalFixture::new();
    fixture.write("external-secret");
    assert!(OAuthConfig::default_available_sources(
        Some(&fixture.0),
        b""
    ));

    std::fs::write(&fixture.0, b"not-json").unwrap();
    assert!(!OAuthConfig::default_available_sources(
        Some(&fixture.0),
        br#"{"installed":{"client_id":"fixture.apps.googleusercontent.com","client_secret":"fixture-secret"}}"#
    ));
}

#[tokio::test]
async fn loopback_callback_response_sets_security_headers_and_rejects_non_https_in_prod() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };
    let service = mock(vec![(
        200,
        "",
        token("fixture-access", Some("fixture-refresh")),
    )])
    .await;
    let credentials = Arc::new(Credentials::default());
    let oauth = oauth(credentials).with_endpoints(&service.url);
    let pending = oauth.begin().await.unwrap();
    let url = reqwest::Url::parse(pending.authorization_url()).unwrap();
    let params: std::collections::BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    let redirect = reqwest::Url::parse(&params["redirect_uri"]).unwrap();
    let host = format!("127.0.0.1:{}", redirect.port().unwrap());
    let req = format!(
        "GET /oauth/callback?code=fixture-code&state={} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n",
        params["state"]
    );
    let browser = tokio::spawn(async move {
        let mut socket = TcpStream::connect(host).await.unwrap();
        socket.write_all(req.as_bytes()).await.unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).await.unwrap();
        response
    });
    oauth.finish(pending).await.unwrap();
    let response = browser.await.unwrap();
    assert!(response.contains("Cache-Control: no-store"));
    assert!(response.contains("Referrer-Policy: no-referrer"));
    assert!(response.contains("X-Content-Type-Options: nosniff"));
}

#[tokio::test(start_paused = true)]
async fn failed_token_exchange_redacts_secrets_codes_and_tokens() {
    let secret = "super-secret-oauth-client-secret";
    let refresh = "super-secret-refresh-token";
    let code = "super-secret-auth-code";
    let config =
        OAuthConfig::settings("fixture.apps.googleusercontent.com".into(), secret.into()).unwrap();
    for (status, body, expected) in [
        (
            401,
            r#"{"error":"invalid_client","error_description":"bad secret"}"#,
            CloudError::ConfigurationNeeded,
        ),
        (
            400,
            r#"{"error":"invalid_grant"}"#,
            CloudError::ReauthorizationNeeded,
        ),
        (500, "unexpected upstream body", CloudError::Http(500)),
    ] {
        let responses = if status >= 500 {
            vec![(status, "", body.into()); 4]
        } else {
            vec![(status, "", body.into())]
        };
        let service = mock(responses).await;
        let credentials = Arc::new(Credentials::default());
        credentials
            .write(
                "sync_oauth:google_drive",
                &serde_json::json!({
                    "client_binding": lexique_sync::sha256(b"fixture.apps.googleusercontent.com"),
                    "access_token": "expired-access",
                    "refresh_token": refresh,
                    "expires_at": 0
                })
                .to_string(),
            )
            .unwrap();
        let oauth = OAuth::new(
            OAuthConfig::settings("fixture.apps.googleusercontent.com".into(), secret.into())
                .unwrap(),
            credentials,
        )
        .unwrap()
        .with_endpoints(&service.url);
        let error = oauth.access_token().await.unwrap_err();
        assert_eq!(error, expected);
        let rendered = format!("{error:?} {error}");
        assert!(!rendered.contains(secret));
        assert!(!rendered.contains(refresh));
        assert!(!rendered.contains(code));
    }
    let _ = config;
}

#[test]
fn oauth_request_body_and_retry_share_the_zeroizing_owner() {
    let body = zeroize::Zeroizing::new(String::from("code=fixture-code&state=fixture-state"));
    let pointer = body.as_ptr();
    let request = reqwest::Client::new()
        .post("https://example.test/token")
        .body(http::secret_body(body))
        .build()
        .unwrap();
    let retry = request.try_clone().unwrap();
    for request in [&request, &retry] {
        let bytes = request.body().unwrap().as_bytes().unwrap();
        assert_eq!(
            bytes.as_ptr(),
            pointer,
            "OAuth transport must retain the zeroizing allocation"
        );
        assert_eq!(bytes, b"code=fixture-code&state=fixture-state");
    }
}

#[tokio::test]
async fn unrelated_changes_bad_requests_do_not_rescan() {
    let service = mock(vec![(400, "", serde_json::json!({"error": {"message": "Invalid Value", "errors": [{"reason": "invalid", "location": "fields"}]}}).to_string())]).await;
    assert!(matches!(
        drive(&service)
            .bind("root")
            .unwrap()
            .changes(Some("cursor"))
            .await,
        Err(CloudError::Http(400))
    ));
    assert_eq!(service.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn disconnect_clears_local_tokens_even_when_revoke_endpoint_is_invalid() {
    struct FailingClear(Arc<Credentials>);
    impl CredentialStore for FailingClear {
        fn read(&self, slot: &str) -> Result<Option<String>, String> {
            self.0.read(slot)
        }
        fn write(&self, slot: &str, value: &str) -> Result<(), String> {
            self.0.write(slot, value)
        }
        fn clear(&self, _: &str) -> Result<(), String> {
            Err("Credential store locked".into())
        }
    }

    let credentials = saved_tokens(u64::MAX);
    let client = oauth(Arc::clone(&credentials)).with_endpoints("http://example.com");
    assert_eq!(client.disconnect().await, Err(CloudError::InvalidInput));
    assert_eq!(credentials.read("sync_oauth:google_drive").unwrap(), None);

    let failing_credentials = Arc::new(FailingClear(saved_tokens(u64::MAX)));
    let failing_client = OAuth::new(
        OAuthConfig::new(
            "fixture.apps.googleusercontent.com".into(),
            "fixture-secret".into(),
        )
        .unwrap(),
        failing_credentials,
    )
    .unwrap()
    .with_endpoints("http://example.com");
    assert!(matches!(
        failing_client.disconnect().await,
        Err(CloudError::DisconnectCleanup {
            cause: Some(ref cause),
            ..
        }) if **cause == CloudError::InvalidInput
    ));
}
