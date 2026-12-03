use crate::{
    google_drive::{
        DatasetDiscovery, DatasetRoot, DriveError, GoogleDriveStore, OAuth, OAuthConfig,
    },
    maintenance::MaintenanceCoordinator,
    sync_schedule::Schedule,
    translation_store::CredentialStore,
    vocabulary::DatabasePath,
};
use lexique_storage as storage;
use lexique_sync as wire;
use rusqlite::Connection;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, State};
use tokio::sync::watch;
use tokio::sync::{Notify, mpsc, oneshot};

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum SyncAction {
    Manual {},
    #[serde(rename = "oauth_start")]
    OAuthStart {},
    #[serde(rename = "oauth_cancel")]
    OAuthCancel {},
    Disconnect {},
    Datasets {},
    CreateDataset {},
    Preview {
        folder_id: Option<String>,
    },
    Connect {
        folder_id: Option<String>,
        choice: storage::FirstConnectChoice,
    },
    Interval {
        minutes: u32,
    },
    Client {
        client_id: Option<String>,
    },
    History {
        limit: u32,
    },
    Conflicts {},
    CardHistory {
        card_sync_id: String,
    },
    Resolve {
        conflict_id: String,
        selected_op_id: Option<String>,
        result: Option<wire::ConflictValue>,
    },
    MediaAnomalies {},
    Repair {
        choice: RepairChoice,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RepairChoice {
    Recheck,
    NewDataset,
}

fn identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c))
}

impl SyncAction {
    fn validate(&self) -> Result<(), String> {
        let valid = match self {
            Self::Interval { minutes } => matches!(minutes, 0 | 5 | 15 | 30),
            Self::History { limit } => (1..=100).contains(limit),
            Self::Preview { folder_id } => folder_id.as_deref().is_none_or(identifier),
            Self::Connect { folder_id, choice } => {
                folder_id.as_deref().is_none_or(identifier)
                    && (folder_id.is_some() || *choice == storage::FirstConnectChoice::NewDataset)
            }
            Self::Client { client_id } => client_id
                .as_ref()
                .is_none_or(|id| OAuthConfig::byo(id.clone()).is_ok()),
            Self::CardHistory { card_sync_id } => identifier(card_sync_id),
            Self::Resolve {
                conflict_id,
                selected_op_id,
                result,
            } => {
                identifier(conflict_id)
                    && selected_op_id.as_deref().is_none_or(identifier)
                    && (selected_op_id.is_some() != result.is_some())
            }
            _ => true,
        };
        if valid {
            Ok(())
        } else {
            Err("Invalid sync request".into())
        }
    }
}

pub(crate) async fn connection_root(
    google: &GoogleDriveStore,
    folder: Option<String>,
    choice: storage::FirstConnectChoice,
    created_folder: Option<&str>,
    metadata: &wire::DatasetMetadata,
) -> Result<DatasetRoot, String> {
    let folder = folder.filter(|id| {
        choice != storage::FirstConnectChoice::NewDataset || Some(id.as_str()) == created_folder
    });
    if let Some(folder) = folder {
        google
            .discover_datasets()
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|root| root.folder_id == folder)
            .ok_or("Dataset is no longer available".into())
    } else {
        google
            .create_dataset(metadata)
            .await
            .map_err(|e| e.to_string())
    }
}

pub(crate) async fn bootstrap_empty_dataset<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
) -> Result<Option<storage::SyncReport>, String> {
    if !storage::sync_local_is_empty(db).map_err(|e| e.to_string())? {
        return Ok(None);
    }
    let preview = storage::preview_sync_dataset(remote)
        .await
        .map_err(|e| retain_sync_error(db, e))?;
    if !preview.ready {
        return Ok(Some(preview.report));
    }
    if !storage::sync_local_is_empty(db).map_err(|e| e.to_string())? {
        return Ok(None);
    }
    storage::synchronize_with_upload(db, remote, false)
        .await
        .map(Some)
        .map_err(|e| e.to_string())
}

#[derive(Clone, Serialize)]
pub(crate) struct SyncView {
    pub state: String,
    pub pending: i64,
    pub conflicts: i64,
    pub interval_minutes: u32,
    pub dataset_id: String,
    pub replica_id: String,
    pub folder_id: Option<String>,
    pub folder_name: Option<String>,
    pub account_email: Option<String>,
    pub last_sync_at: Option<String>,
    pub replica_rotated: bool,
    pub client_mode: String,
    pub datasets: Vec<DatasetRoot>,
    pub created_folder_id: Option<String>,
    pub report: Option<storage::SyncReport>,
    pub error: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct CycleHistory {
    started_at: String,
    finished_at: String,
    status: String,
    applied: i64,
    published: i64,
    pending: i64,
    error: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct MediaAnomaly {
    path: String,
    reason: String,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub(crate) enum SyncResponse {
    Accepted {
        started: bool,
    },
    Status(SyncView),
    Datasets(Vec<DatasetRoot>),
    History(Vec<CycleHistory>),
    Conflicts(Vec<wire::SnapshotConflict>),
    CardHistory(Vec<wire::SnapshotRecord>),
    Resolution(wire::OplogRecord),
    MediaAnomalies(Vec<MediaAnomaly>),
    Preview {
        local: storage::SyncDatasetSummary,
        local_empty: bool,
        remote: Option<storage::SyncDatasetPreview>,
    },
}

struct Envelope {
    action: SyncAction,
    reply: oneshot::Sender<Result<SyncResponse, String>>,
    generation: u64,
}

pub(crate) struct SyncRuntime {
    view: Arc<Mutex<SyncView>>,
    commands: mpsc::Sender<Envelope>,
    manual: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    notify: Arc<Notify>,
    interrupt: watch::Sender<u64>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl SyncRuntime {
    pub(crate) fn start(app: tauri::AppHandle, path: &DatabasePath) -> Result<Self, String> {
        let mut db = crate::vocabulary::open(path)?;
        let markers = external_markers()?;
        let rotated = installation(&mut db, &path.0, &markers)?;
        let view = Arc::new(Mutex::new(read_view(&db, rotated)?));
        let (commands, receiver) = mpsc::channel(32);
        let (interrupt, cancellation) = watch::channel(0);
        let runtime = Self {
            view: view.clone(),
            commands,
            interrupt,
            manual: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicBool::new(false)),
            stopped: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(Notify::new()),
            thread: Mutex::new(None),
        };
        let database = path.0.clone();
        let manual = runtime.manual.clone();
        let running = runtime.running.clone();
        let stopped = runtime.stopped.clone();
        let notify = runtime.notify.clone();
        let maintenance = app.state::<MaintenanceCoordinator>().inner().clone();
        let credentials = native_credentials(path)?;
        let byo = load_client(
            credentials.as_ref(),
            &mut *view.lock().map_err(|_| "Sync status unavailable")?,
        );
        let thread = std::thread::Builder::new()
            .name("lexique-sync".into())
            .spawn(move || {
                let result = (|| {
                    let executor = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| format!("Could not start sync executor: {e}"))?;
                    executor.block_on(worker(
                        Backend {
                            db,
                            database,
                            app: app.clone(),
                            maintenance,
                            credentials,
                            oauth: None,
                            byo,
                            view: view.clone(),
                        },
                        receiver,
                        cancellation,
                        manual,
                        running,
                        stopped,
                        notify,
                    ));
                    Ok::<_, String>(())
                })();
                if let Err(error) = result {
                    publish(&app, &view, |v| {
                        v.state = "unavailable".into();
                        v.error = Some(error);
                    });
                }
            })
            .map_err(|e| format!("Could not start sync worker: {e}"))?;
        *runtime
            .thread
            .lock()
            .map_err(|_| "Sync thread unavailable")? = Some(thread);
        Ok(runtime)
    }

    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        self.interrupt();
        self.notify.notify_one();
    }

    fn stop_for_restore(&self) -> Result<(), String> {
        self.stop();
        let mut thread = self.thread.lock().map_err(|_| "Sync thread unavailable")?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while thread.as_ref().is_some_and(|thread| !thread.is_finished()) {
            if Instant::now() >= deadline {
                return Err("Sync did not release its learning connection for restore".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(thread) = thread.take() {
            thread
                .join()
                .map_err(|_| "Sync worker failed during restore shutdown")?;
        }
        Ok(())
    }

    fn interrupt(&self) {
        self.interrupt
            .send_modify(|value| *value = value.wrapping_add(1));
    }

    fn status(&self) -> Result<SyncView, String> {
        self.view
            .lock()
            .map(|v| v.clone())
            .map_err(|_| "Sync status unavailable".into())
    }

    async fn action(&self, action: SyncAction) -> Result<SyncResponse, String> {
        action.validate()?;
        if self.stopped.load(Ordering::Acquire) {
            return Err("Sync is stopped".into());
        }
        match action {
            SyncAction::Manual {} => {
                let started = !self.running.load(Ordering::Acquire)
                    && !self.manual.swap(true, Ordering::AcqRel);
                if started {
                    self.notify.notify_one();
                }
                return Ok(SyncResponse::Accepted { started });
            }
            SyncAction::OAuthCancel {} => {
                self.interrupt();
                return Ok(SyncResponse::Accepted { started: true });
            }
            SyncAction::Disconnect {} => self.interrupt(),
            _ => (),
        }
        let (reply, receive) = oneshot::channel();
        let generation = *self.interrupt.borrow();
        self.commands
            .send(Envelope {
                action,
                reply,
                generation,
            })
            .await
            .map_err(|_| "Sync worker unavailable")?;
        receive.await.map_err(|_| "Sync worker unavailable")?
    }
}

pub(crate) fn interrupt_app(app: &tauri::AppHandle) {
    if let Some(runtime) = app.try_state::<SyncRuntime>() {
        runtime.interrupt();
    }
}

pub(crate) fn stop_for_restore(app: &tauri::AppHandle) -> Result<(), String> {
    if let Some(runtime) = app.try_state::<SyncRuntime>() {
        runtime.stop_for_restore()?;
    }
    Ok(())
}

pub(crate) fn stop_app(app: &tauri::AppHandle) {
    if let Some(runtime) = app.try_state::<SyncRuntime>() {
        runtime.stop();
    }
}

fn local_main(label: &str, url: &str) -> Result<(), String> {
    let url = reqwest::Url::parse(url).map_err(|_| "Invalid sync window origin")?;
    let packaged = (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
        || (url.scheme() == "http"
            && url.host_str() == Some("tauri.localhost")
            && url.port().is_none());
    let development = cfg!(debug_assertions)
        && url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port() == Some(1420);
    if label == "main" && (packaged || development) {
        Ok(())
    } else {
        Err("Sync commands are restricted to the local main window".into())
    }
}

#[tauri::command]
pub(crate) fn sync_status(
    window: tauri::WebviewWindow,
    runtime: State<'_, SyncRuntime>,
) -> Result<SyncView, String> {
    local_main(
        window.label(),
        window
            .url()
            .map_err(|_| "Sync window unavailable")?
            .as_str(),
    )?;
    runtime.status()
}

#[tauri::command]
pub(crate) async fn sync_action(
    window: tauri::WebviewWindow,
    runtime: State<'_, SyncRuntime>,
    action: SyncAction,
) -> Result<SyncResponse, String> {
    local_main(
        window.label(),
        window
            .url()
            .map_err(|_| "Sync window unavailable")?
            .as_str(),
    )?;
    runtime.action(action).await
}

fn random_id() -> Result<String, String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Could not create sync identity")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn external_markers() -> Result<PathBuf, String> {
    #[cfg(windows)]
    let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let root =
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let root: Option<PathBuf> = None;
    Ok(root
        .ok_or("Sync installation registry unavailable")?
        .join("Lexique/sync-installations"))
}

pub(crate) fn installation(
    db: &mut Connection,
    database: &Path,
    markers: &Path,
) -> Result<bool, String> {
    let directory =
        std::fs::canonicalize(database.parent().ok_or("Learning directory unavailable")?)
            .map_err(|e| format!("Could not identify sync installation: {e}"))?;
    let saved: Option<String> = db
        .query_row(
            "SELECT installation_id FROM sync_state WHERE id=1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if let Some(id) = &saved {
        if crate::sync_installation::matches_marker(markers, id, &directory)? {
            return Ok(false);
        }
    }
    let id = random_id()?;
    crate::sync_installation::retain_marker(markers, &id, &directory)?;
    storage::rotate_sync_replica(db).map_err(|e| e.to_string())?;
    db.execute("UPDATE sync_state SET installation_id=?1 WHERE id=1", [&id])
        .map_err(|e| e.to_string())?;
    Ok(saved.is_some())
}

fn native_credentials(
    path: &DatabasePath,
) -> Result<Arc<dyn CredentialStore + Send + Sync>, String> {
    #[cfg(windows)]
    {
        Ok(Arc::new(
            crate::translation_credentials::WindowsCredentials::new(&path.0)?,
        ))
    }
    #[cfg(target_os = "macos")]
    {
        let _ = path;
        Ok(Arc::new(
            crate::translation_credentials_macos::MacCredentials::new()?,
        ))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        Err("Credential storage unavailable on this platform".into())
    }
}

fn read_client(credentials: &dyn CredentialStore) -> Result<Option<String>, String> {
    let client = credentials.read("google_drive_client")?;
    if let Some(id) = &client {
        OAuthConfig::byo(id.clone()).map_err(|e| e.to_string())?;
    }
    Ok(client)
}

fn load_client(credentials: &dyn CredentialStore, view: &mut SyncView) -> Option<String> {
    match read_client(credentials) {
        Ok(client) => {
            view.client_mode = if client.is_some() { "byo" } else { "external" }.into();
            client
        }
        Err(error) => {
            view.client_mode = "byo".into();
            view.state = "reauthorization_needed".into();
            view.error = Some(format!("Google Drive requires signing in again: {error}"));
            None
        }
    }
}

fn save_client(credentials: &dyn CredentialStore, client: Option<&str>) -> Result<bool, String> {
    if read_client(credentials).is_ok_and(|saved| saved.as_deref() == client) {
        return Ok(false);
    }
    credentials.clear("google_drive_oauth")?;
    match client {
        Some(id) => credentials.write("google_drive_client", id)?,
        None => credentials.clear("google_drive_client")?,
    }
    Ok(true)
}

fn read_view(db: &Connection, rotated: bool) -> Result<SyncView, String> {
    let state = storage::sync_state(db).map_err(|e| e.to_string())?;
    let (status, interval, folder_id, folder_name, last_sync_at) = db.query_row(
        "SELECT status,auto_sync_interval_min,drive_folder_id,drive_folder_name,last_sync_at FROM sync_state WHERE id=1", [],
        |r| Ok((r.get::<_, String>(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(|e| e.to_string())?;
    let pending = db
        .query_row(
            "SELECT count(*) FROM sync_outbox WHERE published_at IS NULL",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(SyncView {
        state: status,
        pending,
        conflicts: db
            .query_row(
                "SELECT count(*) FROM sync_conflicts WHERE status='open'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?,
        interval_minutes: interval,
        dataset_id: state.dataset_id,
        replica_id: state.replica_id,
        folder_id,
        folder_name,
        account_email: db
            .query_row(
                "SELECT value FROM app_metadata WHERE key='sync-account-email'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?,
        last_sync_at,
        replica_rotated: rotated,
        client_mode: "external".into(),
        datasets: vec![],
        created_folder_id: None,
        report: None,
        error: None,
    })
}

fn publish(
    app: &tauri::AppHandle,
    view: &Arc<Mutex<SyncView>>,
    update: impl FnOnce(&mut SyncView),
) {
    let mut view = view.lock().unwrap_or_else(|e| e.into_inner());
    update(&mut view);
    if let Some(window) = app.get_webview_window("main") {
        if let Err(error) = window.emit("lexique-sync-status", &*view) {
            eprintln!("Could not publish sync status: {error}");
        }
    }
}

struct Backend {
    db: Connection,
    database: PathBuf,
    app: tauri::AppHandle,
    maintenance: MaintenanceCoordinator,
    credentials: Arc<dyn CredentialStore + Send + Sync>,
    oauth: Option<Arc<OAuth>>,
    byo: Option<String>,
    view: Arc<Mutex<SyncView>>,
}

impl Backend {
    fn google(&mut self) -> Result<GoogleDriveStore, String> {
        if self.oauth.is_none() {
            self.byo = read_client(self.credentials.as_ref())
                .map_err(|error| format!("Google Drive requires signing in again: {error}"))?;
            let byo = self
                .byo
                .as_ref()
                .map(|id| OAuthConfig::byo(id.clone()))
                .transpose()
                .map_err(|e| e.to_string())?;
            let config = OAuthConfig::resolve(byo).map_err(|e| e.to_string())?;
            self.oauth = Some(Arc::new(
                OAuth::new(config, self.credentials.clone()).map_err(|e| e.to_string())?,
            ));
        }
        Ok(GoogleDriveStore::new(
            self.oauth.as_ref().ok_or("OAuth unavailable")?.clone(),
        ))
    }

    fn refresh(&self) -> Result<(), String> {
        let fresh = read_view(&self.db, false)?;
        publish(&self.app, &self.view, |v| {
            v.pending = fresh.pending;
            v.conflicts = fresh.conflicts;
            v.interval_minutes = fresh.interval_minutes;
            v.dataset_id = fresh.dataset_id;
            v.replica_id = fresh.replica_id;
            v.folder_id = fresh.folder_id;
            v.folder_name = fresh.folder_name;
            v.last_sync_at = fresh.last_sync_at;
            v.account_email = fresh.account_email;
        });
        Ok(())
    }

    fn bound(&mut self) -> Result<DurableDrive, String> {
        let folder: Option<String> = self
            .db
            .query_row(
                "SELECT drive_folder_id FROM sync_state WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let folder = folder.ok_or("Google Drive dataset is not connected")?;
        Ok(DurableDrive {
            store: self.google()?.bind(&folder).map_err(|e| e.to_string())?,
            folder,
            database: self.database.clone(),
        })
    }

    async fn authorize(&mut self, cancelled: &AtomicBool) -> Result<(), String> {
        self.google()?;
        let oauth = self.oauth.as_ref().ok_or("OAuth unavailable")?.clone();
        let pending = oauth.begin().await.map_err(|e| e.to_string())?;
        pending.open_browser().await.map_err(|e| e.to_string())?;
        oauth.finish(pending).await.map_err(|e| e.to_string())?;
        let google = self.google()?;
        let email = google.account_email().await.map_err(|e| e.to_string())?;
        {
            let _admission = self.maintenance.admit()?;
            self.db.execute("INSERT INTO app_metadata(key,value) VALUES('sync-account-email',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [&email]).map_err(|e| e.to_string())?;
        }
        let metadata = self.metadata(false)?;
        let (datasets, created) = match google
            .discover_or_create(&metadata)
            .await
            .map_err(|e| e.to_string())?
        {
            DatasetDiscovery::Selected { root, created } => {
                let id = created.then(|| root.folder_id.clone());
                (vec![root], id)
            }
            DatasetDiscovery::Choose(roots) => (roots, None),
        };
        let automatic = datasets.len() == 1
            && (created.is_some()
                || storage::sync_local_is_empty(&self.db).map_err(|e| e.to_string())?);
        publish(&self.app, &self.view, |v| {
            v.account_email = Some(email);
            v.datasets = datasets.clone();
            v.created_folder_id = created.clone();
            v.state = if automatic {
                "syncing"
            } else {
                "needs_first_connect"
            }
            .into();
            v.error = None;
        });
        if let [root] = datasets.as_slice() {
            if created.is_some() {
                self.connect(
                    Some(root.folder_id.clone()),
                    storage::FirstConnectChoice::NewDataset,
                    cancelled,
                )
                .await?;
            } else {
                let _admission = self.maintenance.admit()?;
                let remote = google.bind(&root.folder_id).map_err(|e| e.to_string())?;
                if let Some(report) = bootstrap_empty_dataset(&mut self.db, &remote).await? {
                    if report.status == storage::SyncStatus::UpToDate {
                        self.db.execute("UPDATE sync_state SET drive_folder_id=?1,drive_folder_name=?2 WHERE id=1",params![root.folder_id,root.name]).map_err(|e|e.to_string())?;
                    }
                    self.refresh()?;
                    publish(&self.app, &self.view, |v| {
                        v.state = status_name(report.status).into();
                        v.report = Some(report);
                    });
                }
            }
        }
        Ok(())
    }

    fn metadata(&self, fresh: bool) -> Result<wire::DatasetMetadata, String> {
        let state = storage::sync_state(&self.db).map_err(|e| e.to_string())?;
        let (created_at, created_by_replica) = self
            .db
            .query_row(
                "SELECT created_at,created_by_replica FROM sync_state WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        Ok(wire::DatasetMetadata {
            protocol_version: 1,
            dataset_id: if fresh {
                random_id()?
            } else {
                state.dataset_id
            },
            epoch: if fresh { 1 } else { state.epoch },
            encryption: "none".into(),
            created_at,
            created_by_replica: if fresh {
                state.replica_id
            } else {
                created_by_replica
            },
        })
    }

    async fn connect(
        &mut self,
        folder: Option<String>,
        choice: storage::FirstConnectChoice,
        cancelled: &AtomicBool,
    ) -> Result<SyncResponse, String> {
        let google = self.google()?;
        let created_folder = self
            .view
            .lock()
            .map_err(|_| "Sync status unavailable")?
            .created_folder_id
            .clone();
        let root = connection_root(
            &google,
            folder,
            choice,
            created_folder.as_deref(),
            &self.metadata(true)?,
        )
        .await?;
        let created = self
            .view
            .lock()
            .map_err(|_| "Sync status unavailable")?
            .created_folder_id
            .as_ref()
            == Some(&root.folder_id);
        let choice = if created {
            storage::FirstConnectChoice::NewDataset
        } else {
            choice
        };
        let remote = DurableDrive {
            store: google.bind(&root.folder_id).map_err(|e| e.to_string())?,
            folder: root.folder_id.clone(),
            database: self.database.clone(),
        };
        let installation: Option<String> = self
            .db
            .query_row(
                "SELECT installation_id FROM sync_state WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let database = DatabasePath(self.database.clone());
        let backup_directory = self
            .database
            .parent()
            .and_then(Path::parent)
            .ok_or("Backup directory unavailable")?
            .join("backups");
        let backup = backup_directory.join(format!("pre-sync-{}.lexique-backup", random_id()?));
        let report = if choice == storage::FirstConnectChoice::ReplaceLocal {
            let prepared = {
                let _admission = self.maintenance.admit()?;
                storage::prepare_sync_replacement(&remote)
                    .await
                    .map_err(|e| retain_sync_error(&self.db, e))?
            };
            if let Some(checkpoint) = prepared.checkpoint {
                let maintenance = self.maintenance.begin(cancelled)?;
                let workers = self.app.state::<crate::speech_tasks::SpeechTasks>();
                let _pause = workers.pause(cancelled)?;
                maintenance.close_readers(cancelled)?;
                std::fs::create_dir_all(&backup_directory).map_err(|e| e.to_string())?;
                storage::replace_sync_checkpoint(&mut self.db, checkpoint, |_| {
                    crate::backup::export_paused(&database, &backup, cancelled)
                        .map(|_| ())
                        .map_err(storage::StorageError::Invalid)
                })
                .map_err(|e| e.to_string())?;
            }
            prepared.report
        } else {
            let _admission = self.maintenance.admit()?;
            storage::connect_sync_dataset(&mut self.db, &remote, choice, |_| {
                Err(storage::StorageError::Invalid(
                    "Replacement backup is unavailable".into(),
                ))
            })
            .await
            .map_err(|e| retain_sync_error(&self.db, e))?
        };
        let _admission = self.maintenance.admit()?;
        if report.status == storage::SyncStatus::UpToDate {
            self.db.execute("UPDATE sync_state SET drive_folder_id=?1,drive_folder_name=?2,installation_id=?3 WHERE id=1", params![root.folder_id,root.name,installation]).map_err(|e| e.to_string())?;
            self.db
                .execute("DELETE FROM sync_media_anomalies", [])
                .map_err(|e| e.to_string())?;
        }
        self.refresh()?;
        publish(&self.app, &self.view, |v| {
            v.state = status_name(report.status).into();
            v.report = Some(report);
            v.error = None;
        });
        self.app
            .state::<crate::speech_tasks::SpeechTasks>()
            .wake()?;
        Ok(SyncResponse::Status(
            self.view
                .lock()
                .map_err(|_| "Sync status unavailable")?
                .clone(),
        ))
    }

    async fn perform(
        &mut self,
        action: SyncAction,
        cancelled: &AtomicBool,
    ) -> Result<SyncResponse, String> {
        match action {
            SyncAction::Disconnect {} => {
                let _admission = self.maintenance.admit()?;
                self.db
                    .execute(
                        "DELETE FROM app_metadata WHERE key='sync-account-email' OR key LIKE 'sync-drive-inventory:%'",
                        [],
                    )
                    .map_err(|e| e.to_string())?;
                self.db.execute("UPDATE sync_state SET drive_folder_id=NULL,drive_folder_name=NULL,drive_changes_page_token=NULL,status='disconnected' WHERE id=1", []).map_err(|e| e.to_string())?;
                let revoked = match self.google() {
                    Ok(_) => self
                        .oauth
                        .as_ref()
                        .ok_or("OAuth unavailable")?
                        .disconnect()
                        .await
                        .map_err(|e| e.to_string()),
                    Err(error) => {
                        self.credentials
                            .clear("google_drive_oauth")
                            .map_err(|clear| {
                                format!("{error}; could not clear Google credentials: {clear}")
                            })?;
                        Err(error)
                    }
                };
                self.oauth = None;
                self.refresh()?;
                publish(&self.app, &self.view, |v| {
                    v.state = "disconnected".into();
                    v.account_email = None;
                    v.datasets.clear();
                });
                revoked?;
                Ok(SyncResponse::Status(
                    self.view
                        .lock()
                        .map_err(|_| "Sync status unavailable")?
                        .clone(),
                ))
            }
            SyncAction::Datasets {} => Ok(SyncResponse::Datasets(
                self.google()?
                    .discover_datasets()
                    .await
                    .map_err(|e| e.to_string())?,
            )),
            SyncAction::Preview { folder_id } => {
                let local = {
                    let _reader = self.maintenance.admit_reader()?;
                    storage::sync_dataset_summary(&self.db).map_err(|e| e.to_string())?
                };
                let remote = if let Some(folder) = folder_id {
                    let google = self.google()?;
                    if !google
                        .discover_datasets()
                        .await
                        .map_err(|e| e.to_string())?
                        .iter()
                        .any(|root| root.folder_id == folder)
                    {
                        return Err("Dataset is no longer available".into());
                    }
                    let remote = google.bind(&folder).map_err(|e| e.to_string())?;
                    Some(
                        storage::preview_sync_dataset(&remote)
                            .await
                            .map_err(|e| e.to_string())?,
                    )
                } else {
                    None
                };
                let local_empty =
                    storage::sync_local_is_empty(&self.db).map_err(|e| e.to_string())?;
                Ok(SyncResponse::Preview {
                    local,
                    local_empty,
                    remote,
                })
            }
            SyncAction::CreateDataset {} => {
                self.connect(None, storage::FirstConnectChoice::NewDataset, cancelled)
                    .await
            }
            SyncAction::Connect { folder_id, choice } => {
                self.connect(folder_id, choice, cancelled).await
            }
            SyncAction::Interval { minutes } => {
                let _admission = self.maintenance.admit()?;
                self.db
                    .execute(
                        "UPDATE sync_state SET auto_sync_interval_min=?1 WHERE id=1",
                        [minutes],
                    )
                    .map_err(|e| e.to_string())?;
                self.refresh()?;
                Ok(SyncResponse::Status(
                    self.view
                        .lock()
                        .map_err(|_| "Sync status unavailable")?
                        .clone(),
                ))
            }
            SyncAction::Client { client_id } => {
                let _admission = self.maintenance.admit()?;
                if !save_client(self.credentials.as_ref(), client_id.as_deref())? {
                    return Ok(SyncResponse::Status(
                        self.view
                            .lock()
                            .map_err(|_| "Sync status unavailable")?
                            .clone(),
                    ));
                }
                self.db.execute("UPDATE sync_state SET drive_folder_id=NULL,drive_folder_name=NULL,drive_changes_page_token=NULL,status='reauthorization_needed' WHERE id=1", []).map_err(|e| e.to_string())?;
                self.db
                    .execute(
                        "DELETE FROM app_metadata WHERE key='sync-account-email' OR key LIKE 'sync-drive-inventory:%'",
                        [],
                    )
                    .map_err(|e| e.to_string())?;
                self.byo = client_id;
                self.oauth = None;
                self.refresh()?;
                publish(&self.app, &self.view, |v| {
                    v.client_mode = if self.byo.is_some() {
                        "byo"
                    } else {
                        "external"
                    }
                    .into();
                    v.state = "reauthorization_needed".into();
                    v.account_email = None;
                });
                Ok(SyncResponse::Status(
                    self.view
                        .lock()
                        .map_err(|_| "Sync status unavailable")?
                        .clone(),
                ))
            }
            SyncAction::History { limit } => {
                let rows = self.db.prepare("SELECT started_at,finished_at,status,applied,published,pending,error FROM sync_cycle_history ORDER BY id DESC LIMIT ?1").map_err(|e| e.to_string())?
                    .query_map([limit], |r| Ok(CycleHistory { started_at:r.get(0)?,finished_at:r.get(1)?,status:r.get(2)?,applied:r.get(3)?,published:r.get(4)?,pending:r.get(5)?,error:r.get(6)? })).map_err(|e| e.to_string())?
                    .collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())?;
                Ok(SyncResponse::History(rows))
            }
            SyncAction::Conflicts {} => Ok(SyncResponse::Conflicts(
                storage::sync_conflicts(&self.db).map_err(|e| e.to_string())?,
            )),
            SyncAction::CardHistory { card_sync_id } => Ok(SyncResponse::CardHistory(
                storage::sync_card_history(&self.db, &card_sync_id).map_err(|e| e.to_string())?,
            )),
            SyncAction::Resolve {
                conflict_id,
                selected_op_id,
                result,
            } => {
                let _admission = self.maintenance.admit()?;
                let op = if let Some(selected) = selected_op_id {
                    storage::resolve_sync_conflict_branch(&mut self.db, &conflict_id, &selected)
                } else {
                    storage::resolve_sync_conflict(
                        &mut self.db,
                        &conflict_id,
                        result.ok_or("Conflict result is required")?,
                    )
                }
                .map_err(|e| e.to_string())?;
                self.refresh()?;
                self.app
                    .state::<crate::speech_tasks::SpeechTasks>()
                    .wake()?;
                Ok(SyncResponse::Resolution(op))
            }
            SyncAction::MediaAnomalies {} => {
                let rows = self
                    .db
                    .prepare("SELECT path,reason FROM sync_media_anomalies ORDER BY path")
                    .map_err(|e| e.to_string())?
                    .query_map([], |r| {
                        Ok(MediaAnomaly {
                            path: r.get(0)?,
                            reason: r.get(1)?,
                        })
                    })
                    .map_err(|e| e.to_string())?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?;
                Ok(SyncResponse::MediaAnomalies(rows))
            }
            SyncAction::Repair {
                choice: RepairChoice::NewDataset,
            } => {
                self.connect(None, storage::FirstConnectChoice::NewDataset, cancelled)
                    .await
            }
            SyncAction::Repair {
                choice: RepairChoice::Recheck,
            } => Err("Recheck must run through the cycle coordinator".into()),
            _ => Err("Invalid queued sync action".into()),
        }
    }
}

fn failure_state(error: &str) -> &'static str {
    if error.contains("requires signing in again") {
        "reauthorization_needed"
    } else if error.contains("OAuth configuration is needed") {
        "configuration_needed"
    } else if error.contains("immutable object differs")
        || error.contains("object is missing")
        || error.contains("Invalid sync ")
        || error.contains("Unsupported sync ")
        || error.contains("Sync input exceeds ")
        || error.contains("Sync input failed: ")
        || error.contains("Sync object SHA-256 mismatch")
    {
        "quarantined"
    } else if error == "sync_cancelled" {
        "cancelled"
    } else if error.contains("Google transport failed")
        || error.contains("Google request timed out")
        || error.contains("Google request failed (HTTP ")
    {
        "offline"
    } else {
        "unavailable"
    }
}

fn append_error(error: &mut Option<String>, detail: impl std::fmt::Display) {
    match error {
        Some(error) => {
            error.push_str("; ");
            error.push_str(&detail.to_string());
        }
        None => *error = Some(detail.to_string()),
    }
}

fn persisted_failure_state(db: &Connection, error: &str) -> &'static str {
    match db.query_row("SELECT status FROM sync_state WHERE id=1", [], |r| {
        r.get::<_, String>(0)
    }) {
        Ok(status) if status == "quarantined" => "quarantined",
        Ok(_) => failure_state(error),
        Err(_) => "unavailable",
    }
}

fn retain_sync_error<E: std::fmt::Display>(
    db: &Connection,
    error: storage::SyncError<E>,
) -> String {
    if matches!(
        error,
        storage::SyncError::Storage(_) | storage::SyncError::Protocol(_)
    ) && let Err(retain) =
        db.execute("UPDATE sync_state SET status='quarantined' WHERE id=1", [])
    {
        return format!("{error}; could not retain quarantine: {retain}");
    }
    error.to_string()
}

fn status_name(status: storage::SyncStatus) -> &'static str {
    match status {
        storage::SyncStatus::UpToDate => "synced",
        storage::SyncStatus::PendingUpload => "pending_upload",
        storage::SyncStatus::WaitingForCompleteBatch => "waiting_for_complete_batch",
        storage::SyncStatus::NeedsFirstConnect => "needs_first_connect",
        storage::SyncStatus::Quarantined => "quarantined",
    }
}

async fn worker(
    mut backend: Backend,
    mut receiver: mpsc::Receiver<Envelope>,
    mut cancellation: watch::Receiver<u64>,
    manual: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    notify: Arc<Notify>,
) {
    let initial = backend
        .view
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .interval_minutes;
    let now = Instant::now();
    let mut schedule = Schedule::new(now, initial);
    let timers = (|| -> Result<_, String> {
        let read = |key| -> Result<i64, String> {
            backend
                .db
                .query_row(
                    "SELECT CAST(value AS INTEGER) FROM app_metadata WHERE key=?1",
                    [key],
                    |r| r.get(0),
                )
                .optional()
                .map(|v| v.unwrap_or(0))
                .map_err(|e| e.to_string())
        };
        Ok((
            read("sync-last-upload")?,
            read("sync-retry-at")?,
            read("sync-failures")?,
        ))
    })();
    match timers {
        Ok((upload, retry, failures)) => {
            let at =
                chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).timestamp();
            schedule.restore(
                now,
                (upload > 0).then(|| Duration::from_secs(at.saturating_sub(upload).max(0) as u64)),
                (retry > at).then(|| Duration::from_secs((retry - at) as u64)),
                failures.max(0) as u32,
            );
        }
        Err(error) => {
            publish(&backend.app, &backend.view, |v| {
                v.state = "unavailable".into();
                v.error = Some(error);
            });
            return;
        }
    }
    loop {
        if stopped.load(Ordering::Acquire) {
            break;
        }
        let pending = backend.db.query_row(
            "SELECT max(rowid) FROM sync_outbox WHERE published_at IS NULL",
            [],
            |r| r.get(0),
        );
        match pending {
            Ok(pending) => schedule.observe(Instant::now(), pending),
            Err(error) => {
                publish(&backend.app, &backend.view, |v| {
                    v.error = Some(error.to_string());
                    v.state = "unavailable".into();
                });
                break;
            }
        }
        let mut recheck_reply = None;
        tokio::select! {
            biased;
            _ = cancellation.changed() => { if stopped.load(Ordering::Acquire) { break; } }
            command = receiver.recv() => {
                let Some(Envelope { action, reply, generation }) = command else { break; };
                if stopped.load(Ordering::Acquire) || generation != *cancellation.borrow() {
                    let _ = reply.send(Err("sync_cancelled".into()));
                    continue;
                }
                if matches!(action, SyncAction::Repair { choice: RepairChoice::Recheck }) {
                    recheck_reply = Some(reply); manual.store(true, Ordering::Release);
                } else {
                    let interval_changed = matches!(action, SyncAction::Interval { .. });
                    cancellation.borrow_and_update();
                    if stopped.load(Ordering::Acquire) { let _ = reply.send(Err("sync_cancelled".into())); break; }
                    let result = if matches!(action, SyncAction::OAuthStart {}) {
                        let _ = reply.send(Ok(SyncResponse::Accepted { started: true }));
                        publish(&backend.app, &backend.view, |v| { v.state = "authorizing".into(); v.error = None; });
                        tokio::select! { biased; _ = cancellation.changed() => Err("sync_cancelled".into()), result = backend.authorize(&stopped) => result }
                    } else {
                        let result = tokio::select! { biased; _ = cancellation.changed() => Err("sync_cancelled".into()), result = backend.perform(action, &stopped) => result };
                        let failure = result.as_ref().err().cloned();
                        let _ = reply.send(result);
                        failure.map_or(Ok(()), Err)
                    };
                    if let Err(error) = result { publish(&backend.app, &backend.view, |v| { v.state = persisted_failure_state(&backend.db, &error).into(); v.error = Some(error); }); }
                    let interval = backend.view.lock().unwrap_or_else(|e| e.into_inner()).interval_minutes;
                    if interval_changed { schedule.interval(Instant::now(), interval, jitter()); }
                    continue;
                }
            }
            _ = notify.notified() => (),
            _ = tokio::time::sleep(Duration::from_secs(1)) => (),
        }
        if stopped.load(Ordering::Acquire) {
            break;
        }
        if let Err(error) = backend.refresh() {
            if let Some(reply) = recheck_reply {
                let _ = reply.send(Err(error.clone()));
            }
            publish(&backend.app, &backend.view, |v| {
                v.state = "unavailable".into();
                v.error = Some(error);
            });
            continue;
        }
        let connected = backend
            .view
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .folder_id
            .is_some();
        if !connected {
            manual.store(false, Ordering::Release);
            if let Some(reply) = recheck_reply {
                let _ = reply.send(Err("Google Drive dataset is not connected".into()));
            }
            continue;
        }
        let Some(upload) = schedule.due(Instant::now(), manual.load(Ordering::Acquire)) else {
            continue;
        };
        running.store(true, Ordering::Release);
        cancellation.borrow_and_update();
        if stopped.load(Ordering::Acquire) {
            running.store(false, Ordering::Release);
            break;
        }
        publish(&backend.app, &backend.view, |v| {
            v.state = "syncing".into();
            v.error = None;
        });
        let started = timestamp();
        let _admission = match backend.maintenance.admit() {
            Ok(admission) => admission,
            Err(error) => {
                running.store(false, Ordering::Release);
                if let Some(reply) = recheck_reply {
                    let _ = reply.send(Err(error.clone()));
                }
                publish(&backend.app, &backend.view, |v| {
                    v.state = "unavailable".into();
                    v.error = Some(error);
                });
                continue;
            }
        };
        if recheck_reply.is_some() {
            if let Err(error) = backend.db.execute(
                "DELETE FROM app_metadata WHERE key LIKE 'sync-drive-inventory:%'",
                [],
            ) {
                running.store(false, Ordering::Release);
                if let Some(reply) = recheck_reply {
                    let _ = reply.send(Err(error.to_string()));
                }
                publish(&backend.app, &backend.view, |v| {
                    v.state = "unavailable".into();
                    v.error = Some(error.to_string());
                });
                continue;
            }
        }
        let result = match backend.bound() {
            Ok(remote) => native_cycle(&mut backend.db, &remote, upload, &mut cancellation).await,
            Err(error) => Err(error),
        };
        running.store(false, Ordering::Release);
        manual.store(false, Ordering::Release);
        if stopped.load(Ordering::Acquire) {
            break;
        }
        let success = result.as_ref().is_ok_and(|r| {
            !matches!(
                r.status,
                storage::SyncStatus::Quarantined | storage::SyncStatus::WaitingForCompleteBatch
            )
        });
        schedule.completed(Instant::now(), upload, success, jitter());
        let report = result.as_ref().ok();
        let mut error = result.as_ref().err().cloned();
        let (delay, failures) = schedule.retry(Instant::now());
        let at = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).timestamp();
        let mut timers = vec![
            (
                "sync-retry-at",
                if delay > 0 { at + delay as i64 + 1 } else { 0 },
            ),
            ("sync-failures", i64::from(failures)),
        ];
        if upload {
            timers.push(("sync-last-upload", at));
        }
        for (key, value) in timers {
            if let Err(timer_error) = backend.db.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key,value.to_string()]) {
                append_error(&mut error, format!("Could not retain sync retry timer: {timer_error}"));
            }
        }
        let state = report.map_or_else(
            || persisted_failure_state(&backend.db, error.as_deref().unwrap_or("")),
            |r| status_name(r.status),
        );
        if let Err(status_error) = backend
            .db
            .execute("UPDATE sync_state SET status=?1 WHERE id=1", [state])
        {
            append_error(
                &mut error,
                format!("Could not retain sync status: {status_error}"),
            );
            publish(&backend.app, &backend.view, |v| {
                v.state = "unavailable".into();
                v.error = error.clone();
            });
            if let Some(reply) = recheck_reply {
                let _ = reply.send(Err(error.unwrap_or_default()));
            }
            continue;
        }
        if let Err(history_error) = backend.db.execute("INSERT INTO sync_cycle_history(started_at,finished_at,status,applied,published,pending,error) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![started,timestamp(),state,report.map_or(0, |r| r.applied as i64),report.map_or(0, |r| r.published as i64),report.map_or(0, |r| r.pending as i64),error]) {
            append_error(&mut error, format!("Could not retain sync history: {history_error}"));
        }
        if success {
            if let Err(anomaly_error) = backend.db.execute("DELETE FROM sync_media_anomalies", []) {
                append_error(
                    &mut error,
                    format!("Could not clear repaired media anomalies: {anomaly_error}"),
                );
            }
        } else if let Some(detail) = report.and_then(|r| r.detail.as_ref()) {
            if let Err(anomaly_error) = retain_anomaly(&backend.database, "dataset", detail) {
                append_error(&mut error, anomaly_error);
            }
        }
        if let Err(refresh_error) = backend.refresh() {
            append_error(
                &mut error,
                format!("Could not refresh sync status: {refresh_error}"),
            );
            if let Some(reply) = recheck_reply {
                let _ = reply.send(Err(error.clone().unwrap_or_default()));
            }
            publish(&backend.app, &backend.view, |v| {
                v.state = "unavailable".into();
                v.error = error;
            });
            continue;
        }
        publish(&backend.app, &backend.view, |v| {
            v.state = if error.is_some() && result.is_ok() {
                "unavailable"
            } else {
                state
            }
            .into();
            v.report = report.cloned();
            v.error = error.clone();
        });
        if let Some(reply) = recheck_reply {
            let result = if let Some(error) = error {
                Err(error)
            } else {
                result
            };
            let _ = reply.send(result.map(|_| {
                SyncResponse::Status(
                    backend
                        .view
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone(),
                )
            }));
        }
        if success {
            if let Some(tasks) = backend.app.try_state::<crate::speech_tasks::SpeechTasks>() {
                if let Err(error) = tasks.wake() {
                    publish(&backend.app, &backend.view, |v| v.error = Some(error));
                }
            }
        }
    }
}

fn jitter() -> u64 {
    let mut bytes = [0_u8; 1];
    if getrandom::fill(&mut bytes).is_ok() {
        u64::from(bytes[0] % 16)
    } else {
        0
    }
}
fn timestamp() -> String {
    chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).to_rfc3339()
}

struct DurableDrive {
    store: GoogleDriveStore,
    folder: String,
    database: PathBuf,
}

#[derive(Deserialize, Serialize)]
struct DriveInventory {
    objects: Vec<wire::RemoteObject>,
    token: String,
    #[serde(default)]
    rescanned_at: Option<i64>,
}

fn rescan_due(inventory: &DriveInventory, now: i64) -> bool {
    inventory
        .rescanned_at
        .is_none_or(|at| now < at || now.saturating_sub(at) >= 86_400)
}

fn update_inventory(objects: &mut Vec<wire::RemoteObject>, page: &crate::google_drive::ChangePage) {
    if page.rescanned {
        objects.clear();
    }
    objects.retain(|object| {
        !page.removed_ids.contains(&object.object_id)
            && !page
                .objects
                .iter()
                .any(|changed| changed.object_id == object.object_id)
    });
    objects.extend(page.objects.iter().cloned());
}

fn retain_anomaly(database: &Path, path: &str, reason: &str) -> Result<(), String> {
    let db = crate::vocabulary::open(&DatabasePath(database.to_owned()))?;
    db.execute("INSERT INTO sync_media_anomalies(path,reason) VALUES(?1,?2) ON CONFLICT(path) DO UPDATE SET reason=excluded.reason", params![path,reason]).map_err(|e| e.to_string())?;
    Ok(())
}

impl wire::RemoteSyncStore for DurableDrive {
    type Error = DurableError;
    async fn list(
        &self,
        prefix: &str,
        _cursor: Option<&str>,
    ) -> Result<wire::RemotePage, Self::Error> {
        let db = crate::vocabulary::open(&DatabasePath(self.database.clone()))
            .map_err(DurableError::Storage)?;
        let key = format!("sync-drive-inventory:{}", self.folder);
        let json: Option<String> = db
            .query_row("SELECT value FROM app_metadata WHERE key=?1", [&key], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        let cache: Option<DriveInventory> = json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).timestamp();
        let (mut objects, mut cursor, mut rescanned_at) = match cache {
            Some(cache) if !rescan_due(&cache, now) => {
                (cache.objects, Some(cache.token), cache.rescanned_at)
            }
            _ => (Vec::new(), None, None),
        };
        let token = loop {
            let page = self.store.changes(cursor.as_deref()).await?;
            if page.rescanned {
                rescanned_at = Some(now);
            }
            update_inventory(&mut objects, &page);
            if let Some(token) = page.new_start_page_token {
                break token;
            }
            cursor = page.next_page_token;
        };
        let inventory = DriveInventory {
            objects,
            token,
            rescanned_at,
        };
        let json =
            serde_json::to_string(&inventory).map_err(|e| DurableError::Storage(e.to_string()))?;
        let tx = db
            .unchecked_transaction()
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        tx.execute("INSERT INTO app_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key,json]).map_err(|e| DurableError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE sync_state SET drive_changes_page_token=?1 WHERE id=1 AND drive_folder_id=?2",
            params![inventory.token, self.folder],
        )
        .map_err(|e| DurableError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| DurableError::Storage(e.to_string()))?;
        Ok(wire::RemotePage {
            objects: inventory
                .objects
                .into_iter()
                .filter(|object| object.path.starts_with(prefix))
                .collect(),
            next_cursor: None,
        })
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, Self::Error> {
        let result = self.store.get(path, max).await;
        if matches!(result, Err(DriveError::Conflict | DriveError::NotFound)) {
            retain_anomaly(
                &self.database,
                path,
                &result
                    .as_ref()
                    .err()
                    .expect("Error was matched")
                    .to_string(),
            )
            .map_err(|retain| {
                DurableError::Storage(format!(
                    "{}; could not retain media anomaly: {retain}",
                    result.as_ref().err().expect("Error was matched")
                ))
            })?;
        }
        result.map_err(Into::into)
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, Self::Error> {
        let existing = {
            let db = crate::vocabulary::open(&DatabasePath(self.database.clone()))
                .map_err(DurableError::Storage)?;
            db.query_row(
                "SELECT file_id FROM sync_upload_ids WHERE folder_id=?1 AND path=?2",
                params![self.folder, path],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| DurableError::Storage(e.to_string()))?
        };
        let id = if let Some(id) = existing {
            id
        } else {
            let id = self.store.generate_id().await?;
            let db = crate::vocabulary::open(&DatabasePath(self.database.clone()))
                .map_err(DurableError::Storage)?;
            db.execute(
                "INSERT INTO sync_upload_ids(folder_id,path,file_id) VALUES(?1,?2,?3)",
                params![self.folder, path, id],
            )
            .map_err(|e| DurableError::Storage(e.to_string()))?;
            if path.starts_with("commits/") {
                db.execute("UPDATE sync_batches SET commit_drive_file_id=?1 WHERE 'commits/'||commit_id||'.json'=?2", params![id,path]).map_err(|e| DurableError::Storage(e.to_string()))?;
            } else {
                db.execute("UPDATE sync_batches SET drive_file_id=?1 WHERE batch_id IN (SELECT b.batch_id FROM sync_batches b,json_each(b.manifest_json,'$.objects') o WHERE json_extract(o.value,'$.path')=?2)", params![id,path]).map_err(|e| DurableError::Storage(e.to_string()))?;
            }
            id
        };
        let result = self.store.put_reserved(path, bytes, &id).await;
        if matches!(result, Err(DriveError::Conflict)) {
            retain_anomaly(
                &self.database,
                path,
                "Google Drive immutable object differs",
            )
            .map_err(|retain| DurableError::Storage(format!("Google Drive immutable object differs; could not retain media anomaly: {retain}")))?;
        }
        result.map_err(Into::into)
    }
}

#[derive(Debug)]
enum DurableError {
    Drive(DriveError),
    Storage(String),
}
impl From<DriveError> for DurableError {
    fn from(e: DriveError) -> Self {
        Self::Drive(e)
    }
}
impl std::fmt::Display for DurableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Drive(e) => write!(f, "{e}"),
            Self::Storage(e) => write!(f, "Native sync storage failed: {e}"),
        }
    }
}
impl std::error::Error for DurableError {}

pub(crate) async fn native_cycle<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    upload: bool,
    cancellation: &mut watch::Receiver<u64>,
) -> Result<storage::SyncReport, String> {
    tokio::select! {
        biased;
        _ = cancellation.changed() => Err("sync_cancelled".into()),
        result = storage::synchronize_with_upload(db, remote, upload) => result.map_err(|e| retain_sync_error(db,e)),
    }
}

#[cfg(test)]
mod tests;
