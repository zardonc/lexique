use super::{
    Envelope, RepairChoice, SyncAction, SyncResponse,
    connection::Backend,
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

pub(super) async fn worker(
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
                v.state = SyncState::Unavailable;
                v.error = Some(error.to_string());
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
                    v.state = SyncState::Unavailable;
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
                    let _ = reply.send(Err(SyncFailure::cancelled()));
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
                    if let Err(error) = result { publish(&backend.app, &backend.view, |v| { v.state = persisted_failure_state(&backend.db, &error); v.error = Some(error.to_string()); }); }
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
                v.state = SyncState::Unavailable;
                v.error = Some(error.to_string());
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
            v.state = SyncState::Syncing;
            v.error = None;
        });
        let started = timestamp();
        let _admission = match backend.maintenance.admit() {
            Ok(admission) => admission,
            Err(error) => {
                running.store(false, Ordering::Release);
                if let Some(reply) = recheck_reply {
                    let _ = reply.send(Err(error.clone().into()));
                }
                publish(&backend.app, &backend.view, |v| {
                    v.state = SyncState::Unavailable;
                    v.error = Some(error.to_string());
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
                let error = SyncFailure::from(error);
                if let Some(reply) = recheck_reply {
                    let _ = reply.send(Err(error.clone()));
                }
                publish(&backend.app, &backend.view, |v| {
                    v.state = SyncState::Unavailable;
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
            || {
                error.as_ref().map_or(SyncState::Unavailable, |error| {
                    persisted_failure_state(&backend.db, error)
                })
            },
            |r| status_name(r.status),
        );
        if let Err(status_error) = backend.db.execute(
            "UPDATE sync_state SET status=?1 WHERE id=1",
            [state.as_str()],
        ) {
            append_error(
                &mut error,
                format!("Could not retain sync status: {status_error}"),
            );
            publish(&backend.app, &backend.view, |v| {
                v.state = SyncState::Unavailable;
                v.error = error.as_ref().map(ToString::to_string);
            });
            if let Some(reply) = recheck_reply {
                let _ =
                    reply.send(Err(error.unwrap_or_else(|| {
                        SyncFailure::unavailable("Sync status unavailable")
                    })));
            }
            continue;
        }
        if let Err(history_error) = backend.db.execute("INSERT INTO sync_cycle_history(started_at,finished_at,status,applied,published,pending,error) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![started,timestamp(),state.as_str(),report.map_or(0, |r| r.applied as i64),report.map_or(0, |r| r.published as i64),report.map_or(0, |r| r.pending as i64),error.as_ref().map(ToString::to_string)]) {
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
                let _ = reply.send(Err(error
                    .clone()
                    .unwrap_or_else(|| SyncFailure::unavailable("Sync status unavailable"))));
            }
            publish(&backend.app, &backend.view, |v| {
                v.state = SyncState::Unavailable;
                v.error = error.map(|error| error.to_string());
            });
            continue;
        }
        publish(&backend.app, &backend.view, |v| {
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
