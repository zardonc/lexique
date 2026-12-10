use crate::{
    google_drive::OAuthConfig, maintenance::MaintenanceCoordinator, vocabulary::DatabasePath,
};
use lexique_storage as storage;
use lexique_sync as wire;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, State};
use tokio::sync::{Notify, mpsc, oneshot, watch};

mod commands;
mod connection;
mod credentials;
mod drive;
mod state;
mod worker;

const ACCOUNT_EMAIL: &str = "sync-account-email";

use connection::Backend;
pub(crate) use connection::connection_root;
use credentials::{external_markers, installation, load_client, native_credentials};
use state::{SyncFailure, SyncState, SyncView, read_view};
use worker::worker;

#[derive(Deserialize)]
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
        client_secret: Option<String>,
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
            Self::Client {
                client_id,
                client_secret,
            } => match (client_id, client_secret) {
                (Some(id), Some(secret)) => {
                    OAuthConfig::settings(id.clone(), secret.clone()).is_ok()
                }
                (None, None) => true,
                _ => false,
            },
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
    Datasets(Vec<crate::google_drive::DatasetRoot>),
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
    reply: oneshot::Sender<Result<SyncResponse, SyncFailure>>,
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
                        v.state = SyncState::Unavailable;
                        v.error = Some(error.to_string());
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
        receive
            .await
            .map_err(|_| "Sync worker unavailable")?
            .map_err(Into::into)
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

#[cfg(test)]
mod tests;
