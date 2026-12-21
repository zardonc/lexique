use super::{OAuth, OneDriveStore};
use crate::{google_drive::DriveError, translation_store::CredentialStore};
use lexique_sync::{PutOutcome, RemoteSyncStore};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

const CLIENT: &str = "12345678-1234-1234-1234-123456789abc";

#[derive(Default)]
struct Credentials(Mutex<BTreeMap<String, String>>);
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

fn authorized() -> Arc<Credentials> {
    let credentials = Arc::new(Credentials::default());
    credentials.write("sync_oauth:onedrive", &serde_json::json!({
        "client_binding": lexique_sync::sha256(CLIENT.as_bytes()),
        "access_token": "fixture-access", "refresh_token": "fixture-refresh", "expires_at": 4102444800_u64
    }).to_string()).unwrap();
    credentials
}

#[derive(Default)]
pub(crate) struct GraphFaults {
    pub fail_large: bool,
    pub corrupt_large: bool,
    pub chunks: Vec<(usize, usize, usize)>,
    pub delete_status: Option<u16>,
    pub deleted: Vec<String>,
    pub lose_delete_response: bool,
}
pub(crate) struct GraphFixture {
    url: String,
    pub violations: Arc<Mutex<Vec<String>>>,
    pub faults: Arc<Mutex<GraphFaults>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for GraphFixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl GraphFixture {
    pub(crate) async fn start() -> Self {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let base = url.clone();
        let violations = Arc::new(Mutex::new(Vec::new()));
        let errors = violations.clone();
        let faults = Arc::new(Mutex::new(GraphFaults::default()));
        let fault_state = faults.clone();
        let task = tokio::spawn(async move {
            let mut files = BTreeMap::<String, Vec<u8>>::new();
            let mut folders = BTreeMap::from([("root".to_string(), String::new())]);
            let mut sessions = BTreeMap::<String, (String, Vec<u8>)>::new();
            let mut lose_upload_response = true;
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                let (header_end, body_len) = loop {
                    let mut chunk = [0; 8192];
                    let count = socket.read(&mut chunk).await.unwrap();
                    assert!(count > 0, "Incomplete OneDrive loopback request");
                    bytes.extend_from_slice(&chunk[..count]);
                    if let Some(end) = bytes.windows(4).position(|p| p == b"\r\n\r\n") {
                        let header = String::from_utf8_lossy(&bytes[..end]);
                        let length = header
                            .lines()
                            .find_map(|line| {
                                let (key, value) = line.split_once(':')?;
                                key.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if bytes.len() >= end + 4 + length {
                            break (end, length);
                        }
                    }
                };
                let header = String::from_utf8_lossy(&bytes[..header_end]).to_string();
                let mut first = header.lines().next().unwrap().split_whitespace();
                let method = first.next().unwrap();
                let target =
                    reqwest::Url::parse(&format!("http://mock{}", first.next().unwrap())).unwrap();
                let path = target.path();
                let data = &bytes[header_end + 4..header_end + 4 + body_len];
                let graph = path.starts_with("/v1.0/");
                if graph
                    != header
                        .to_ascii_lowercase()
                        .contains("authorization: bearer fixture-access")
                {
                    errors
                        .lock()
                        .unwrap()
                        .push(format!("Unexpected authorization on {path}"));
                }
                let mut status = 200;
                let mut retry_after = "";
                let mut body = Vec::new();
                let item = |name: &str, path: &str, content: &[u8]| {
                    let mut download = reqwest::Url::parse(&format!("{base}/download")).unwrap();
                    download.query_pairs_mut().append_pair("path", path);
                    serde_json::json!({"id": format!("file-{}", wire_id(path)), "name": name, "size": content.len(), "file": {}, "@microsoft.graph.downloadUrl": download})
                };
                if path == "/v1.0/me/drive/special/approot" {
                    body = serde_json::json!({"id":"root","name":"Apps","folder":{},"parentReference":{"driveId":"drive-personal"}}).to_string().into_bytes();
                } else if path == "/download" {
                    let key = target
                        .query_pairs()
                        .find(|(key, _)| key == "path")
                        .unwrap()
                        .1;
                    body = files.get(key.as_ref()).unwrap().clone();
                } else if let Some(session) = path.strip_prefix("/upload/") {
                    let (key, uploaded) = sessions.get_mut(session).unwrap();
                    if method == "GET" {
                        body = serde_json::json!({"expirationDateTime":"2100-01-01T00:00:00Z", "nextExpectedRanges":[format!("{}-", uploaded.len())]}).to_string().into_bytes();
                    } else if files.contains_key(key.as_str()) {
                        status = 409;
                    } else {
                        let range = header
                            .lines()
                            .find_map(|line| {
                                let (key, value) = line.split_once(':')?;
                                key.eq_ignore_ascii_case("content-range")
                                    .then_some(value.trim())
                            })
                            .unwrap();
                        let (span, total) = range
                            .strip_prefix("bytes ")
                            .unwrap()
                            .split_once('/')
                            .unwrap();
                        let (start, end) = span.split_once('-').unwrap();
                        let start: usize = start.parse().unwrap();
                        let end: usize = end.parse().unwrap();
                        let total: usize = total.parse().unwrap();
                        let fail = {
                            let mut state = fault_state.lock().unwrap();
                            state.chunks.push((start, data.len(), total));
                            state.fail_large && total > 4_194_304 && start > 0
                        };
                        if fail {
                            status = 503;
                            retry_after = "Retry-After: 0\r\n";
                        } else if start != uploaded.len() {
                            status = 416;
                        } else {
                            assert_eq!(end + 1 - start, data.len());
                            if end + 1 < total && data.len() % 327_680 != 0 {
                                errors.lock().unwrap().push("Unaligned fragment".into());
                            }
                            uploaded.extend_from_slice(data);
                            if uploaded.len() == total {
                                let mut actual = uploaded.clone();
                                if total > 4_194_304 && fault_state.lock().unwrap().corrupt_large {
                                    actual[0] ^= 1;
                                }
                                files.insert(key.clone(), actual);
                                status = 201;
                                if lose_upload_response {
                                    lose_upload_response = false;
                                    continue;
                                }
                            } else {
                                status = 202;
                                body = serde_json::json!({"expirationDateTime":"2100-01-01T00:00:00Z", "nextExpectedRanges":[format!("{}-", uploaded.len())]}).to_string().into_bytes();
                            }
                        }
                    }
                    if body.is_empty() {
                        body = b"{}".to_vec();
                    }
                } else if let Some(rest) = path.strip_prefix("/v1.0/me/drive/items/") {
                    if method == "DELETE" {
                        let key = files
                            .keys()
                            .find(|key| format!("file-{}", wire_id(key)) == rest)
                            .cloned();
                        let mut faults = fault_state.lock().unwrap();
                        if let Some(code) = faults.delete_status {
                            status = code;
                        } else if let Some(key) = key {
                            files.remove(&key);
                            faults.deleted.push(key);
                            if std::mem::take(&mut faults.lose_delete_response) {
                                drop(faults);
                                drop(socket);
                                continue;
                            }
                            status = 204;
                        } else {
                            status = 404;
                        }
                    } else if let Some(root) = rest.strip_suffix("/delta") {
                        let prefix = folders.get(root).unwrap();
                        let mut entries = Vec::new();
                        for (id, directory) in &folders {
                            if directory.starts_with(prefix) && directory != prefix {
                                let directory = directory.trim_end_matches('/');
                                let (parent_path, name) = directory
                                    .rsplit_once('/')
                                    .map(|(p, n)| (format!("{p}/"), n))
                                    .unwrap_or_else(|| (String::new(), directory));
                                let parent =
                                    folders.iter().find(|(_, p)| **p == parent_path).unwrap().0;
                                entries.push(serde_json::json!({"id":id,"name":name,"folder":{},"parentReference":{"id":parent}}));
                            }
                        }
                        for (key, content) in &files {
                            if key.starts_with(prefix) {
                                let (parent_path, name) = key
                                    .rsplit_once('/')
                                    .map(|(p, n)| (format!("{p}/"), n))
                                    .unwrap_or_else(|| (String::new(), key.as_str()));
                                let parent =
                                    folders.iter().find(|(_, p)| **p == parent_path).unwrap().0;
                                let mut value = item(name, key, content);
                                value["parentReference"] = serde_json::json!({"id":parent});
                                entries.push(value);
                            }
                        }
                        body = serde_json::json!({"value":entries,"@odata.deltaLink":format!("{base}/v1.0/me/drive/items/{root}/delta?token=current")}).to_string().into_bytes();
                    } else if let Some(parent) = rest.strip_suffix("/children") {
                        let prefix = folders.get(parent).unwrap().clone();
                        if method == "POST" {
                            let value: serde_json::Value = serde_json::from_slice(data).unwrap();
                            if value["@microsoft.graph.conflictBehavior"] != "fail" {
                                errors
                                    .lock()
                                    .unwrap()
                                    .push("Folder replacement admitted".into());
                            }
                            let name = value["name"].as_str().unwrap();
                            let directory = format!("{prefix}{name}/");
                            let id = folders
                                .iter()
                                .find(|(_, path)| *path == &directory)
                                .map(|(id, _)| id.clone())
                                .unwrap_or_else(|| format!("dir-{}", wire_id(&directory)));
                            folders.insert(id.clone(), directory);
                            body = serde_json::json!({"id": id, "name": name, "folder": {}})
                                .to_string()
                                .into_bytes();
                        } else {
                            let mut entries = Vec::new();
                            for (id, directory) in &folders {
                                if let Some(child) = directory
                                    .strip_prefix(&prefix)
                                    .and_then(|p| p.strip_suffix('/'))
                                    && !child.is_empty()
                                    && !child.contains('/')
                                {
                                    entries.push(
                                        serde_json::json!({"id": id, "name": child, "folder": {}}),
                                    );
                                }
                            }
                            for (key, content) in &files {
                                if let Some(child) = key.strip_prefix(&prefix)
                                    && !child.contains('/')
                                {
                                    entries.push(item(child, key, content));
                                }
                            }
                            body = serde_json::json!({"value":entries})
                                .to_string()
                                .into_bytes();
                        }
                    } else {
                        let (parent, rest) = rest.split_once(":/").unwrap();
                        let prefix = folders.get(parent).unwrap();
                        if let Some(key) = rest.strip_suffix(":/createUploadSession") {
                            let key = format!("{prefix}{key}");
                            let value: serde_json::Value = serde_json::from_slice(data).unwrap();
                            if value["item"]["@microsoft.graph.conflictBehavior"] != "fail" {
                                errors
                                    .lock()
                                    .unwrap()
                                    .push("Immutable overwrite admitted".into());
                            }
                            if files.contains_key(&key) {
                                status = 409;
                                body = b"{}".to_vec();
                            } else {
                                let session = sessions.len().to_string();
                                sessions.insert(session.clone(), (key, Vec::new()));
                                body = serde_json::json!({"uploadUrl":format!("{base}/upload/{session}"), "expirationDateTime":"2100-01-01T00:00:00Z"}).to_string().into_bytes();
                            }
                        } else {
                            let key = format!("{prefix}{}", rest.strip_suffix(':').unwrap());
                            if let Some(content) = files.get(&key) {
                                body = item(key.rsplit('/').next().unwrap(), &key, content)
                                    .to_string()
                                    .into_bytes();
                            } else if let Some((id, _)) =
                                folders.iter().find(|(_, path)| *path == &format!("{key}/"))
                            {
                                body = serde_json::json!({"id":id,"name":key.rsplit('/').next().unwrap(),"folder":{}}).to_string().into_bytes();
                            } else {
                                status = 404;
                                body = b"{}".to_vec();
                            }
                        }
                    }
                } else {
                    status = 404;
                }
                let header = format!(
                    "HTTP/1.1 {status} Mock\r\n{retry_after}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all(header.as_bytes()).await.unwrap();
                socket.write_all(&body).await.unwrap();
                crate::translation_keyless::test_http::finish_response(&mut socket).await;
            }
        });
        Self {
            url,
            violations,
            faults,
            task,
        }
    }
    pub(crate) fn remote(&self) -> OneDriveStore {
        OneDriveStore::new(Arc::new(OAuth::new(CLIENT.into(), authorized()).unwrap()))
            .with_endpoints(&self.url)
            .bind("root")
            .unwrap()
    }
}
fn wire_id(path: &str) -> String {
    lexique_sync::sha256(path.as_bytes())[..16].to_owned()
}

#[tokio::test]
async fn controlled_gc_delete_preserves_failed_work_and_retries_lost_response_and_404() {
    let fixture = GraphFixture::start().await;
    let remote = fixture.remote();
    let proof = crate::google_drive::tests::gc_fixture();
    let object = proof
        .deletions()
        .unwrap()
        .into_iter()
        .find(|o| o.path().starts_with("commits/"))
        .unwrap();
    let metadata = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/sync/tests/fixtures/dataset.json"
    ));
    let content = lexique_sync::encode_json(&proof.obsolete_commits[0]).unwrap();
    for fault in ["dataset", "content"] {
        let fixture = GraphFixture::start().await;
        let remote = fixture.remote();
        let wrong_metadata = String::from_utf8(metadata.to_vec())
            .unwrap()
            .replace(&proof.dataset_id, &"9".repeat(32));
        let wrong_content = String::from_utf8(content.clone())
            .unwrap()
            .replace("2026-12-01", "2026-12-02");
        remote
            .put_immutable(
                "dataset.json",
                if fault == "dataset" {
                    wrong_metadata.as_bytes()
                } else {
                    metadata
                },
            )
            .await
            .unwrap();
        remote
            .put_immutable(
                object.path(),
                if fault == "content" {
                    wrong_content.as_bytes()
                } else {
                    &content
                },
            )
            .await
            .unwrap();
        assert_eq!(
            remote.delete(&object).await,
            Err(DriveError::Conflict),
            "{fault}"
        );
        assert!(fixture.faults.lock().unwrap().deleted.is_empty());
        assert!(remote.get(object.path(), content.len()).await.is_ok());
    }
    remote
        .put_immutable("dataset.json", metadata)
        .await
        .unwrap();
    remote.put_immutable(object.path(), &content).await.unwrap();
    fixture.faults.lock().unwrap().delete_status = Some(403);
    assert_eq!(remote.delete(&object).await, Err(DriveError::Http(403)));
    assert_eq!(
        remote.get(object.path(), content.len()).await.unwrap(),
        content
    );
    {
        let mut faults = fixture.faults.lock().unwrap();
        faults.delete_status = None;
        faults.lose_delete_response = true;
    }
    let _lost = remote.delete(&object).await;
    assert_eq!(
        remote.delete(&object).await.unwrap(),
        lexique_sync::DeleteOutcome::AlreadyAbsent
    );
    assert_eq!(fixture.faults.lock().unwrap().deleted, vec![object.path()]);
    assert!(fixture.violations.lock().unwrap().is_empty());
}

#[tokio::test]
async fn independent_native_directories_converge_notes_ratings_and_undo_after_upload_response_loss()
{
    use lexique_storage as storage;
    let graph = GraphFixture::start().await;
    let root = std::env::current_dir()
        .unwrap()
        .join("target/issue-288")
        .join(format!("copies-{}", std::process::id()));
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::create_dir_all(root.join("b")).unwrap();
    let mut a = rusqlite::Connection::open(root.join("a/learning.sqlite3")).unwrap();
    let mut b = rusqlite::Connection::open(root.join("b/learning.sqlite3")).unwrap();
    storage::initialize(&a).unwrap();
    storage::initialize(&b).unwrap();
    for db in [&a, &b] {
        db.execute("UPDATE sync_state SET provider='onedrive' WHERE id=1", [])
            .unwrap();
    }
    storage::create_category(&a, "Portable OneDrive").unwrap();
    let note = storage::save_grammar(
        &a,
        &storage::GrammarSaveRequest {
            operation: "onedrive-note-a".into(),
            id: None,
            revision: None,
            title: "Le subjonctif".into(),
            body: "Après bien que".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap()
    .record;
    storage::save_grammar_card(
        &a,
        &storage::GrammarCardRequest {
            operation: "onedrive-card-a".into(),
            id: note.id,
            revision: note.revision,
            question: "Quel mode après bien que ?".into(),
            answer: "Le subjonctif".into(),
        },
        101,
    )
    .unwrap();
    let metadata = storage::sync_dataset_metadata(&a).unwrap();
    let dataset = graph.remote().create_dataset(&metadata).await.unwrap();
    let remote_a = graph.remote().bind(&dataset.folder_id).unwrap();
    let remote_b = graph.remote().bind(&dataset.folder_id).unwrap();
    let roots = graph.remote().discover_datasets().await.unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].dataset_id, metadata.dataset_id);
    let report = storage::connect_sync_dataset(
        &mut a,
        &remote_a,
        storage::FirstConnectChoice::NewDataset,
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(report.status, storage::SyncStatus::UpToDate);
    storage::connect_sync_dataset(
        &mut b,
        &remote_b,
        storage::FirstConnectChoice::Merge,
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(
        storage::learning_categories(&b).unwrap()[0].name,
        "Portable OneDrive"
    );
    let card_b = storage::list_grammar(&b, "", "updated-desc").unwrap()[0]
        .card
        .as_ref()
        .unwrap()
        .id;
    storage::rate_card(
        &mut b,
        &storage::RatingRequest {
            operation: "onedrive-rating-b".into(),
            card_id: card_b,
            expected_revision: 0,
            rating: storage::Rating::Good,
            now: 1_800_000_100,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    storage::create_category(&b, "Return from B").unwrap();
    let (_interrupt, mut cancellation) = tokio::sync::watch::channel(0);
    crate::sync_runtime::native_cycle(&mut b, &remote_b, true, &mut cancellation)
        .await
        .unwrap();
    crate::sync_runtime::native_cycle(&mut a, &remote_a, true, &mut cancellation)
        .await
        .unwrap();
    assert_eq!(storage::learning_categories(&a).unwrap().len(), 2);
    let card_a = storage::list_grammar(&a, "", "updated-desc").unwrap()[0]
        .card
        .as_ref()
        .unwrap()
        .id;
    assert_eq!(
        serde_json::to_value(storage::review_progress(&a, card_a).unwrap()).unwrap(),
        serde_json::to_value(storage::review_progress(&b, card_b).unwrap()).unwrap()
    );
    storage::undo_rating(&mut b, "onedrive-undo-b", "onedrive-rating-b").unwrap();
    crate::sync_runtime::native_cycle(&mut b, &remote_b, true, &mut cancellation)
        .await
        .unwrap();
    crate::sync_runtime::native_cycle(&mut a, &remote_a, true, &mut cancellation)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(storage::review_progress(&a, card_a).unwrap()).unwrap(),
        serde_json::to_value(storage::review_progress(&b, card_b).unwrap()).unwrap()
    );
    assert!(
        storage::review_progress(&a, card_a)
            .unwrap()
            .card
            .last_review_at
            .is_none()
    );
    assert_eq!(
        storage::export_learning_snapshot(&mut a, 100)
            .unwrap()
            .categories,
        storage::export_learning_snapshot(&mut b, 100)
            .unwrap()
            .categories
    );
    assert!(graph.violations.lock().unwrap().is_empty());
    drop(a);
    drop(b);
}

#[tokio::test]
async fn localhost_authorization_exchanges_pkce_and_rejects_wrong_state() {
    for valid in [true, false] {
        let credentials = Arc::new(Credentials::default());
        let service = crate::google_drive::tests::mock(vec![(200, "", r#"{"access_token":"new-access","refresh_token":"new-refresh","expires_in":3600,"token_type":"Bearer","scope":"Files.ReadWrite.AppFolder"}"#.into())]).await;
        let oauth = OAuth::new(CLIENT.into(), credentials.clone())
            .unwrap()
            .with_endpoints(&service.url);
        let pending = oauth.begin().await.unwrap();
        let auth = reqwest::Url::parse(pending.authorization_url()).unwrap();
        let query: BTreeMap<_, _> = auth.query_pairs().into_owned().collect();
        let mut callback = reqwest::Url::parse(&query["redirect_uri"]).unwrap();
        callback
            .query_pairs_mut()
            .append_pair("code", "fixture-code")
            .append_pair(
                "state",
                if valid {
                    &query["state"]
                } else {
                    "wrong-state"
                },
            );
        let sender =
            tokio::spawn(async move { reqwest::Client::new().get(callback).send().await.unwrap() });
        let result = oauth.finish(pending).await;
        sender.await.unwrap();
        if valid {
            result.unwrap();
            assert_eq!(oauth.access_token().await.unwrap().as_str(), "new-access");
            let requests = service.requests.lock().unwrap();
            assert!(requests[0].contains("code_verifier="));
            assert!(!requests[0].contains("client_secret"));
            assert!(credentials.read("sync_oauth:onedrive").unwrap().is_some());
        } else {
            assert_eq!(result.err(), Some(DriveError::CallbackRejected));
            assert!(credentials.read("sync_oauth:onedrive").unwrap().is_none());
        }
    }
}

#[tokio::test]
async fn exact_four_mib_and_larger_objects_upload_and_read_actual_bytes() {
    let graph = GraphFixture::start().await;
    for (path, size) in [("boundary.json", 4_194_304), ("large.json", 4_194_305)] {
        let bytes = vec![b'a'; size];
        graph.remote().put_immutable(path, &bytes).await.unwrap();
        assert_eq!(graph.remote().get(path, size).await.unwrap(), bytes);
        assert!(matches!(
            graph.remote().put_immutable(path, &vec![b'b'; size]).await,
            Err(DriveError::Conflict)
        ));
    }
    let faults = graph.faults.lock().unwrap();
    assert!(
        faults
            .chunks
            .iter()
            .filter(|(_, _, size)| *size == 4_194_304)
            .all(|(start, len, _)| *start == 0 && *len == 4_194_304)
    );
    assert!(faults.chunks.contains(&(0, 3_276_800, 4_194_305)));
    assert!(faults.chunks.contains(&(3_276_800, 917_505, 4_194_305)));
    assert!(graph.violations.lock().unwrap().is_empty());
}

#[tokio::test]
async fn expired_session_is_recreated_and_malformed_ranges_stop_uploading() {
    let bytes = "a".repeat(4_194_305);
    let service = crate::google_drive::tests::mock(vec![
        (404, "", "{}".into()),
        (
            200,
            "",
            r#"{"uploadUrl":"$BASE/expired","expirationDateTime":"2000-01-01T00:00:00Z"}"#.into(),
        ),
        (
            200,
            "",
            r#"{"uploadUrl":"$BASE/fresh","expirationDateTime":"2100-01-01T00:00:00Z"}"#.into(),
        ),
        (202, "", r#"{"nextExpectedRanges":["1-"]}"#.into()),
    ])
    .await;
    assert_eq!(
        remote(&service)
            .put_immutable("large.json", bytes.as_bytes())
            .await,
        Err(DriveError::InvalidResponse)
    );
    let requests = service.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    assert!(requests[2].starts_with("POST "));
    assert!(requests[3].starts_with("PUT /fresh "));
    assert!(!requests[3].to_ascii_lowercase().contains("authorization:"));
}

pub(crate) fn remote(service: &crate::google_drive::tests::Mock) -> OneDriveStore {
    let oauth = Arc::new(
        OAuth::new(CLIENT.into(), authorized())
            .unwrap()
            .with_endpoints(&service.url),
    );
    OneDriveStore::new(oauth)
        .with_endpoints(&service.url)
        .bind("root")
        .unwrap()
}
fn file(size: usize) -> String {
    serde_json::json!({"id":"object","name":"dataset.json","size":size,"file":{},"@microsoft.graph.downloadUrl":"$BASE/download"}).to_string()
}

#[tokio::test]
async fn immutable_upload_uses_fail_session_and_verifies_actual_bytes_without_bearer() {
    let service = crate::google_drive::tests::mock(vec![
        (404, "", "{}".into()),
        (200, "", r#"{"uploadUrl":"$BASE/upload"}"#.into()),
        (201, "", "{}".into()),
        (200, "", file(3)),
        (200, "", "abc".into()),
    ])
    .await;
    assert_eq!(
        remote(&service)
            .put_immutable("dataset.json", b"abc")
            .await
            .unwrap(),
        PutOutcome::Created
    );
    let requests = service.requests.lock().unwrap();
    assert!(requests[1].contains("createUploadSession"));
    assert!(requests[1].contains(r#""@microsoft.graph.conflictBehavior":"fail""#));
    assert!(requests[1].contains("authorization: Bearer fixture-access"));
    assert!(requests[2].contains("content-range: bytes 0-2/3"));
    assert!(!requests[2].to_ascii_lowercase().contains("authorization:"));
    assert!(!requests[4].to_ascii_lowercase().contains("authorization:"));
}

#[tokio::test]
async fn conflicting_session_rereads_equal_bytes_but_quarantines_different_bytes() {
    for (actual, expected) in [
        ("abc", Ok(PutOutcome::AlreadyPresent)),
        ("abd", Err(DriveError::Conflict)),
    ] {
        let service = crate::google_drive::tests::mock(vec![
            (404, "", "{}".into()),
            (409, "", "{}".into()),
            (200, "", file(3)),
            (200, "", actual.into()),
        ])
        .await;
        assert_eq!(
            remote(&service).put_immutable("dataset.json", b"abc").await,
            expected
        );
    }
}

#[tokio::test]
async fn uncertain_upload_retries_without_overwrite_and_accepts_only_verified_bytes() {
    let service = crate::google_drive::tests::mock(vec![
        (404, "", "{}".into()),
        (200, "", r#"{"uploadUrl":"$BASE/upload"}"#.into()),
        (0, "", "".into()),
        (409, "", "{}".into()),
        (200, "", file(3)),
        (200, "", "abc".into()),
    ])
    .await;
    assert_eq!(
        remote(&service)
            .put_immutable("dataset.json", b"abc")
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
            .filter(|request| request.starts_with("PUT "))
            .all(|request| !request.to_ascii_lowercase().contains("authorization:"))
    );
}

#[tokio::test]
async fn successful_upload_response_cannot_hide_wrong_remote_bytes() {
    let service = crate::google_drive::tests::mock(vec![
        (404, "", "{}".into()),
        (200, "", r#"{"uploadUrl":"$BASE/upload"}"#.into()),
        (201, "", "{}".into()),
        (200, "", file(3)),
        (200, "", "abd".into()),
    ])
    .await;
    assert_eq!(
        remote(&service)
            .put_immutable("dataset.json", b"abc")
            .await
            .err(),
        Some(DriveError::Conflict)
    );
}

#[tokio::test]
async fn existing_equal_objects_are_idempotent_and_reads_stop_at_the_byte_limit() {
    let service =
        crate::google_drive::tests::mock(vec![(200, "", file(3)), (200, "", "abc".into())]).await;
    assert_eq!(
        remote(&service)
            .put_immutable("dataset.json", b"abc")
            .await
            .unwrap(),
        PutOutcome::AlreadyPresent
    );
    let service = crate::google_drive::tests::mock(vec![(200, "", file(3))]).await;
    assert_eq!(
        remote(&service).get("dataset.json", 2).await.err(),
        Some(DriveError::LimitExceeded)
    );
    let service = crate::google_drive::tests::mock(vec![
        (200, "", file(2)),
        (
            200,
            "Transfer-Encoding: chunked\r\n",
            "3\r\nabc\r\n0\r\n\r\n".into(),
        ),
    ])
    .await;
    assert_eq!(
        remote(&service).get("dataset.json", 2).await.err(),
        Some(DriveError::LimitExceeded)
    );
}

#[tokio::test]
async fn directory_discovery_checks_one_level_descriptors_and_follows_only_graph_pages() {
    let metadata = r#"{"protocol_version":1,"dataset_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","epoch":1,"encryption":"none","created_at":"2026-12-19T00:00:00Z","created_by_replica":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}"#;
    let service = crate::google_drive::tests::mock(vec![
        (200, "", r#"{"id":"app","name":"Apps","folder":{}}"#.into()),
        (200, "", r#"{"value":[{"id":"a","name":"First","folder":{}},{"id":"other","name":"Other","file":{}}],"@odata.nextLink":"$BASE/v1.0/me/drive/items/app/children?page=2"}"#.into()),
        (200, "", r#"{"value":[{"id":"b","name":"Second","folder":{}},{"id":"c","name":"Incomplete","folder":{}}]}"#.into()),
        (200, "", file(metadata.len())), (200, "", metadata.into()),
        (200, "", file(metadata.len())), (200, "", metadata.into()), (404, "", "{}".into()),
    ]).await;
    let roots = remote(&service).discover_datasets().await.unwrap();
    assert_eq!(
        roots
            .iter()
            .map(|root| root.folder_id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b"]
    );
    assert_eq!(roots[0].dataset_id, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    let service = crate::google_drive::tests::mock(vec![(
        200,
        "",
        r#"{"value":[],"@odata.nextLink":"https://other.invalid/steal"}"#.into(),
    )])
    .await;
    assert_eq!(
        remote(&service).list("", None).await.err(),
        Some(DriveError::InvalidResponse)
    );
}

#[tokio::test(start_paused = true)]
async fn throttling_is_retried_and_unauthorized_tokens_require_signing_in() {
    let service = crate::google_drive::tests::mock(vec![
        (429, "Retry-After: 0\r\n", "{}".into()),
        (200, "", r#"{"value":[]}"#.into()),
    ])
    .await;
    assert!(
        remote(&service)
            .list("", None)
            .await
            .unwrap()
            .objects
            .is_empty()
    );
    let service = crate::google_drive::tests::mock(vec![(401, "", "{}".into())]).await;
    assert_eq!(
        remote(&service).list("", None).await.err(),
        Some(DriveError::ReauthorizationNeeded)
    );
}

#[tokio::test]
async fn entra_common_authorization_uses_localhost_pkce_and_only_appfolder_offline_scopes() {
    let oauth = OAuth::new(CLIENT.into(), Arc::new(Credentials::default())).unwrap();
    let pending = oauth.begin().await.unwrap();
    let url = reqwest::Url::parse(pending.authorization_url()).unwrap();
    assert_eq!(
        url.as_str().split('?').next(),
        Some("https://login.microsoftonline.com/common/oauth2/v2.0/authorize")
    );
    let query: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["code_challenge_method"], "S256");
    assert_eq!(query["code_challenge"].len(), 43);
    assert_eq!(
        query["scope"],
        "https://graph.microsoft.com/Files.ReadWrite.AppFolder offline_access"
    );
    assert!(query["redirect_uri"].starts_with("http://localhost:"));
    assert!(!query.contains_key("client_secret"));
}

#[tokio::test]
async fn refresh_rotates_only_onedrive_tokens_without_sending_a_client_secret() {
    let credentials = authorized();
    credentials
        .write("sync_oauth:google_drive", "google-retained")
        .unwrap();
    let mut value: serde_json::Value =
        serde_json::from_str(&credentials.read("sync_oauth:onedrive").unwrap().unwrap()).unwrap();
    value["expires_at"] = 0.into();
    credentials
        .write("sync_oauth:onedrive", &value.to_string())
        .unwrap();
    let service = crate::google_drive::tests::mock(vec![(200, "", r#"{"access_token":"next-access","refresh_token":"next-refresh","expires_in":3600,"token_type":"Bearer","scope":"Files.ReadWrite.AppFolder"}"#.into())]).await;
    let oauth = OAuth::new(CLIENT.into(), credentials.clone())
        .unwrap()
        .with_endpoints(&service.url);
    assert_eq!(oauth.access_token().await.unwrap().as_str(), "next-access");
    let requests = service.requests.lock().unwrap();
    assert!(requests[0].contains("grant_type=refresh_token"));
    assert!(!requests[0].contains("client_secret"));
    assert_eq!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .as_deref(),
        Some("google-retained")
    );
    oauth.disconnect().await.unwrap();
    assert!(credentials.read("sync_oauth:onedrive").unwrap().is_none());
    assert_eq!(
        credentials
            .read("sync_oauth:google_drive")
            .unwrap()
            .as_deref(),
        Some("google-retained")
    );
}

#[tokio::test]
async fn organization_consent_and_revoked_refresh_failures_are_actionable() {
    for (body, expected) in [
        (
            r#"{"error":"invalid_grant","error_codes":[65001]}"#,
            DriveError::AdministratorConsentRequired,
        ),
        (
            r#"{"error":"invalid_grant","error_codes":[700082]}"#,
            DriveError::ReauthorizationNeeded,
        ),
        (
            r#"{"error":"invalid_client","error_codes":[7000218]}"#,
            DriveError::ConfigurationNeeded,
        ),
    ] {
        let credentials = authorized();
        let mut value: serde_json::Value =
            serde_json::from_str(&credentials.read("sync_oauth:onedrive").unwrap().unwrap())
                .unwrap();
        value["expires_at"] = 0.into();
        credentials
            .write("sync_oauth:onedrive", &value.to_string())
            .unwrap();
        let service = crate::google_drive::tests::mock(vec![(400, "", body.into())]).await;
        let oauth = OAuth::new(CLIENT.into(), credentials)
            .unwrap()
            .with_endpoints(&service.url);
        assert_eq!(oauth.access_token().await.err(), Some(expected));
    }
}
