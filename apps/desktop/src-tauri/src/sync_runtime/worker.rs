use super::{
    Envelope, RepairChoice, SyncAction, SyncResponse,
    connection::{Backend, set_metadata},
    drive::retain_anomaly,
    publish,
    state::{
        SyncFailure, SyncState, append_error, persisted_failure_state, retain_sync_error,
        status_name,
    },
};
use crate::sync_schedule::Schedule;
use lexique_storage as storage;
use lexique_sync as wire;
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::Manager;
use tokio::sync::{Notify, mpsc, watch};

const LAST_UPLOAD: &str = "sync-last-upload";
const RETRY_AT: &str = "sync-retry-at";
const FAILURES: &str = "sync-failures";
type CycleReply = tokio::sync::oneshot::Sender<Result<SyncResponse, SyncFailure>>;

impl Backend {
    fn unavailable(&self, error: SyncFailure, reply: Option<CycleReply>) {
        if let Some(reply) = reply {
            let _ = reply.send(Err(error.clone()));
        }
        publish(&self.app, &self.view, |v| {
            v.state = SyncState::Unavailable;
            v.error = Some(error.to_string());
        });
    }

    fn retain_cycle_result(
        &self,
        schedule: &Schedule,
        upload: bool,
        success: bool,
        started: &str,
        result: &Result<storage::SyncReport, SyncFailure>,
    ) -> Result<(SyncState, Option<SyncFailure>), SyncFailure> {
        let report = result.as_ref().ok();
        let mut error = result.as_ref().err().cloned();
        let (delay, failures) = schedule.retry(Instant::now());
        let at = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).timestamp();
        let mut timers = vec![
            (RETRY_AT, if delay > 0 { at + delay as i64 + 1 } else { 0 }),
            (FAILURES, i64::from(failures)),
        ];
        if upload {
            timers.push((LAST_UPLOAD, at));
        }
        for (key, value) in timers {
            if let Err(timer_error) = set_metadata(&self.db, key, &value.to_string()) {
                append_error(
                    &mut error,
                    format!("Could not retain sync retry timer: {timer_error}"),
                );
            }
        }
        let state = report.map_or_else(
            || {
                error.as_mut().map_or(
                    SyncState::Unavailable,
                    |error| match persisted_failure_state(&self.db, error) {
                        Ok(state) => state,
                        Err(read) => {
                            *error = read;
                            SyncState::Unavailable
                        }
                    },
                )
            },
            |r| status_name(r.status),
        );
        if let Err(status_error) = self.db.execute(
            "UPDATE sync_state SET status=?1 WHERE id=1",
            [state.as_str()],
        ) {
            append_error(
                &mut error,
                format!("Could not retain sync status: {status_error}"),
            );
            return Err(
                error.unwrap_or_else(|| SyncFailure::unavailable("Sync status unavailable"))
            );
        }
        if let Err(history_error) = self.db.execute("INSERT INTO sync_cycle_history(started_at,finished_at,status,applied,published,pending,error) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![started,timestamp(),state.as_str(),report.map_or(0, |r| r.applied as i64),report.map_or(0, |r| r.published as i64),report.map_or(0, |r| r.pending as i64),error.as_ref().map(ToString::to_string)]) {
            append_error(&mut error, format!("Could not retain sync history: {history_error}"));
        }
        if success {
            if let Err(anomaly_error) = self.db.execute("DELETE FROM sync_media_anomalies", []) {
                append_error(
                    &mut error,
                    format!("Could not clear repaired media anomalies: {anomaly_error}"),
                );
            }
        } else if let Some(detail) = report.and_then(|r| r.detail.as_ref()) {
            if let Err(anomaly_error) = retain_anomaly(&self.database, "dataset", detail) {
                append_error(&mut error, anomaly_error);
            }
        }
        Ok((state, error))
    }

    fn complete_cycle(
        &self,
        schedule: &Schedule,
        upload: bool,
        success: bool,
        started: &str,
        result: Result<storage::SyncReport, SyncFailure>,
        recheck_reply: Option<CycleReply>,
    ) {
        let report = result.as_ref().ok();
        let (state, mut error) =
            match self.retain_cycle_result(schedule, upload, success, started, &result) {
                Ok(retained) => retained,
                Err(error) => {
                    self.unavailable(error, recheck_reply);
                    return;
                }
            };
        if let Err(refresh_error) = self.refresh() {
            append_error(
                &mut error,
                format!("Could not refresh sync status: {refresh_error}"),
            );
            self.unavailable(
                error.unwrap_or_else(|| SyncFailure::unavailable("Sync status unavailable")),
                recheck_reply,
            );
            return;
        }
        publish(&self.app, &self.view, |v| {
            v.state = if error.is_some() && result.is_ok() {
                SyncState::Unavailable
            } else {
                state
            };
            v.report = report.cloned();
            v.error = error.as_ref().map(ToString::to_string);
        });
        if let Some(reply) = recheck_reply {
            let result = if let Some(error) = error {
                Err(error)
            } else {
                result
            };
            let _ = reply.send(result.map(|_| {
                SyncResponse::Status(self.view.lock().unwrap_or_else(|e| e.into_inner()).clone())
            }));
        }
        if success {
            if let Some(tasks) = self.app.try_state::<crate::speech_tasks::SpeechTasks>() {
                if let Err(error) = tasks.wake() {
                    publish(&self.app, &self.view, |v| v.error = Some(error));
                }
            }
        }
    }
}

pub(super) struct Coordination {
    pub(super) cancellation: watch::Receiver<u64>,
    pub(super) manual: Arc<AtomicBool>,
    pub(super) running: Arc<AtomicBool>,
    pub(super) stopped: Arc<AtomicBool>,
    pub(super) notify: Arc<Notify>,
}

pub(super) async fn worker(
    mut backend: Backend,
    mut receiver: mpsc::Receiver<Envelope>,
    coordination: Coordination,
) {
    let Coordination {
        mut cancellation,
        manual,
        running,
        stopped,
        notify,
    } = coordination;
    let initial = backend
        .view
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .interval_minutes;
    let now = Instant::now();
    let mut schedule = Schedule::new(now, initial);
    let timers = (|| -> Result<_, SyncFailure> {
        let read = |key| -> Result<i64, SyncFailure> {
            backend
                .db
                .query_row(
                    "SELECT CAST(value AS INTEGER) FROM app_metadata WHERE key=?1",
                    [key],
                    |r| r.get(0),
                )
                .optional()
                .map(|v| v.unwrap_or(0))
                .map_err(SyncFailure::from)
        };
        Ok((read(LAST_UPLOAD)?, read(RETRY_AT)?, read(FAILURES)?))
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
            backend.unavailable(error, None);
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
                backend.unavailable(error.into(), None);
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
                    let _ = reply.send(Err(SyncFailure::cancelled()));
                    continue;
                }
                let admission = super::state::cleanup_pending(&backend.db)
                    .and_then(|pending| action.check_cleanup_pending(pending));
                if let Err(error) = admission {
                    let _ = reply.send(Err(error));
                    continue;
                }
                if matches!(action, SyncAction::Repair { choice: RepairChoice::Recheck }) {
                    recheck_reply = Some(reply); manual.store(true, Ordering::Release);
                } else {
                    let interval_changed = matches!(action, SyncAction::Interval { .. });
                    cancellation.borrow_and_update();
                    if stopped.load(Ordering::Acquire) { let _ = reply.send(Err(SyncFailure::cancelled())); break; }
                    let result = if matches!(action, SyncAction::OAuthStart {}) {
                        let _ = reply.send(Ok(SyncResponse::Accepted { started: true }));
                        publish(&backend.app, &backend.view, |v| { v.state = SyncState::Authorizing; v.error = None; });
                        tokio::select! { biased; _ = cancellation.changed() => Err(SyncFailure::cancelled()), result = backend.authorize(&stopped) => result }
                    } else {
                        let result = tokio::select! { biased; _ = cancellation.changed() => Err(SyncFailure::cancelled()), result = backend.perform(action, &stopped) => result };
                        let failure = result.as_ref().err().cloned();
                        let _ = reply.send(result);
                        failure.map_or(Ok(()), Err)
                    };
                    if let Err(error) = result {
                        let (state, error) = match persisted_failure_state(&backend.db, &error) {
                            Ok(state) => (state, error),
                            Err(read) => (SyncState::Unavailable, read),
                        };
                        publish(&backend.app, &backend.view, |v| { v.state = state; v.error = Some(error.to_string()); });
                    }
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
            backend.unavailable(error, recheck_reply);
            continue;
        }
        let connected = backend
            .view
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if !connected.can_sync() {
            manual.store(false, Ordering::Release);
            if let Some(reply) = recheck_reply {
                let error = SyncAction::Manual {}
                    .check_cleanup_pending(connected.cleanup_pending)
                    .err()
                    .unwrap_or_else(|| "Google Drive dataset is not connected".into());
                let _ = reply.send(Err(error));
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
            v.state = SyncState::Syncing;
            v.error = None;
        });
        let started = timestamp();
        let _admission = match backend.maintenance.admit() {
            Ok(admission) => admission,
            Err(error) => {
                running.store(false, Ordering::Release);
                backend.unavailable(error.into(), recheck_reply);
                continue;
            }
        };
        if recheck_reply.is_some() {
            if let Err(error) = super::drive::clear_inventory(&backend.db) {
                running.store(false, Ordering::Release);
                backend.unavailable(error.into(), recheck_reply);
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
        backend.complete_cycle(&schedule, upload, success, &started, result, recheck_reply);
    }
}

pub(super) fn jitter() -> u64 {
    let mut bytes = [0_u8; 1];
    if getrandom::fill(&mut bytes).is_ok() {
        u64::from(bytes[0] % 16)
    } else {
        0
    }
}
pub(super) fn timestamp() -> String {
    chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).to_rfc3339()
}

pub(crate) async fn native_cycle<R: wire::RemoteSyncStore>(
    db: &mut Connection,
    remote: &R,
    upload: bool,
    cancellation: &mut watch::Receiver<u64>,
) -> Result<storage::SyncReport, SyncFailure>
where
    R::Error: Into<SyncFailure>,
{
    tokio::select! {
        biased;
        _ = cancellation.changed() => Err(SyncFailure::cancelled()),
        result = storage::synchronize_with_upload(db, remote, upload) => result.map_err(|e| retain_sync_error(db,e)),
    }
}
