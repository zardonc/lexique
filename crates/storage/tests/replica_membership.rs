use lexique_storage::*;
use lexique_sync as wire;
use rusqlite::Connection;
use std::{
    collections::BTreeMap,
    future::Future,
    pin::pin,
    sync::Mutex,
    task::{Context, Poll, Waker},
};

#[path = "fixtures/database.rs"]
mod database;

#[derive(Default)]
struct Cloud {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    fail_path: Mutex<Option<String>>,
    fail_get: Mutex<Option<String>>,
    lose_put_response: Mutex<Option<String>>,
}
impl wire::RemoteSyncStore for Cloud {
    type Error = std::io::Error;
    async fn list(&self, prefix: &str, _: Option<&str>) -> Result<wire::RemotePage, Self::Error> {
        Ok(wire::RemotePage {
            objects: self
                .files
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _)| p.starts_with(prefix))
                .map(|(p, b)| wire::RemoteObject {
                    path: p.clone(),
                    object_id: p.clone(),
                    bytes: wire::Counter(b.len() as u64),
                })
                .collect(),
            next_cursor: None,
        })
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, Self::Error> {
        if self
            .fail_get
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|p| path.starts_with(p))
        {
            return Err(std::io::ErrorKind::ConnectionReset.into());
        }
        let bytes = self
            .files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or(std::io::ErrorKind::NotFound)?;
        if bytes.len() > max {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(bytes)
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, Self::Error> {
        if self
            .fail_path
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|p| path.starts_with(p))
        {
            return Err(std::io::ErrorKind::ConnectionReset.into());
        }
        let mut files = self.files.lock().unwrap();
        if let Some(old) = files.get(path) {
            if old != bytes {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            return Ok(wire::PutOutcome::AlreadyPresent);
        }
        files.insert(path.into(), bytes.into());
        let mut lost = self.lose_put_response.lock().unwrap();
        if lost.as_ref().is_some_and(|prefix| path.starts_with(prefix)) {
            *lost = None;
            return Err(std::io::ErrorKind::ConnectionReset.into());
        }
        Ok(wire::PutOutcome::Created)
    }
}
fn run<T>(future: impl Future<Output = T>) -> T {
    let mut cx = Context::from_waker(Waker::noop());
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            return value;
        }
    }
}
fn db() -> Connection {
    database::open()
}
fn acks(cloud: &Cloud) -> Vec<wire::ReplicaAck> {
    cloud
        .files
        .lock()
        .unwrap()
        .iter()
        .filter(|(p, _)| p.starts_with("acks/"))
        .map(|(_, b)| wire::decode_current_json(b.as_slice()).unwrap())
        .collect()
}

#[test]
fn acknowledgment_requires_a_durably_installed_checkpoint_and_covered_state() {
    let cloud = Cloud::default();
    let mut owner = db();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let published = acks(&cloud);
    assert_eq!(published.len(), 1);
    let checkpoint = export_sync_checkpoint(&mut owner, &published[0].checkpoint_id).unwrap();
    let wire::SnapshotRecord::Header(header) = &checkpoint[0] else {
        panic!("checkpoint header")
    };
    assert_eq!(published[0].covered_frontier, header.covered_frontier);
    #[cfg(target_os = "macos")]
    assert_eq!(published[0].platform, wire::ReplicaPlatform::Macos);
    #[cfg(not(target_os = "macos"))]
    assert_eq!(published[0].platform, wire::ReplicaPlatform::Windows);
}

fn join(owner: &Connection, cloud: &Cloud) -> Connection {
    let mut other = db();
    let state = sync_state(owner).unwrap();
    bind_sync_dataset(&mut other, &state.dataset_id, state.epoch).unwrap();
    let joined = run(synchronize(&mut other, cloud)).unwrap();
    assert_eq!(
        joined.status,
        SyncStatus::UpToDate,
        "{joined:?} {:?}",
        sync_conflicts(&other).unwrap()
    );
    other
}

#[test]
fn retired_replica_rejoins_with_a_backup_and_new_identity_without_replaying_old_outbox() {
    for provider in [
        wire::SyncProvider::GoogleDrive,
        wire::SyncProvider::OneDrive,
    ] {
        for choice in [FirstConnectChoice::Merge, FirstConnectChoice::ReplaceLocal] {
            let cloud = Cloud::default();
            let mut a = db();
            a.execute("UPDATE sync_state SET provider=?1", [provider.as_str()])
                .unwrap();
            create_category(&a, "shared").unwrap();
            let removed = create_category(&a, "removed before rejoin").unwrap();
            delete_category(&a, removed.id).unwrap();
            let grammar = save_grammar(
                &a,
                &GrammarSaveRequest {
                    operation: "grammar-baseline".into(),
                    id: None,
                    revision: None,
                    title: "Passé composé".into(),
                    body: "être".into(),
                    category_ids: vec![],
                },
                100,
            )
            .unwrap()
            .record;
            let grammar = save_grammar_card(
                &a,
                &GrammarCardRequest {
                    operation: "grammar-card".into(),
                    id: grammar.id,
                    revision: grammar.revision,
                    question: "Auxiliaire ?".into(),
                    answer: "être".into(),
                },
                101,
            )
            .unwrap()
            .record;
            run(synchronize(&mut a, &cloud)).unwrap();
            let mut b = join(&a, &cloud);
            let mut c = join(&a, &cloud);
            let old = sync_state(&c).unwrap();
            let card = grammar.card.unwrap().id;
            let progress = review_progress(&c, card).unwrap();
            rate_card(
                &mut c,
                &RatingRequest {
                    operation: "offline-rating".into(),
                    card_id: card,
                    expected_revision: progress.revision,
                    rating: Rating::Good,
                    now: 1_800_000_100,
                    timezone: "Europe/Paris".into(),
                },
            )
            .unwrap();
            undo_rating(&mut c, "offline-undo", "offline-rating").unwrap();
            let restored = review_progress(&c, card).unwrap();
            rate_card(
                &mut c,
                &RatingRequest {
                    operation: "offline-after-undo".into(),
                    card_id: card,
                    expected_revision: restored.revision,
                    rating: Rating::Good,
                    now: 1_800_000_101,
                    timezone: "Europe/Paris".into(),
                },
            )
            .unwrap();
            let saved_progress =
                serde_json::to_value(review_progress(&c, card).unwrap().card).unwrap();
            create_category(&c, "late local").unwrap();
            let pending = sync_outbox(&c).unwrap();
            run(retire_sync_replica(&mut b, &cloud, &old.replica_id, true)).unwrap();
            let files = cloud.files.lock().unwrap().clone();
            assert_eq!(
                run(synchronize(&mut c, &cloud)).unwrap().status,
                SyncStatus::ReplicaRetired
            );
            assert_eq!(*cloud.files.lock().unwrap(), files);
            assert_eq!(sync_outbox(&c).unwrap(), pending);
            let backed_up = std::cell::Cell::new(false);
            let report = run(connect_sync_dataset(&mut c, &cloud, choice, |snapshot| {
                assert_eq!(snapshot.categories.len(), 2);
                backed_up.set(true);
                Ok(())
            }))
            .unwrap();
            assert!(
                backed_up.get(),
                "both explicit choices require a complete backup"
            );
            assert_eq!(report.status, SyncStatus::UpToDate);
            let rejoined = sync_state(&c).unwrap();
            assert_ne!(rejoined.replica_id, old.replica_id);
            assert_eq!(rejoined.epoch, 2);
            assert_eq!(
                sync_dataset_summary(&c).unwrap().categories,
                if choice == FirstConnectChoice::Merge {
                    2
                } else {
                    1
                }
            );
            assert!(sync_outbox(&c).unwrap().is_empty());
            if choice == FirstConnectChoice::Merge {
                let exported = export_learning_snapshot(&mut c, 1_800_000_200).unwrap();
                assert_eq!(
                    serde_json::to_value(review_progress(&c, card).unwrap().card).unwrap(),
                    saved_progress
                );
                assert_eq!(exported.ratings.len(), 2);
                let learning = exported.sync_learning.unwrap();
                assert!(learning.history.iter().any(|r| matches!(&r.record, wire::SnapshotRecord::Rating(r) if r.replica_id == old.replica_id)));
                assert!(learning.history.iter().any(|r| matches!(&r.record, wire::SnapshotRecord::Undo(r) if r.replica_id == old.replica_id)));
                assert!(
                    learning
                        .tombstones
                        .iter()
                        .any(|r| r.entity_kind == wire::EntityKind::Category)
                );
            }
            assert!(
                !cloud
                    .files
                    .lock()
                    .unwrap()
                    .keys()
                    .any(|p| p.starts_with(&format!("oplogs/{}/", old.replica_id)))
            );
            let caught = run(synchronize(&mut a, &cloud)).unwrap();
            assert_eq!(
                caught.status,
                SyncStatus::UpToDate,
                "{caught:?} {:?}",
                sync_conflicts(&a).unwrap()
            );
            assert_eq!(
                sync_dataset_summary(&a).unwrap().categories,
                sync_dataset_summary(&c).unwrap().categories
            );
        }
    }
}

#[test]
fn failed_reconfiguration_preserves_the_old_sqlite_library_outbox_and_isolation_after_reopen() {
    for choice in [FirstConnectChoice::Merge, FirstConnectChoice::ReplaceLocal] {
        let cloud = Cloud::default();
        let mut a = db();
        run(synchronize(&mut a, &cloud)).unwrap();
        let mut b = join(&a, &cloud);
        let c = join(&a, &cloud);
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/issue-292/reopen");
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join(format!("{}.sqlite", sync_state(&c).unwrap().replica_id));
        let mut local = Connection::open(&path).unwrap();
        rusqlite::backup::Backup::new(&c, &mut local)
            .unwrap()
            .run_to_completion(128, std::time::Duration::ZERO, None)
            .unwrap();
        drop(c);
        create_category(&local, "offline pending").unwrap();
        let old = sync_state(&local).unwrap();
        let pending = sync_outbox(&local).unwrap();
        run(retire_sync_replica(&mut b, &cloud, &old.replica_id, true)).unwrap();
        assert_eq!(
            run(synchronize(&mut local, &cloud)).unwrap().status,
            SyncStatus::ReplicaRetired
        );
        let original =
            serde_json::to_value(export_learning_snapshot(&mut local, 1_800_000_200).unwrap())
                .unwrap();
        for fault in ["backup", "download", "transaction", "publication"] {
            if fault == "download" {
                *cloud.fail_get.lock().unwrap() = Some("snapshots/".into());
            }
            if fault == "publication" {
                *cloud.fail_path.lock().unwrap() = Some("commits/".into());
            }
            if fault == "transaction" {
                if choice == FirstConnectChoice::Merge {
                    local.execute_batch("CREATE TRIGGER rejoin_abort BEFORE UPDATE OF replica_id ON sync_state BEGIN SELECT RAISE(ABORT,'injected rejoin transaction abort'); END").unwrap();
                } else {
                    local.execute_batch("BEGIN IMMEDIATE").unwrap();
                }
            }
            let result = run(connect_sync_dataset(&mut local, &cloud, choice, |_| {
                if fault == "backup" {
                    Err(StorageError::Invalid("Backup was cancelled".into()))
                } else {
                    Ok(())
                }
            }));
            assert!(result.is_err(), "{fault}");
            if fault == "transaction" {
                if choice == FirstConnectChoice::Merge {
                    local.execute_batch("DROP TRIGGER rejoin_abort").unwrap();
                } else {
                    local.execute_batch("ROLLBACK").unwrap();
                }
            }
            *cloud.fail_get.lock().unwrap() = None;
            *cloud.fail_path.lock().unwrap() = None;
            drop(local);
            local = Connection::open(&path).unwrap();
            initialize(&local).unwrap();
            assert_eq!(
                sync_state(&local).unwrap().replica_id,
                old.replica_id,
                "{fault}"
            );
            assert_eq!(sync_outbox(&local).unwrap(), pending, "{fault}");
            assert_eq!(
                serde_json::to_value(export_learning_snapshot(&mut local, 1_800_000_200).unwrap())
                    .unwrap(),
                original,
                "{fault}"
            );
            let published = cloud.files.lock().unwrap().clone();
            assert_eq!(
                run(synchronize(&mut local, &cloud)).unwrap().status,
                SyncStatus::ReplicaRetired
            );
            assert_eq!(*cloud.files.lock().unwrap(), published);
        }
        assert_eq!(
            run(connect_sync_dataset(&mut local, &cloud, choice, |_| Ok(())))
                .unwrap()
                .status,
            SyncStatus::UpToDate
        );
        assert_ne!(sync_state(&local).unwrap().replica_id, old.replica_id);
    }
}

#[test]
fn ghost_browser_retirement_keeps_long_offline_members_and_old_sequences_out_of_the_new_epoch() {
    for provider in [
        wire::SyncProvider::GoogleDrive,
        wire::SyncProvider::OneDrive,
    ] {
        let cloud = Cloud::default();
        let mut owner = db();
        owner
            .execute("UPDATE sync_state SET provider=?1", [provider.as_str()])
            .unwrap();
        run(synchronize(&mut owner, &cloud)).unwrap();
        let mut ghost = join(&owner, &cloud);
        let mut offline = join(&owner, &cloud);
        let ghost_id = sync_state(&ghost).unwrap().replica_id;
        let offline_id = sync_state(&offline).unwrap().replica_id;
        let original = cloud.files.lock().unwrap()["dataset.json"].clone();
        // An old UTC confirmation remains a member regardless of inactivity.
        for ack in cloud
            .files
            .lock()
            .unwrap()
            .iter_mut()
            .filter(|(p, _)| p.starts_with(&format!("acks/{offline_id}/")))
            .map(|(_, b)| b)
        {
            let mut value: wire::ReplicaAck = wire::decode_current_json(ack.as_slice()).unwrap();
            value.first_sync_at = "2020-01-01T00:00:00.000Z".into();
            value.last_sync_at = value.first_sync_at.clone();
            *ack = wire::encode_json(&value).unwrap();
        }
        let node = run(retire_sync_replica(&mut owner, &cloud, &ghost_id, true)).unwrap();
        assert_eq!(node.epoch, 2);
        assert!(node.active_replicas.contains(&offline_id));
        assert!(node.retired_replicas.contains(&ghost_id));
        assert_eq!(cloud.files.lock().unwrap()["dataset.json"], original);
        let status = run(synchronize(&mut offline, &cloud)).unwrap();
        assert_eq!(status.status, SyncStatus::UpToDate);
        assert_eq!(sync_state(&offline).unwrap().epoch, 2);
        assert_eq!(sync_state(&offline).unwrap().next_seq, 1);
        let newcomer = join(&owner, &cloud);
        assert_eq!(sync_state(&newcomer).unwrap().epoch, 2);
        create_category(&ghost, "late edits").unwrap();
        let pending = sync_outbox(&ghost).unwrap();
        let before = cloud.files.lock().unwrap().len();
        assert_eq!(
            run(synchronize(&mut ghost, &cloud)).unwrap().status,
            SyncStatus::ReplicaRetired
        );
        assert_eq!(sync_outbox(&ghost).unwrap(), pending);
        assert_eq!(cloud.files.lock().unwrap().len(), before);
        create_category(&owner, "new epoch").unwrap();
        run(synchronize(&mut owner, &cloud)).unwrap();
        let ops = sync_outbox(&owner).unwrap();
        assert_eq!(ops.last().unwrap().epoch, 2);
        assert_eq!(ops.last().unwrap().seq, wire::Counter(1));
    }
}

#[test]
fn active_offline_replica_rebases_pending_edits_without_republishing_covered_operations() {
    for provider in [
        wire::SyncProvider::GoogleDrive,
        wire::SyncProvider::OneDrive,
    ] {
        for lost_response in [false, true] {
            let cloud = Cloud::default();
            let mut owner = db();
            owner
                .execute("UPDATE sync_state SET provider=?1", [provider.as_str()])
                .unwrap();
            let grammar = save_grammar(
                &owner,
                &GrammarSaveRequest {
                    operation: "active-baseline".into(),
                    id: None,
                    revision: None,
                    title: "Question".into(),
                    body: "Answer".into(),
                    category_ids: vec![],
                },
                100,
            )
            .unwrap()
            .record;
            save_grammar_card(
                &owner,
                &GrammarCardRequest {
                    operation: "active-card".into(),
                    id: grammar.id,
                    revision: grammar.revision,
                    question: "Question?".into(),
                    answer: "Answer".into(),
                },
                101,
            )
            .unwrap();
            run(synchronize(&mut owner, &cloud)).unwrap();
            let ghost = join(&owner, &cloud);
            let next_ghost = join(&owner, &cloud);
            let mut offline = join(&owner, &cloud);
            let identity = sync_state(&offline).unwrap().replica_id;
            let ghost_id = sync_state(&ghost).unwrap().replica_id;
            if lost_response {
                create_category(&offline, "covered edit").unwrap();
                *cloud.lose_put_response.lock().unwrap() = Some("commits/".into());
                let interrupted = run(synchronize(&mut offline, &cloud));
                assert!(
                    interrupted.is_err() || interrupted.unwrap().status != SyncStatus::UpToDate
                );
                assert!(!sync_outbox(&offline).unwrap().is_empty());
            }
            let covered = sync_outbox(&offline).unwrap();
            create_category(&offline, "offline edit").unwrap();
            let card = offline
                .query_row("SELECT id FROM review_cards LIMIT 1", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap();
            let progress = review_progress(&offline, card).unwrap();
            rate_card(
                &mut offline,
                &RatingRequest {
                    operation: "active-offline-rating".into(),
                    card_id: card,
                    expected_revision: progress.revision,
                    rating: Rating::Good,
                    now: 1_800_000_100,
                    timezone: "UTC".into(),
                },
            )
            .unwrap();
            undo_rating(&mut offline, "active-offline-undo", "active-offline-rating").unwrap();
            let pending = sync_outbox(&offline)
                .unwrap()
                .into_iter()
                .filter(|op| !covered.iter().any(|old| old.op_id == op.op_id))
                .collect::<Vec<_>>();
            let transition = run(retire_sync_replica(&mut owner, &cloud, &ghost_id, true)).unwrap();
            assert_eq!(transition.epoch, 2);
            let epoch = if lost_response {
                let id = sync_state(&next_ghost).unwrap().replica_id;
                assert_eq!(
                    run(retire_sync_replica(&mut owner, &cloud, &id, true))
                        .unwrap()
                        .epoch,
                    3
                );
                3
            } else {
                2
            };
            let caught = run(synchronize(&mut offline, &cloud)).unwrap();
            assert_eq!(caught.status, SyncStatus::UpToDate, "{caught:?}");
            assert_eq!(caught.pending, 0);
            assert_eq!(sync_state(&offline).unwrap().replica_id, identity);
            assert_eq!(sync_state(&offline).unwrap().epoch, epoch);
            let rebased = sync_outbox(&offline).unwrap();
            assert_eq!(rebased.len(), pending.len());
            for (index, (op, expected)) in rebased.iter().zip(&pending).enumerate() {
                assert_eq!(op.op_id, expected.op_id);
                assert_eq!(op.tx_group_id, expected.tx_group_id);
                assert_eq!(op.operation, expected.operation);
                assert_eq!(op.epoch, epoch);
                assert_eq!(op.seq, wire::Counter(index as u64 + 1));
            }
            assert_eq!(
                run(synchronize(&mut owner, &cloud)).unwrap().status,
                SyncStatus::UpToDate
            );
            let names = |db: &Connection| {
                db.prepare("SELECT name FROM learning_categories ORDER BY name")
                    .unwrap()
                    .query_map([], |r| r.get::<_, String>(0))
                    .unwrap()
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap()
            };
            assert_eq!(names(&offline), names(&owner));
            assert_eq!(names(&owner).len(), if lost_response { 2 } else { 1 });
            let history = |db: &Connection| {
                db.prepare("SELECT record_json FROM sync_review_history ORDER BY op_id")
                    .unwrap()
                    .query_map([], |r| r.get::<_, String>(0))
                    .unwrap()
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap()
            };
            assert_eq!(history(&offline).len(), 2);
            assert_eq!(history(&offline), history(&owner));
            create_category(&offline, "after catchup").unwrap();
            assert_eq!(
                run(synchronize(&mut offline, &cloud)).unwrap().status,
                SyncStatus::UpToDate
            );
            assert_eq!(
                sync_outbox(&offline).unwrap().last().unwrap().seq,
                wire::Counter(pending.len() as u64 + 1)
            );
        }
    }
}

#[test]
fn failed_active_epoch_install_rolls_back_learning_outbox_and_counters_before_retry() {
    let cloud = Cloud::default();
    let mut owner = db();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let ghost = join(&owner, &cloud);
    let mut offline = join(&owner, &cloud);
    create_category(&offline, "local pending").unwrap();
    let pending = sync_outbox(&offline).unwrap();
    let state = sync_state(&offline).unwrap();
    create_category(&owner, "new cloud category").unwrap();
    let ghost_id = sync_state(&ghost).unwrap().replica_id;
    run(retire_sync_replica(&mut owner, &cloud, &ghost_id, true)).unwrap();
    let count = cloud.files.lock().unwrap().len();
    offline.execute_batch("CREATE TRIGGER abort_epoch_install BEFORE UPDATE OF epoch ON sync_state WHEN NEW.epoch>OLD.epoch BEGIN SELECT RAISE(ABORT,'Injected epoch install failure'); END;").unwrap();
    assert!(run(synchronize(&mut offline, &cloud)).is_err());
    assert_eq!(sync_outbox(&offline).unwrap(), pending);
    assert_eq!(sync_state(&offline).unwrap().epoch, state.epoch);
    assert_eq!(sync_state(&offline).unwrap().next_seq, state.next_seq);
    assert_eq!(cloud.files.lock().unwrap().len(), count);
    assert_eq!(
        offline
            .query_row("SELECT COUNT(*) FROM learning_categories", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    offline
        .execute_batch("DROP TRIGGER abort_epoch_install")
        .unwrap();
    assert_eq!(
        run(synchronize(&mut offline, &cloud)).unwrap().status,
        SyncStatus::UpToDate
    );
    assert_eq!(
        offline
            .query_row("SELECT COUNT(*) FROM learning_categories", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn failed_transition_upload_preserves_members_epoch_and_learning() {
    let cloud = Cloud::default();
    let mut owner = db();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let other = join(&owner, &cloud);
    let id = sync_state(&other).unwrap().replica_id;
    *cloud.fail_path.lock().unwrap() = Some("snapshots/".into());
    assert!(run(retire_sync_replica(&mut owner, &cloud, &id, true)).is_err());
    assert_eq!(sync_state(&owner).unwrap().epoch, 1);
    assert!(sync_membership(&owner).unwrap().is_none());
    assert!(
        sync_replica_roster(&owner)
            .unwrap()
            .iter()
            .any(|r| r.replica_id == id && r.active)
    );
}

#[test]
fn incomplete_checkpoint_has_no_ack_or_retirement() {
    let cloud = Cloud::default();
    let mut owner = db();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let mut other = db();
    let state = sync_state(&owner).unwrap();
    bind_sync_dataset(&mut other, &state.dataset_id, 1).unwrap();
    let path = cloud
        .files
        .lock()
        .unwrap()
        .keys()
        .find(|p| p.starts_with("snapshots/"))
        .unwrap()
        .clone();
    cloud.files.lock().unwrap().remove(&path);
    let before = acks(&cloud).len();
    assert_eq!(
        run(synchronize(&mut other, &cloud)).unwrap().status,
        SyncStatus::WaitingForCompleteBatch
    );
    assert_eq!(acks(&cloud).len(), before);
    assert!(
        run(retire_sync_replica(
            &mut other,
            &cloud,
            &state.replica_id,
            true
        ))
        .is_err()
    );
    assert_eq!(sync_state(&other).unwrap().epoch, 1);
}

#[test]
fn native_acknowledged_learning_survives_closing_and_reopening_sqlite() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/issue-291/native-durability");
    std::fs::create_dir_all(&root).unwrap();
    let identity = sync_state(&db()).unwrap().replica_id;
    let path = root.join(format!("{identity}.sqlite"));
    let mut owner = Connection::open(&path).unwrap();
    initialize(&owner).unwrap();
    create_category(&owner, "durable learning").unwrap();
    let cloud = Cloud::default();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let ack = acks(&cloud).pop().unwrap();
    drop(owner);
    let mut reopened = Connection::open(path).unwrap();
    initialize(&reopened).unwrap();
    assert_eq!(
        learning_categories(&reopened).unwrap()[0].name,
        "durable learning"
    );
    let records = export_sync_checkpoint(&mut reopened, &ack.checkpoint_id).unwrap();
    let wire::SnapshotRecord::Header(header) = &records[0] else {
        panic!("checkpoint header")
    };
    assert_eq!(header.covered_frontier, ack.covered_frontier);
}

#[test]
fn membership_fork_blocks_publication_without_replacing_the_installed_membership() {
    let cloud = Cloud::default();
    let mut owner = db();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let other = join(&owner, &cloud);
    let id = sync_state(&other).unwrap().replica_id;
    let accepted = run(retire_sync_replica(&mut owner, &cloud, &id, true)).unwrap();
    let mut fork = accepted.clone();
    fork.commit_id = "ffffffffffffffffffffffffffffffff".into();
    fork.checkpoint.commit_id = fork.commit_id.clone();
    cloud.files.lock().unwrap().insert(
        format!("commits/{}.json", fork.commit_id),
        wire::encode_json(&fork).unwrap(),
    );
    create_category(&owner, "unpublished on fork").unwrap();
    let pending = sync_outbox(&owner).unwrap();
    let before = cloud.files.lock().unwrap().len();
    assert!(matches!(
        run(synchronize(&mut owner, &cloud)),
        Err(SyncError::Protocol(wire::ProtocolError::MembershipFork))
    ));
    assert_eq!(sync_membership(&owner).unwrap(), Some(accepted));
    assert_eq!(sync_outbox(&owner).unwrap(), pending);
    assert_eq!(cloud.files.lock().unwrap().len(), before);
}

#[test]
fn unresolved_content_conflict_prevents_retirement_and_retains_both_branches() {
    let cloud = Cloud::default();
    let mut owner = db();
    let category = create_category(&owner, "Original").unwrap();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let mut other = join(&owner, &cloud);
    let id = sync_state(&other).unwrap().replica_id;
    rename_category(&owner, category.id, "Owner branch").unwrap();
    let local = learning_categories(&other).unwrap();
    rename_category(&other, local[0].id, "Other branch").unwrap();
    run(synchronize(&mut owner, &cloud)).unwrap();
    run(synchronize(&mut other, &cloud)).unwrap();
    let failure = run(retire_sync_replica(&mut owner, &cloud, &id, true));
    assert!(failure.is_err());
    assert_eq!(sync_state(&owner).unwrap().epoch, 1);
    assert!(sync_membership(&owner).unwrap().is_none());
    assert!(!sync_conflicts(&owner).unwrap().is_empty());
    assert!(
        sync_replica_roster(&owner)
            .unwrap()
            .iter()
            .any(|r| r.replica_id == id && r.active)
    );
}
