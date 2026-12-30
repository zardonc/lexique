use lexique_storage::*;
use lexique_sync::{self as wire, RemoteSyncStore};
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
    fail_delete: Mutex<bool>,
    lost_response: Mutex<bool>,
}
impl RemoteSyncStore for Cloud {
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
        let mut files = self.files.lock().unwrap();
        if let Some(old) = files.get(path) {
            if old != bytes {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            return Ok(wire::PutOutcome::AlreadyPresent);
        }
        files.insert(path.into(), bytes.to_vec());
        Ok(wire::PutOutcome::Created)
    }
    async fn delete(
        &self,
        object: &wire::ManagedDelete,
    ) -> Result<wire::DeleteOutcome, Self::Error> {
        if *self.fail_delete.lock().unwrap() {
            return Err(std::io::ErrorKind::ConnectionReset.into());
        }
        let mut files = self.files.lock().unwrap();
        let Some(bytes) = files.get(object.path()) else {
            return Ok(wire::DeleteOutcome::AlreadyAbsent);
        };
        object
            .verify(bytes)
            .map_err(|_| std::io::ErrorKind::InvalidData)?;
        files.remove(object.path());
        if std::mem::take(&mut *self.lost_response.lock().unwrap()) {
            return Err(std::io::ErrorKind::ConnectionReset.into());
        }
        Ok(wire::DeleteOutcome::Deleted)
    }
}
fn run<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut cx) {
            return r;
        }
    }
}
fn checkpoint(db: &mut Connection, cloud: &Cloud, id: char) -> wire::CommitManifest {
    let records = export_sync_checkpoint(db, &id.to_string().repeat(32)).unwrap();
    let wire::SnapshotRecord::Header(h) = &records[0] else {
        panic!("header")
    };
    let bytes = wire::encode_jsonl(&records, wire::ObjectRole::Snapshot).unwrap();
    let manifest = wire::CommitManifest {
        protocol_version: 1,
        dataset_id: h.metadata.dataset_id.clone(),
        epoch: h.metadata.epoch,
        commit_id: h.checkpoint_id.clone(),
        commit_type: wire::CommitType::Checkpoint,
        replica_id: sync_state(db).unwrap().replica_id,
        created_at: "2026-12-20T00:00:00Z".into(),
        parent_commit_ids: vec![],
        covered_frontier: h.covered_frontier.clone(),
        objects: vec![wire::ObjectDescriptor {
            role: wire::ObjectRole::Snapshot,
            path: format!("snapshots/{}/part.jsonl", h.checkpoint_id),
            sha256: wire::sha256(&bytes),
            bytes: bytes.len() as u32,
            record_count: records.len() as u32,
            start_seq: None,
            end_seq: None,
        }],
        superseded_by: None,
    };
    run(cloud.put_immutable(&manifest.objects[0].path, &bytes)).unwrap();
    run(cloud.put_immutable(
        &format!("commits/{}.json", manifest.commit_id),
        &wire::encode_json(&manifest).unwrap(),
    ))
    .unwrap();
    manifest
}
fn fixture(cloud: &Cloud) -> (Connection, wire::CommitManifest) {
    let mut db = database::open();
    run(synchronize(&mut db, cloud)).unwrap();
    for (id, name) in [('a', "first"), ('b', "second"), ('c', "third")] {
        if id == 'c' {
            rich_learning(&mut db);
        }
        create_category(&db, name).unwrap();
        run(synchronize(&mut db, cloud)).unwrap();
        let m = checkpoint(&mut db, cloud, id);
        run(synchronize(&mut db, cloud)).unwrap();
        if id == 'c' {
            return (db, m);
        }
    }
    unreachable!()
}
fn rich_learning(db: &mut Connection) {
    let grammar = save_grammar(
        db,
        &GrammarSaveRequest {
            operation: "gc-grammar".into(),
            id: None,
            revision: None,
            title: "Le passé composé".into(),
            body: "être".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap()
    .record;
    let grammar = save_grammar_card(
        db,
        &GrammarCardRequest {
            operation: "gc-card".into(),
            id: grammar.id,
            revision: grammar.revision,
            question: "Auxiliaire ?".into(),
            answer: "être".into(),
        },
        101,
    )
    .unwrap()
    .record;
    let card = grammar.card.unwrap().id;
    for (operation, now) in [
        ("gc-rating", 1_800_000_100),
        ("gc-after-undo", 1_800_000_101),
    ] {
        let revision = review_progress(db, card).unwrap().revision;
        rate_card(
            db,
            &RatingRequest {
                operation: operation.into(),
                card_id: card,
                expected_revision: revision,
                rating: Rating::Good,
                now,
                timezone: "Europe/Paris".into(),
            },
        )
        .unwrap();
        if operation == "gc-rating" {
            undo_rating(db, "gc-undo", operation).unwrap();
        }
    }
    let deleted = save_grammar(
        db,
        &GrammarSaveRequest {
            operation: "gc-deleted-note".into(),
            id: None,
            revision: None,
            title: "Temporary note".into(),
            body: "Retain quota after deletion".into(),
            category_ids: vec![],
        },
        102,
    )
    .unwrap()
    .record;
    let deleted = save_grammar_card(
        db,
        &GrammarCardRequest {
            operation: "gc-deleted-card".into(),
            id: deleted.id,
            revision: deleted.revision,
            question: "Quota?".into(),
            answer: "Retained".into(),
        },
        103,
    )
    .unwrap()
    .record;
    rate_card(
        db,
        &RatingRequest {
            operation: "gc-deleted-rating".into(),
            card_id: deleted.card.unwrap().id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_102,
            timezone: "Europe/Paris".into(),
        },
    )
    .unwrap();
    delete_grammar(db, deleted.id, deleted.revision).unwrap();
}
#[test]
fn safe_collection_replaces_old_transport_without_changing_learning_or_history() {
    let cloud = Cloud::default();
    let (mut db, _) = fixture(&cloud);
    let before = export_sync_checkpoint(&mut db, &"f".repeat(32)).unwrap();
    assert_eq!(
        before
            .iter()
            .filter(|r| matches!(r, wire::SnapshotRecord::Rating(_)))
            .count(),
        3
    );
    assert_eq!(
        before
            .iter()
            .filter(|r| matches!(r, wire::SnapshotRecord::Undo(_)))
            .count(),
        1
    );
    assert!(
        before
            .iter()
            .any(|r| matches!(r, wire::SnapshotRecord::RetainedReviewUsage(_)))
    );
    let report = run(collect_sync_history(&mut db, &cloud)).unwrap();
    assert!(
        report.deleted > 0,
        "confirmed old transport should be collected"
    );
    assert_eq!(
        before,
        export_sync_checkpoint(&mut db, &"f".repeat(32)).unwrap()
    );
    assert!(!sync_gc_pending(&db).unwrap());
}

#[test]
fn corrupt_latest_recovers_exact_learning_history_and_frontier_from_previous_and_retained_chain() {
    let cloud = Cloud::default();
    let (mut owner, latest) = fixture(&cloud);
    let expected = export_sync_checkpoint(&mut owner, &"f".repeat(32)).unwrap();
    assert!(
        run(collect_sync_history(&mut owner, &cloud))
            .unwrap()
            .deleted
            > 0
    );
    cloud
        .files
        .lock()
        .unwrap()
        .get_mut(&latest.objects[0].path)
        .unwrap()
        .push(b'!');
    let mut newcomer = database::open();
    let state = sync_state(&owner).unwrap();
    bind_sync_dataset(&mut newcomer, &state.dataset_id, state.epoch).unwrap();
    assert_eq!(
        run(synchronize_with_upload(&mut newcomer, &cloud, false))
            .unwrap()
            .status,
        SyncStatus::UpToDate
    );
    let recovered = export_sync_checkpoint(&mut newcomer, &"f".repeat(32)).unwrap();
    std::fs::create_dir_all("target/issue-293").unwrap();
    std::fs::write(
        "target/issue-293/recovery-expected.json",
        serde_json::to_vec(&expected).unwrap(),
    )
    .unwrap();
    std::fs::write(
        "target/issue-293/recovery-actual.json",
        serde_json::to_vec(&recovered).unwrap(),
    )
    .unwrap();
    assert_eq!(recovered, expected);
    assert_eq!(
        sync_frontier(&newcomer).unwrap(),
        sync_frontier(&owner).unwrap()
    );
    // An existing replica also accepts legitimate removal of its old verified receipts.
    assert_eq!(
        run(synchronize_with_upload(&mut owner, &cloud, false))
            .unwrap()
            .status,
        SyncStatus::UpToDate
    );
    assert_eq!(
        export_sync_checkpoint(&mut owner, &"f".repeat(32)).unwrap(),
        expected
    );
}

#[test]
fn lost_delete_response_and_reopen_retry_the_durable_plan_idempotently() {
    let cloud = Cloud::default();
    let (db, _) = fixture(&cloud);
    let root = std::env::temp_dir().join(format!(
        "lexique-gc-{}-{}.sqlite",
        std::process::id(),
        sync_state(&db).unwrap().replica_id
    ));
    let mut owner = Connection::open(&root).unwrap();
    initialize(&owner).unwrap();
    rusqlite::backup::Backup::new(&db, &mut owner)
        .unwrap()
        .run_to_completion(100, std::time::Duration::ZERO, None)
        .unwrap();
    let before = export_sync_checkpoint(&mut owner, &"f".repeat(32)).unwrap();
    *cloud.lost_response.lock().unwrap() = true;
    assert!(run(collect_sync_history(&mut owner, &cloud)).is_err());
    assert!(sync_gc_pending(&owner).unwrap());
    drop(owner);
    let mut owner = Connection::open(&root).unwrap();
    configure_learning_connection(&owner).unwrap();
    let result = run(collect_sync_history(&mut owner, &cloud)).unwrap();
    assert!(result.deleted > 0);
    assert_eq!(result.remaining, 0);
    assert_eq!(
        export_sync_checkpoint(&mut owner, &"f".repeat(32)).unwrap(),
        before
    );
    drop(owner);
    std::fs::remove_file(root).unwrap();
}

#[test]
fn failed_delete_preserves_the_plan_and_new_learning_pauses_cleanup() {
    let cloud = Cloud::default();
    let (mut owner, _) = fixture(&cloud);
    *cloud.fail_delete.lock().unwrap() = true;
    assert!(run(collect_sync_history(&mut owner, &cloud)).is_err());
    assert!(sync_gc_pending(&owner).unwrap());
    *cloud.fail_delete.lock().unwrap() = false;
    create_category(&owner, "unpublished must survive").unwrap();
    let outbox = sync_outbox(&owner).unwrap();
    let inventory = cloud.files.lock().unwrap().clone();
    let paused = run(collect_sync_history(&mut owner, &cloud)).unwrap();
    assert!(paused.paused.is_some());
    assert_eq!(*cloud.files.lock().unwrap(), inventory);
    assert_eq!(sync_outbox(&owner).unwrap(), outbox);
}

#[test]
fn changed_inventory_pauses_then_replans_after_a_new_checkpoint_is_durably_acknowledged() {
    let cloud = Cloud::default();
    let (mut owner, _) = fixture(&cloud);
    *cloud.lost_response.lock().unwrap() = true;
    assert!(run(collect_sync_history(&mut owner, &cloud)).is_err());
    create_category(&owner, "published after interrupted cleanup").unwrap();
    run(synchronize(&mut owner, &cloud)).unwrap();
    checkpoint(&mut owner, &cloud, 'd');
    run(synchronize(&mut owner, &cloud)).unwrap();
    let before = cloud.files.lock().unwrap().clone();
    assert!(
        run(collect_sync_history(&mut owner, &cloud))
            .unwrap()
            .paused
            .is_some()
    );
    assert_eq!(*cloud.files.lock().unwrap(), before);
    let result = run(collect_sync_history(&mut owner, &cloud)).unwrap();
    assert!(
        result.paused.is_none(),
        "safe later checkpoint should resume cleanup"
    );
    assert_eq!(result.remaining, 0);
    assert!(!sync_gc_pending(&owner).unwrap());
    let mut newcomer = database::open();
    let state = sync_state(&owner).unwrap();
    bind_sync_dataset(&mut newcomer, &state.dataset_id, state.epoch).unwrap();
    assert_eq!(
        run(synchronize_with_upload(&mut newcomer, &cloud, false))
            .unwrap()
            .status,
        SyncStatus::UpToDate
    );
    assert_eq!(
        export_sync_checkpoint(&mut newcomer, &"f".repeat(32)).unwrap(),
        export_sync_checkpoint(&mut owner, &"f".repeat(32)).unwrap()
    );
}

#[test]
fn checkpoint_only_rejoin_content_without_a_replayable_operation_stops_cleanup() {
    let cloud = Cloud::default();
    let (mut owner, latest) = fixture(&cloud);
    let mut records = export_sync_checkpoint(&mut owner, &"d".repeat(32)).unwrap();
    let mut returning = database::open();
    create_category(&returning, "protected rejoin content").unwrap();
    let category = export_sync_checkpoint(&mut returning, &"f".repeat(32))
        .unwrap()
        .into_iter()
        .find(|r| matches!(r, wire::SnapshotRecord::Category(_)))
        .unwrap();
    records.push(category);
    let bytes = wire::encode_jsonl(&records, wire::ObjectRole::Snapshot).unwrap();
    let mut manifest = latest;
    manifest.parent_commit_ids = vec![manifest.commit_id.clone()];
    manifest.commit_id = "d".repeat(32);
    manifest.objects[0].path = format!("snapshots/{}/part.jsonl", manifest.commit_id);
    manifest.objects[0].bytes = bytes.len() as u32;
    manifest.objects[0].record_count = records.len() as u32;
    manifest.objects[0].sha256 = wire::sha256(&bytes);
    run(cloud.put_immutable(&manifest.objects[0].path, &bytes)).unwrap();
    run(cloud.put_immutable(
        &format!("commits/{}.json", manifest.commit_id),
        &wire::encode_json(&manifest).unwrap(),
    ))
    .unwrap();
    assert_eq!(
        run(synchronize(&mut owner, &cloud)).unwrap().status,
        SyncStatus::UpToDate
    );
    let before = cloud.files.lock().unwrap().clone();
    let result = run(collect_sync_history(&mut owner, &cloud)).unwrap();
    assert_eq!(result.deleted, 0);
    assert!(result.paused.is_some());
    assert_eq!(*cloud.files.lock().unwrap(), before);
    assert!(
        learning_categories(&owner)
            .unwrap()
            .iter()
            .any(|c| c.name == "protected rejoin content")
    );
}

#[test]
fn sqlite_progress_abort_retains_the_plan_after_a_successful_remote_delete() {
    let cloud = Cloud::default();
    let (mut owner, _) = fixture(&cloud);
    let before = export_sync_checkpoint(&mut owner, &"f".repeat(32)).unwrap();
    owner.execute_batch("CREATE TRIGGER abort_gc_progress BEFORE UPDATE ON app_metadata WHEN NEW.key LIKE 'sync-gc-plan:%' AND json_array_length(NEW.value,'$.remaining') < json_array_length(OLD.value,'$.remaining') BEGIN SELECT RAISE(ABORT,'GC progress interrupted'); END;").unwrap();
    let inventory = cloud.files.lock().unwrap().len();
    assert!(run(collect_sync_history(&mut owner, &cloud)).is_err());
    assert!(cloud.files.lock().unwrap().len() < inventory + 1);
    assert!(sync_gc_pending(&owner).unwrap());
    owner
        .execute_batch("DROP TRIGGER abort_gc_progress;")
        .unwrap();
    let result = run(collect_sync_history(&mut owner, &cloud)).unwrap();
    assert_eq!(result.remaining, 0);
    assert_eq!(
        export_sync_checkpoint(&mut owner, &"f".repeat(32)).unwrap(),
        before
    );
}

#[test]
fn missing_trusted_replacement_or_required_ack_stops_and_preserves_all_remaining_objects() {
    for missing in ["proof", "ack"] {
        let cloud = Cloud::default();
        let (mut owner, _) = fixture(&cloud);
        *cloud.fail_delete.lock().unwrap() = true;
        assert!(run(collect_sync_history(&mut owner, &cloud)).is_err());
        *cloud.fail_delete.lock().unwrap() = false;
        let proof: wire::GcReplacement = cloud
            .files
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, _)| p.starts_with("commits/"))
            .find_map(|(_, b)| wire::decode_current_json(b.as_slice()).ok())
            .unwrap();
        let path = if missing == "proof" {
            proof.path()
        } else {
            proof.acknowledgments[0].path()
        };
        let removed = cloud.files.lock().unwrap().remove(&path).unwrap();
        let before = cloud.files.lock().unwrap().clone();
        let result = run(collect_sync_history(&mut owner, &cloud));
        if missing == "proof" {
            assert!(result.is_err());
        } else {
            assert!(result.unwrap().paused.is_some());
        }
        assert_eq!(*cloud.files.lock().unwrap(), before);
        assert!(sync_gc_pending(&owner).unwrap());
        cloud.files.lock().unwrap().insert(path, removed);
        assert_eq!(
            run(collect_sync_history(&mut owner, &cloud))
                .unwrap()
                .remaining,
            0
        );
    }
}

#[test]
fn concurrent_complete_checkpoint_fork_and_long_offline_unacknowledged_member_block_gc() {
    let cloud = Cloud::default();
    let (mut owner, _) = fixture(&cloud);
    checkpoint(&mut owner, &cloud, 'd');
    run(synchronize_with_upload(&mut owner, &cloud, false)).unwrap();
    let before = cloud.files.lock().unwrap().clone();
    assert_eq!(
        run(collect_sync_history(&mut owner, &cloud))
            .unwrap()
            .deleted,
        0
    );
    assert_eq!(*cloud.files.lock().unwrap(), before);
    let cloud = Cloud::default();
    let mut owner = database::open();
    run(synchronize(&mut owner, &cloud)).unwrap();
    let mut offline = database::open();
    let state = sync_state(&owner).unwrap();
    bind_sync_dataset(&mut offline, &state.dataset_id, state.epoch).unwrap();
    run(synchronize(&mut offline, &cloud)).unwrap();
    for (id, name) in [('a', "one"), ('b', "two")] {
        create_category(&owner, name).unwrap();
        run(synchronize(&mut owner, &cloud)).unwrap();
        checkpoint(&mut owner, &cloud, id);
        run(synchronize(&mut owner, &cloud)).unwrap();
    }
    let before = cloud.files.lock().unwrap().clone();
    assert_eq!(
        run(collect_sync_history(&mut owner, &cloud))
            .unwrap()
            .deleted,
        0
    );
    assert_eq!(*cloud.files.lock().unwrap(), before);
    run(synchronize(&mut offline, &cloud)).unwrap();
    run(synchronize(&mut owner, &cloud)).unwrap();
    assert!(
        run(collect_sync_history(&mut owner, &cloud))
            .unwrap()
            .deleted
            > 0
    );
}
