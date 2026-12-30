use lexique_storage::*;
use lexique_sync as wire;
use rusqlite::Connection;
#[path = "fixtures/database.rs"]
mod database;
#[path = "fixtures/schema24.rs"]
mod schema24;
fn legacy_database() -> Connection {
    schema24::open_at(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations"))
}
use std::{
    collections::BTreeMap,
    future::Future,
    pin::pin,
    sync::{Arc, Mutex},
    task::{Context, Poll, Wake, Waker},
};
#[derive(Default)]
struct MemoryStore {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl wire::RemoteSyncStore for MemoryStore {
    type Error = std::io::Error;
    async fn list(
        &self,
        prefix: &str,
        _cursor: Option<&str>,
    ) -> Result<wire::RemotePage, Self::Error> {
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
                .rev()
                .collect(),
            next_cursor: None,
        })
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, Self::Error> {
        let b = self
            .files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        if b.len() > max {
            return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
        }
        Ok(b)
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, Self::Error> {
        let mut files = self.files.lock().unwrap();
        if let Some(old) = files.get(path) {
            if old != bytes {
                return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
            }
            return Ok(wire::PutOutcome::AlreadyPresent);
        }
        files.insert(path.into(), bytes.to_vec());
        Ok(wire::PutOutcome::Created)
    }
}
struct ThreadWake(std::thread::Thread);

fn repeat_last_outbox_operation(db: &mut Connection, count: u64) {
    let mut record = sync_outbox(db).unwrap().pop().unwrap();
    let seed = record.op_id.clone();
    let tx = db.transaction().unwrap();
    for _ in 1..count {
        if let Some(entity) = &mut record.entity {
            entity.parent_op_id = Some(record.op_id.clone());
        }
        record.seq.0 += 1;
        record.op_id = format!("fixture-{}", record.seq.0);
        record.tx_group_id = record.op_id.clone();
        let payload = String::from_utf8(wire::encode_json(&record).unwrap()).unwrap();
        tx.prepare_cached("INSERT INTO sync_outbox(seq,replica_id,op_id,tx_group_id,op_type,entity_kind,entity_sync_id,payload_json,created_at) SELECT ?1,replica_id,?2,?2,op_type,entity_kind,entity_sync_id,?3,created_at FROM sync_outbox WHERE op_id=?4")
            .unwrap().execute(rusqlite::params![record.seq.0 as i64, record.op_id, payload, seed]).unwrap();
    }
    if let Some(entity) = &record.entity {
        tx.execute(
            "UPDATE sync_entity_identities SET parent_op_id=?1 WHERE sync_id=?2",
            rusqlite::params![record.op_id, entity.sync_id],
        )
        .unwrap();
    }
    tx.execute(
        "UPDATE sync_state SET next_seq=?1,ops_since_checkpoint=ops_since_checkpoint+?2 WHERE id=1",
        rusqlite::params![(record.seq.0 + 1) as i64, (count - 1) as i64],
    )
    .unwrap();
    tx.commit().unwrap();
}

#[test]
fn schema24_category_batch_is_published_with_its_original_manifest() {
    let mut db = legacy_database();
    let remote = MemoryStore::default();
    run(synchronize(&mut db, &remote)).unwrap();
    create_category(&db, "Saved before upgrading").unwrap();
    let batch = freeze_sync_batch(&mut db).unwrap().unwrap();
    db.execute(
        "UPDATE sync_state SET drive_folder_id='old-google-root',status='pending_upload'",
        [],
    )
    .unwrap();
    initialize(&db).unwrap();
    let report = run(synchronize(&mut db, &remote)).unwrap();
    let files = remote.files.lock().unwrap();
    let path = format!("commits/{}.json", batch.manifest.commit_id);
    assert!(
        files.contains_key(&path),
        "report: {report:?}; published paths: {:?}",
        files.keys().collect::<Vec<_>>()
    );
    let published: wire::CommitManifest = wire::decode_json(files[&path].as_slice()).unwrap();
    assert_eq!(published, batch.manifest);
}

#[test]
fn schema24_frozen_google_batch_resumes_with_original_ids_and_v1_protocol() {
    let mut db = legacy_database();
    let remote = MemoryStore::default();
    run(synchronize(&mut db, &remote)).unwrap();
    note(&db, "old-note", "Old Google device");
    let batch = freeze_sync_batch(&mut db).unwrap().unwrap();
    db.execute("UPDATE sync_state SET drive_folder_id='old-google-root',drive_changes_page_token='old-cursor'",[]).unwrap();
    db.execute("UPDATE sync_batches SET drive_file_id='old-object-id',commit_drive_file_id='old-commit-id' WHERE batch_id=?1",[&batch.batch_id]).unwrap();
    let pending = sync_outbox(&db).unwrap();
    initialize(&db).unwrap();
    let resumed = freeze_sync_batch(&mut db).unwrap().unwrap();
    assert_eq!(resumed.manifest, batch.manifest);
    assert_eq!(sync_outbox(&db).unwrap(), pending);
    assert_eq!(
        db.query_row(
            "SELECT remote_file_id,commit_remote_file_id FROM sync_batches WHERE batch_id=?1",
            [&batch.batch_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        )
        .unwrap(),
        ("old-object-id".into(), "old-commit-id".into())
    );
    let report = run(synchronize(&mut db, &remote)).unwrap();
    assert_eq!(report.pending, 0);
    assert!(report.published > 0);
    let metadata = remote
        .files
        .lock()
        .unwrap()
        .get("dataset.json")
        .unwrap()
        .clone();
    let metadata: wire::DatasetMetadata = wire::decode_json(metadata.as_slice()).unwrap();
    assert_eq!(metadata.protocol_version, 1);
    let mut peer = replica();
    bind_sync_dataset(&mut peer, &metadata.dataset_id, 1).unwrap();
    run(synchronize(&mut peer, &remote)).unwrap();
    assert_eq!(
        list_grammar(&peer, "", "created-asc").unwrap()[0].title,
        "Old Google device"
    );
}

#[test]
fn empty_new_dataset_publishes_settings_checkpoint_without_empty_oplogs() {
    for metadata_exists in [false, true] {
        let remote = MemoryStore::default();
        let mut db = replica();
        if metadata_exists {
            let metadata = sync_dataset_metadata(&db).unwrap();
            remote
                .files
                .lock()
                .unwrap()
                .insert("dataset.json".into(), wire::encode_json(&metadata).unwrap());
        }
        let report = run(connect_sync_dataset(
            &mut db,
            &remote,
            FirstConnectChoice::NewDataset,
            |_| panic!("New dataset must preserve local data"),
        ))
        .unwrap();
        assert_eq!(report.status, SyncStatus::UpToDate);
        assert_eq!(report.published, 1);
        assert_eq!(report.pending, 0);
        assert!(sync_outbox(&db).unwrap().is_empty());
        let files = remote.files.lock().unwrap().clone();
        assert!(files.contains_key("dataset.json"));
        assert!(!files.keys().any(|path| path.starts_with("oplogs/")));
        let snapshot = files
            .iter()
            .find(|(path, _)| path.starts_with("snapshots/"))
            .unwrap()
            .1;
        let records = std::str::from_utf8(snapshot)
            .unwrap()
            .lines()
            .map(|line| wire::decode_json::<wire::SnapshotRecord>(line.as_bytes()).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(records.len(), 6);
        assert!(matches!(records[0], wire::SnapshotRecord::Header(_)));
        assert!(
            records[1..]
                .iter()
                .all(|record| matches!(record, wire::SnapshotRecord::Settings(_)))
        );
        let mut peer = replica();
        let report = run(connect_sync_dataset(
            &mut peer,
            &remote,
            FirstConnectChoice::Merge,
            |_| panic!("Empty bootstrap must preserve local data"),
        ))
        .unwrap();
        assert_eq!(report.status, SyncStatus::UpToDate);
        assert_eq!(report.published, 0);
        assert_eq!(*remote.files.lock().unwrap(), files);
    }
}

#[test]
fn copied_replica_keeps_pending_provenance_and_can_start_at_sequence_one() {
    let mut db = replica();
    note(&db, "before-copy", "Pending original");
    let before = sync_state(&db).unwrap();
    let pending = sync_outbox(&db).unwrap();
    rotate_sync_replica(&mut db).unwrap();
    let after = sync_state(&db).unwrap();
    assert_ne!(before.replica_id, after.replica_id);
    assert_eq!(after.next_seq, 1);
    assert_eq!(sync_outbox(&db).unwrap(), pending);
    note(&db, "after-copy", "Pending copy");
    let outbox = sync_outbox(&db).unwrap();
    assert_eq!(outbox.last().unwrap().replica_id, after.replica_id);
    assert_eq!(outbox.last().unwrap().seq.0, 1);
    let remote = MemoryStore::default();
    run(synchronize(&mut db, &remote)).unwrap();
    assert_eq!(sync_state(&db).unwrap().dataset_id, before.dataset_id);
    let files = remote.files.lock().unwrap();
    let manifests = files
        .iter()
        .filter(|(path, _)| path.starts_with("commits/"))
        .map(|(_, bytes)| wire::decode_json::<wire::CommitManifest>(bytes.as_slice()).unwrap());
    for manifest in manifests {
        assert_eq!(
            manifest.replica_id, after.replica_id,
            "a copied directory must not publish a commit as its original replica"
        );
    }
}

#[test]
fn startup_pull_keeps_local_changes_pending_without_uploading() {
    let remote = MemoryStore::default();
    let mut source = replica();
    run(synchronize(&mut source, &remote)).unwrap();
    note(&source, "startup-note", "Pending until debounce");
    let count = remote.files.lock().unwrap().len();
    let report = run(synchronize_with_upload(&mut source, &remote, false)).unwrap();
    assert_eq!(report.published, 0);
    assert_eq!(report.pending, 1);
    assert_eq!(remote.files.lock().unwrap().len(), count);
}

#[test]
fn selecting_a_dataset_on_an_empty_device_only_pulls_checkpoint_and_incrementals() {
    let remote = MemoryStore::default();
    let mut source = replica();
    note(&source, "seed", "Checkpoint content");
    run(synchronize(&mut source, &remote)).unwrap();
    note(&source, "incremental", "Incremental content");
    run(synchronize(&mut source, &remote)).unwrap();
    let before = remote.files.lock().unwrap().clone();
    let mut empty = replica();
    let report = run(connect_sync_dataset(
        &mut empty,
        &remote,
        FirstConnectChoice::Merge,
        |_| panic!("Empty bootstrap does not need a replacement backup"),
    ))
    .unwrap();
    assert_eq!(report.status, SyncStatus::UpToDate);
    assert_eq!(report.published, 0);
    assert_eq!(report.pending, 0);
    assert_eq!(list_grammar(&empty, "", "created-asc").unwrap().len(), 2);
    assert!(
        *remote.files.lock().unwrap() == before,
        "Empty bootstrap must leave every remote object unchanged"
    );
    let path = before
        .keys()
        .find(|path| path.starts_with("oplogs/"))
        .unwrap();
    remote.files.lock().unwrap().remove(path);
    let mut empty = replica();
    let report = run(connect_sync_dataset(
        &mut empty,
        &remote,
        FirstConnectChoice::Merge,
        |_| panic!("Incomplete bootstrap does not need a replacement backup"),
    ))
    .unwrap();
    assert_eq!(report.status, SyncStatus::WaitingForCompleteBatch);
    assert!(list_grammar(&empty, "", "created-asc").unwrap().is_empty());
    assert!(sync_outbox(&empty).unwrap().is_empty());
}

#[test]
fn new_dataset_accepts_the_drive_roots_already_written_metadata() {
    let remote = MemoryStore::default();
    let mut db = replica();
    let state = sync_state(&db).unwrap();
    let metadata = wire::DatasetMetadata {
        protocol_version: 1,
        dataset_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        epoch: 1,
        encryption: "none".into(),
        created_at: "2026-12-01T00:00:00Z".into(),
        created_by_replica: state.replica_id,
    };
    remote
        .files
        .lock()
        .unwrap()
        .insert("dataset.json".into(), wire::encode_json(&metadata).unwrap());
    let report = run(connect_sync_dataset(
        &mut db,
        &remote,
        FirstConnectChoice::NewDataset,
        |_| panic!("New dataset must preserve local data"),
    ))
    .unwrap();
    assert_eq!(sync_state(&db).unwrap().dataset_id, metadata.dataset_id);
    assert_eq!(report.status, SyncStatus::UpToDate);
}

#[test]
fn rotated_replica_publishes_retained_and_new_batches_without_circular_frontiers() {
    for frozen_case in 0..3 {
        let remote = MemoryStore::default();
        let mut db = replica();
        run(synchronize(&mut db, &remote)).unwrap();
        let initial = remote.files.lock().unwrap().clone();
        note(&db, "before-rotation", "Retained pending");
        let retained = sync_outbox(&db).unwrap();
        let frozen = (frozen_case > 0).then(|| freeze_sync_batch(&mut db).unwrap().unwrap());
        if frozen_case == 2 {
            db.execute("UPDATE sync_batches SET manifest_json=NULL", [])
                .unwrap();
        }
        rotate_sync_replica(&mut db).unwrap();
        note(&db, "after-rotation", "New pending");
        run(synchronize(&mut db, &remote)).unwrap();
        let active = sync_state(&db).unwrap().replica_id;
        for (path, bytes) in remote.files.lock().unwrap().iter() {
            if path.starts_with("commits/") && !initial.contains_key(path) {
                let manifest = wire::decode_json::<wire::CommitManifest>(bytes.as_slice()).unwrap();
                assert_eq!(
                    manifest.replica_id, active,
                    "a copied directory must publish pending operations under its new replica"
                );
            }
        }
        assert_eq!(&sync_outbox(&db).unwrap()[..retained.len()], &retained);
        if let Some(frozen) = frozen {
            let manifest: Option<String> = db
                .query_row(
                    "SELECT manifest_json FROM sync_batches WHERE batch_id=?1",
                    [&frozen.batch_id],
                    |row| row.get(0),
                )
                .unwrap();
            if frozen_case == 2 {
                assert!(manifest.is_none());
            } else {
                assert_eq!(
                    wire::decode_json::<wire::CommitManifest>(manifest.unwrap().as_bytes())
                        .unwrap(),
                    frozen.manifest
                );
            }
        }
        let mut receiver = replica();
        let report = run(synchronize(&mut receiver, &remote)).unwrap();
        assert_eq!(report.status, SyncStatus::UpToDate);
        let titles = list_grammar(&receiver, "", "created-asc")
            .unwrap()
            .into_iter()
            .map(|record| record.title)
            .collect::<Vec<_>>();
        assert_eq!(titles, ["Retained pending", "New pending"]);
    }
}

impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}
fn run<T>(f: impl Future<Output = T>) -> T {
    let w = Waker::from(Arc::new(ThreadWake(std::thread::current())));
    let mut c = Context::from_waker(&w);
    let mut f = pin!(f);
    loop {
        match f.as_mut().poll(&mut c) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::park(),
        }
    }
}
fn replica() -> Connection {
    database::open()
}

#[test]
fn interrupted_metadata_only_initialization_publishes_checkpoint_before_oplogs() {
    let remote = MemoryStore::default();
    let mut db = replica();
    note(&db, "seed", "Interrupted initialization");
    run(synchronize(&mut db, &remote)).unwrap();
    remote
        .files
        .lock()
        .unwrap()
        .retain(|p, _| p == "dataset.json");
    db.execute("DELETE FROM sync_verified_commits", []).unwrap();
    db.execute("DELETE FROM sync_batches", []).unwrap();
    db.execute("UPDATE sync_outbox SET published_at=NULL,batch_id=NULL", [])
        .unwrap();
    db.execute("UPDATE sync_state SET last_checkpoint_id=NULL", [])
        .unwrap();
    run(synchronize(&mut db, &remote)).unwrap();
    let files = remote.files.lock().unwrap();
    let manifests = files
        .iter()
        .filter(|(p, _)| p.starts_with("commits/"))
        .map(|(_, b)| wire::decode_json::<wire::CommitManifest>(b.as_slice()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(manifests.len(), 1);
    assert_eq!(manifests[0].commit_type, wire::CommitType::Checkpoint);
}

#[test]
fn incomplete_new_manifest_waits_but_mutated_verified_manifest_quarantines() {
    let remote = MemoryStore::default();
    let mut db = replica();
    note(&db, "seed", "Partial manifest");
    run(synchronize(&mut db, &remote)).unwrap();
    let path = "commits/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.json";
    remote
        .files
        .lock()
        .unwrap()
        .insert(path.into(), b"{\"protocol_version\":1,".to_vec());
    assert_eq!(
        run(synchronize(&mut db, &remote)).unwrap().status,
        SyncStatus::WaitingForCompleteBatch
    );
    remote.files.lock().unwrap().remove(path);
    let known = remote
        .files
        .lock()
        .unwrap()
        .keys()
        .find(|p| p.starts_with("commits/"))
        .unwrap()
        .clone();
    remote
        .files
        .lock()
        .unwrap()
        .insert(known, b"{\"protocol_version\":1,".to_vec());
    assert_eq!(
        run(synchronize(&mut db, &remote)).unwrap().status,
        SyncStatus::Quarantined
    );
    assert_eq!(list_grammar(&db, "", "created-asc").unwrap().len(), 1);
}

#[test]
fn checkpoint_accounting_counts_each_segment_in_multi_object_commit() {
    let remote = MemoryStore::default();
    let mut a = replica();
    let mut b = replica();
    run(synchronize(&mut a, &remote)).unwrap();
    run(synchronize(&mut b, &remote)).unwrap();
    create_category(&a, "First segment").unwrap();
    create_category(&a, "Second segment").unwrap();
    let mut batch = freeze_sync_batch(&mut a).unwrap().unwrap();
    let ops = sync_outbox(&a).unwrap();
    batch.manifest.objects.clear();
    for op in ops {
        let bytes = wire::encode_jsonl(std::slice::from_ref(&op), wire::ObjectRole::Oplog).unwrap();
        let path = format!(
            "oplogs/{}/{}-{}-{}.jsonl",
            op.replica_id,
            op.seq.0,
            op.seq.0,
            &wire::sha256(&bytes)[..16]
        );
        batch.manifest.objects.push(wire::ObjectDescriptor {
            role: wire::ObjectRole::Oplog,
            path: path.clone(),
            sha256: wire::sha256(&bytes),
            bytes: bytes.len() as u32,
            record_count: 1,
            start_seq: Some(op.seq),
            end_seq: Some(op.seq),
        });
        remote.files.lock().unwrap().insert(path, bytes);
    }
    remote.files.lock().unwrap().insert(
        format!("commits/{}.json", batch.manifest.commit_id),
        wire::encode_json(&batch.manifest).unwrap(),
    );
    run(synchronize(&mut b, &remote)).unwrap();
    assert_eq!(
        b.query_row(
            "SELECT segments_since_checkpoint FROM sync_state WHERE id=1",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
}

#[test]
fn first_connect_uses_latest_complete_checkpoint_while_new_checkpoint_is_partial() {
    let remote = MemoryStore::default();
    let mut a = replica();
    let mut b = replica();
    note(&a, "cloud", "Complete cloud note");
    note(&b, "local", "Local note");
    run(synchronize(&mut a, &remote)).unwrap();
    let mut manifest = remote
        .files
        .lock()
        .unwrap()
        .iter()
        .find(|(p, _)| p.starts_with("commits/"))
        .map(|(_, b)| wire::decode_json::<wire::CommitManifest>(b.as_slice()).unwrap())
        .unwrap();
    manifest.commit_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into();
    manifest.objects[0].path = "snapshots/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-0.jsonl".into();
    remote.files.lock().unwrap().insert(
        format!("commits/{}.json", manifest.commit_id),
        wire::encode_json(&manifest).unwrap(),
    );
    remote.files.lock().unwrap().insert(
        "commits/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.json".into(),
        b"{\"protocol_version\":1,".to_vec(),
    );
    let result = run(connect_sync_dataset(
        &mut b,
        &remote,
        FirstConnectChoice::Merge,
        |_| Ok(()),
    ))
    .unwrap();
    assert_eq!(result.status, SyncStatus::WaitingForCompleteBatch);
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 2);
    assert_eq!(sync_outbox(&b).unwrap().len(), 1);
}
fn note(db: &Connection, op: &str, title: &str) -> GrammarRecord {
    save_grammar(
        db,
        &GrammarSaveRequest {
            operation: op.into(),
            id: None,
            revision: None,
            title: title.into(),
            body: "Body".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap()
    .record
}
#[test]
fn cloud_independent_cycle_initializes_checkpoint_and_three_replicas_converge() {
    let remote = MemoryStore::default();
    let mut a = replica();
    let mut b = replica();
    let mut c = replica();
    let initial = note(&a, "initial", "Initial note");
    assert_eq!(
        run(synchronize(&mut a, &remote)).unwrap().status,
        SyncStatus::UpToDate
    );
    assert!(
        remote
            .files
            .lock()
            .unwrap()
            .keys()
            .any(|p| p.starts_with("snapshots/"))
    );
    run(synchronize(&mut b, &remote)).unwrap();
    run(synchronize(&mut c, &remote)).unwrap();
    let sid = sync_identity(&a, wire::EntityKind::Grammar, initial.id)
        .unwrap()
        .sync_id;
    assert!(
        sync_local_id(&b, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .is_some()
    );
    note(&a, "a-offline", "A note");
    note(&b, "b-offline", "B note");
    note(&c, "c-offline", "C note");
    for _ in 0..2 {
        for db in [&mut a, &mut b, &mut c] {
            run(synchronize(db, &remote)).unwrap();
        }
    }
    for db in [&a, &b, &c] {
        assert_eq!(list_grammar(db, "", "created-asc").unwrap().len(), 4);
    }
}
#[test]
fn first_connect_merges_nonempty_databases_and_replacement_requires_retained_backup() {
    let remote = MemoryStore::default();
    let mut a = replica();
    let mut b = replica();
    note(&a, "remote-note", "Remote note");
    note(&b, "local-note", "Local note");
    run(synchronize(&mut a, &remote)).unwrap();
    assert_eq!(
        run(synchronize(&mut b, &remote)).unwrap().status,
        SyncStatus::NeedsFirstConnect
    );
    run(connect_sync_dataset(
        &mut b,
        &remote,
        FirstConnectChoice::Merge,
        |_| Ok(()),
    ))
    .unwrap();
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 2);
    let mut c = replica();
    note(&c, "c-local", "Must back up");
    set_sort_preference(&c, "headword-asc").unwrap();
    c.execute(
        "UPDATE sync_state SET auto_sync_interval_min=30 WHERE id=1",
        [],
    )
    .unwrap();
    let failure = run(connect_sync_dataset(
        &mut c,
        &remote,
        FirstConnectChoice::ReplaceLocal,
        |_| Err(StorageError::Invalid("backup failure".into())),
    ));
    assert!(failure.is_err());
    assert_eq!(
        list_grammar(&c, "", "created-asc").unwrap()[0].title,
        "Must back up"
    );
    let mut retained = false;
    run(connect_sync_dataset(
        &mut c,
        &remote,
        FirstConnectChoice::ReplaceLocal,
        |snapshot| {
            assert_eq!(snapshot.grammar_records[0].title, "Must back up");
            retained = true;
            Ok(())
        },
    ))
    .unwrap();
    assert!(retained);
    assert!(
        list_grammar(&c, "", "created-asc")
            .unwrap()
            .iter()
            .any(|n| n.title == "Remote note")
    );
    assert_eq!(sort_preference(&c).unwrap(), "headword-asc");
    assert_eq!(
        c.query_row(
            "SELECT auto_sync_interval_min FROM sync_state WHERE id=1",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        30
    );
}

#[test]
fn replacement_never_reuses_old_rating_or_batch_targets_even_after_restart() {
    let remote = MemoryStore::default();
    let mut source = replica();
    let mut local = replica();
    let prepare = |db: &mut Connection, prefix: &str| {
        note(
            db,
            &format!("{prefix}-grammar"),
            &format!("{prefix} grammar"),
        );
        let n = get_grammar(db, 1).unwrap();
        save_grammar_card(
            db,
            &GrammarCardRequest {
                operation: format!("{prefix}-card"),
                id: n.id,
                revision: n.revision,
                question: "Question ?".into(),
                answer: "Answer".into(),
            },
            101,
        )
        .unwrap();
        save_imported_note(
            db,
            &SaveRequest {
                operation: format!("{prefix}-word"),
                id: None,
                revision: None,
                headword: prefix.into(),
                notes: "Body".into(),
                example_fr: "".into(),
                example_zh: "".into(),
                example_source: None,
                example_sense: None,
                more_examples: vec![],
                category_ids: vec![],
            },
            None,
            ImportSource {
                format: NoteFormat::Csv,
                filename: "fixture.csv".into(),
            },
        )
        .unwrap();
    };
    prepare(&mut source, "cloud");
    prepare(&mut local, "original");
    run(synchronize(&mut source, &remote)).unwrap();
    let rating = RatingRequest {
        operation: "uncertain-rating".into(),
        card_id: 1,
        expected_revision: 0,
        rating: Rating::Good,
        now: 1_800_000_100,
        timezone: "Europe/Paris".into(),
    };
    let failed = run(connect_sync_dataset(
        &mut local,
        &remote,
        FirstConnectChoice::ReplaceLocal,
        |_| Err(StorageError::Invalid("cancelled backup".into())),
    ));
    assert!(failed.is_err());
    assert_eq!(get_grammar(&local, 1).unwrap().title, "original grammar");
    assert_eq!(review_progress(&local, 1).unwrap().revision, 0);
    run(connect_sync_dataset(
        &mut local,
        &remote,
        FirstConnectChoice::ReplaceLocal,
        |_| Ok(()),
    ))
    .unwrap();
    assert!(rate_card(&mut local, &rating).is_err());
    let batch = add_review_batch(&mut local, "uncertain-batch", &[2], 1_800_000_100).unwrap();
    assert!(batch.items.iter().all(|item| item.error.is_some()));
    let grammar = list_grammar(&local, "", "created-asc").unwrap().remove(0);
    let cloud = find(&local, "cloud").unwrap().unwrap();
    assert!(grammar.id > 2);
    assert!(grammar.card.as_ref().unwrap().id > 1);
    assert!(cloud.id > 2);
    assert_eq!(
        review_progress(&local, grammar.card.as_ref().unwrap().id)
            .unwrap()
            .revision,
        0
    );
    assert!(review_cards(&local, cloud.id).unwrap().is_empty());
    let path = std::env::temp_dir().join(format!(
        "lexique-review-restart-{}.sqlite3",
        sync_state(&local).unwrap().replica_id
    ));
    let mut disk = Connection::open(&path).unwrap();
    rusqlite::backup::Backup::new(&local, &mut disk)
        .unwrap()
        .run_to_completion(128, std::time::Duration::ZERO, None)
        .unwrap();
    drop(disk);
    let mut disk = Connection::open(&path).unwrap();
    initialize(&disk).unwrap();
    assert!(rate_card(&mut disk, &rating).is_err());
    assert!(
        add_review_batch(&mut disk, "uncertain-batch", &[2], 1_800_000_101)
            .unwrap()
            .items
            .iter()
            .all(|item| item.error.is_some())
    );
    assert!(review_cards(&disk, cloud.id).unwrap().is_empty());
    drop(disk);
    std::fs::remove_file(path).unwrap();
}
#[test]
fn partial_files_manifest_before_object_and_sequence_gaps_never_partially_apply() {
    let remote = MemoryStore::default();
    let mut a = replica();
    let mut b = replica();
    note(&a, "initial", "Initial");
    run(synchronize(&mut a, &remote)).unwrap();
    run(synchronize(&mut b, &remote)).unwrap();
    note(&a, "one", "One");
    run(synchronize(&mut a, &remote)).unwrap();
    let first = remote
        .files
        .lock()
        .unwrap()
        .iter()
        .find(|(p, _)| p.starts_with("oplogs/"))
        .map(|(p, b)| (p.clone(), b.clone()))
        .unwrap();
    remote
        .files
        .lock()
        .unwrap()
        .insert(first.0.clone(), first.1[..first.1.len() / 2].to_vec());
    assert_eq!(
        run(synchronize(&mut b, &remote)).unwrap().status,
        SyncStatus::WaitingForCompleteBatch
    );
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 1);
    remote.files.lock().unwrap().remove(&first.0);
    assert_eq!(
        run(synchronize(&mut b, &remote)).unwrap().status,
        SyncStatus::WaitingForCompleteBatch
    );
    remote
        .files
        .lock()
        .unwrap()
        .insert(first.0.clone(), first.1.clone());
    let commit = remote
        .files
        .lock()
        .unwrap()
        .iter()
        .find(|(p, bytes)| {
            p.starts_with("commits/")
                && wire::decode_json::<wire::CommitManifest>(bytes.as_slice())
                    .unwrap()
                    .commit_type
                    == wire::CommitType::OplogBatch
        })
        .map(|(p, b)| (p.clone(), b.clone()))
        .unwrap();
    remote.files.lock().unwrap().remove(&commit.0);
    note(&a, "two", "Two");
    // Publish on an independent endpoint view so the writer's verified receipt remains present.
    remote
        .files
        .lock()
        .unwrap()
        .insert(commit.0.clone(), commit.1.clone());
    run(synchronize(&mut a, &remote)).unwrap();
    remote.files.lock().unwrap().remove(&commit.0);
    assert_eq!(
        run(synchronize(&mut b, &remote)).unwrap().status,
        SyncStatus::WaitingForCompleteBatch
    );
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 1);
    remote.files.lock().unwrap().insert(commit.0, commit.1);
    assert_eq!(
        run(synchronize(&mut b, &remote)).unwrap().status,
        SyncStatus::UpToDate
    );
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 3);
}
#[test]
fn external_remote_object_mutation_or_deletion_quarantines_without_clearing_learning() {
    for deletion in [false, true] {
        let remote = MemoryStore::default();
        let mut a = replica();
        let mut b = replica();
        note(&a, "initial", "Initial");
        run(synchronize(&mut a, &remote)).unwrap();
        run(synchronize(&mut b, &remote)).unwrap();
        note(&b, "pending", "Pending local");
        let outbox = sync_outbox(&b).unwrap();
        let path = remote
            .files
            .lock()
            .unwrap()
            .keys()
            .find(|p| p.starts_with("snapshots/"))
            .unwrap()
            .clone();
        if deletion {
            remote.files.lock().unwrap().remove(&path);
        } else {
            let mut files = remote.files.lock().unwrap();
            let bytes = files.get_mut(&path).unwrap();
            bytes[10] ^= 1;
        }
        assert_eq!(
            run(synchronize(&mut b, &remote)).unwrap().status,
            SyncStatus::Quarantined
        );
        assert_eq!(sync_outbox(&b).unwrap(), outbox);
        assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 2);
    }
}
struct UncertainStore {
    inner: MemoryStore,
    fail: std::sync::atomic::AtomicBool,
}

struct UnavailableIncremental(MemoryStore);
impl wire::RemoteSyncStore for UnavailableIncremental {
    type Error = std::io::Error;
    async fn list(&self, p: &str, c: Option<&str>) -> Result<wire::RemotePage, Self::Error> {
        self.0.list(p, c).await
    }
    async fn get(&self, p: &str, m: usize) -> Result<Vec<u8>, Self::Error> {
        if p.starts_with("oplogs/") {
            return Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
        }
        self.0.get(p, m).await
    }
    async fn put_immutable(&self, p: &str, b: &[u8]) -> Result<wire::PutOutcome, Self::Error> {
        self.0.put_immutable(p, b).await
    }
}

#[test]
fn replacement_download_failure_keeps_original_learning_requests_and_remote_unchanged() {
    let remote = MemoryStore::default();
    let mut cloud = replica();
    run(synchronize(&mut cloud, &remote)).unwrap();
    note(&cloud, "incremental", "Cloud incremental");
    run(synchronize(&mut cloud, &remote)).unwrap();
    let remote = UnavailableIncremental(remote);
    let files = remote.0.files.lock().unwrap().clone();
    let mut local = replica();
    note(&local, "original", "Original local");
    let pending = sync_outbox(&local).unwrap();
    assert!(
        run(connect_sync_dataset(
            &mut local,
            &remote,
            FirstConnectChoice::ReplaceLocal,
            |_| Ok(())
        ))
        .is_err()
    );
    assert_eq!(
        list_grammar(&local, "", "created-asc").unwrap()[0].title,
        "Original local"
    );
    assert_eq!(sync_outbox(&local).unwrap(), pending);
    assert_eq!(*remote.0.files.lock().unwrap(), files);
}
impl wire::RemoteSyncStore for UncertainStore {
    type Error = std::io::Error;
    async fn list(&self, p: &str, c: Option<&str>) -> Result<wire::RemotePage, Self::Error> {
        self.inner.list(p, c).await
    }
    async fn get(&self, p: &str, m: usize) -> Result<Vec<u8>, Self::Error> {
        self.inner.get(p, m).await
    }
    async fn put_immutable(&self, p: &str, b: &[u8]) -> Result<wire::PutOutcome, Self::Error> {
        let result = self.inner.put_immutable(p, b).await?;
        if p.starts_with("commits/") && self.fail.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return Err(std::io::Error::from(std::io::ErrorKind::TimedOut));
        }
        Ok(result)
    }
}
#[test]
fn reserved_drive_ids_follow_the_frozen_object_and_commit_paths() {
    let mut db = replica();
    note(&db, "initial", "Reserved upload");
    let batch = freeze_sync_batch(&mut db).unwrap().unwrap();
    let read = || {
        db.query_row(
            "SELECT remote_file_id,commit_remote_file_id FROM sync_batches WHERE batch_id=?1",
            [&batch.manifest.commit_id],
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, Option<String>>(1)?,
                ))
            },
        )
        .unwrap()
    };
    retain_sync_batch_drive_id(&db, &batch.manifest.objects[0].path, "object-file").unwrap();
    assert_eq!(read(), (Some("object-file".into()), None));
    retain_sync_batch_drive_id(&db, "oplogs/not-in-this-batch.jsonl", "unrelated-file").unwrap();
    assert_eq!(read(), (Some("object-file".into()), None));
    retain_sync_batch_drive_id(
        &db,
        &format!("commits/{}.json", batch.manifest.commit_id),
        "commit-file",
    )
    .unwrap();
    assert_eq!(
        read(),
        (Some("object-file".into()), Some("commit-file".into()))
    );
}

#[test]
fn uncertain_commit_retry_recovers_identical_object_and_preserves_durable_batch() {
    let remote = UncertainStore {
        inner: MemoryStore::default(),
        fail: std::sync::atomic::AtomicBool::new(true),
    };
    let mut a = replica();
    note(&a, "initial", "Initial");
    assert!(run(synchronize(&mut a, &remote)).is_err());
    let frozen = freeze_sync_batch(&mut a).unwrap().unwrap();
    let before = sync_outbox(&a).unwrap();
    note(&a, "continued", "Learned while offline");
    assert_eq!(
        freeze_sync_batch(&mut a).unwrap().unwrap().manifest,
        frozen.manifest
    );
    assert_eq!(
        run(synchronize(&mut a, &remote)).unwrap().status,
        SyncStatus::UpToDate
    );
    let mut b = replica();
    run(synchronize(&mut b, &remote)).unwrap();
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 2);
    assert_eq!(before[0], sync_outbox(&a).unwrap()[0]);
}
#[test]
fn explicit_new_dataset_preserves_local_learning_and_does_not_modify_old_cloud() {
    let old = MemoryStore::default();
    let new = MemoryStore::default();
    let mut a = replica();
    note(&a, "initial", "Initial");
    run(synchronize(&mut a, &old)).unwrap();
    let files = old.files.lock().unwrap().clone();
    let dataset = sync_state(&a).unwrap().dataset_id;
    run(connect_sync_dataset(
        &mut a,
        &new,
        FirstConnectChoice::NewDataset,
        |_| Ok(()),
    ))
    .unwrap();
    assert_ne!(sync_state(&a).unwrap().dataset_id, dataset);
    assert_eq!(*old.files.lock().unwrap(), files);
    assert_eq!(list_grammar(&a, "", "created-asc").unwrap().len(), 1);
    let mut b = replica();
    run(synchronize(&mut b, &new)).unwrap();
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 1);
}
struct LearningDuringUpload {
    inner: MemoryStore,
    hook: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}
impl wire::RemoteSyncStore for LearningDuringUpload {
    type Error = std::io::Error;
    async fn list(&self, p: &str, c: Option<&str>) -> Result<wire::RemotePage, Self::Error> {
        self.inner.list(p, c).await
    }
    async fn get(&self, p: &str, m: usize) -> Result<Vec<u8>, Self::Error> {
        self.inner.get(p, m).await
    }
    async fn put_immutable(&self, p: &str, b: &[u8]) -> Result<wire::PutOutcome, Self::Error> {
        let result = self.inner.put_immutable(p, b).await?;
        if p.starts_with("oplogs/") {
            let hook = { self.hook.lock().unwrap().take() };
            if let Some(hook) = hook {
                hook();
            }
        }
        Ok(result)
    }
}
#[test]
fn learning_committed_during_upload_survives_reopen_and_next_cycle() {
    let path = std::env::temp_dir().join(format!(
        "lexique-sync-upload-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut a = Connection::open(&path).unwrap();
    initialize(&a).unwrap();
    let remote = LearningDuringUpload {
        inner: MemoryStore::default(),
        hook: Mutex::new(None),
    };
    note(&a, "initial", "Initial");
    run(synchronize(&mut a, &remote)).unwrap();
    note(&a, "pending", "Before upload");
    let hook_path = path.clone();
    *remote.hook.lock().unwrap() = Some(Box::new(move || {
        let db = Connection::open(&hook_path).unwrap();
        initialize(&db).unwrap();
        note(&db, "during-upload", "Saved during upload");
    }));
    let frozen = freeze_sync_batch(&mut a).unwrap().unwrap();
    assert_eq!(frozen.manifest.objects[0].record_count, 1);
    let result = run(synchronize(&mut a, &remote)).unwrap();
    assert_eq!(result.pending, 1);
    drop(a);
    let mut a = Connection::open(&path).unwrap();
    initialize(&a).unwrap();
    run(synchronize(&mut a, &remote)).unwrap();
    let mut b = replica();
    run(synchronize(&mut b, &remote)).unwrap();
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 3);
    drop(a);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn checkpoint_threshold_counts_remote_segments_and_resets_after_publication() {
    let remote = MemoryStore::default();
    let mut a = replica();
    let mut b = replica();
    run(synchronize(&mut a, &remote)).unwrap();
    run(synchronize(&mut b, &remote)).unwrap();
    for i in 0..49 {
        create_category(&a, &format!("Category {i}")).unwrap();
        run(synchronize(&mut a, &remote)).unwrap();
    }
    let checkpoints = || {
        remote
            .files
            .lock()
            .unwrap()
            .values()
            .filter(|bytes| {
                wire::decode_json::<wire::CommitManifest>(bytes.as_slice())
                    .is_ok_and(|m| m.commit_type == wire::CommitType::Checkpoint)
            })
            .count()
    };
    assert_eq!(checkpoints(), 1);
    run(synchronize(&mut b, &remote)).unwrap();
    let segments: i64 = b
        .query_row(
            "SELECT segments_since_checkpoint FROM sync_state",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(segments, 49);
    create_category(&b, "Fiftieth segment").unwrap();
    run(synchronize(&mut b, &remote)).unwrap();
    assert_eq!(checkpoints(), 2);
    assert_eq!(
        b.query_row(
            "SELECT ops_since_checkpoint+segments_since_checkpoint FROM sync_state",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn frozen_batches_preserve_complete_transaction_groups_at_operation_threshold() {
    let mut a = replica();
    create_category(&a, "Threshold seed").unwrap();
    repeat_last_outbox_operation(&mut a, 1999);
    let category = create_category(&a, "Compound").unwrap();
    let saved = save_grammar(
        &a,
        &GrammarSaveRequest {
            operation: "compound".into(),
            id: None,
            revision: None,
            title: "Compound note".into(),
            body: "Body".into(),
            category_ids: vec![category.id],
        },
        100,
    )
    .unwrap();
    let batch = freeze_sync_batch(&mut a).unwrap().unwrap();
    assert_eq!(batch.manifest.objects[0].record_count, 2000);
    a.execute("UPDATE sync_batches SET state='published'", [])
        .unwrap();
    let next = freeze_sync_batch(&mut a).unwrap().unwrap();
    let records = wire::decode_jsonl::<wire::OplogRecord>(
        next.objects[0].as_slice(),
        wire::ObjectRole::Oplog,
    )
    .unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].tx_group_id, records[1].tx_group_id);
    assert_eq!(saved.record.title, "Compound note");
}

#[test]
fn unsupported_protocol_encryption_and_changed_dataset_metadata_preserve_pending_learning() {
    for mutation in ["protocol_version", "encryption", "created_at"] {
        let remote = MemoryStore::default();
        let mut a = replica();
        note(&a, "seed", "Seed");
        run(synchronize(&mut a, &remote)).unwrap();
        note(&a, "pending", "Pending");
        let outbox = sync_outbox(&a).unwrap();
        let mut files = remote.files.lock().unwrap();
        let mut metadata: serde_json::Value =
            serde_json::from_slice(&files["dataset.json"]).unwrap();
        metadata[mutation] = match mutation {
            "protocol_version" => 2.into(),
            "encryption" => "future".into(),
            _ => "2026-12-02T00:00:00Z".into(),
        };
        files.insert(
            "dataset.json".into(),
            serde_json::to_vec(&metadata).unwrap(),
        );
        drop(files);
        let result = run(synchronize(&mut a, &remote));
        if mutation == "created_at" {
            assert_eq!(result.unwrap().status, SyncStatus::Quarantined);
        } else {
            assert!(result.is_err());
        }
        assert_eq!(sync_outbox(&a).unwrap(), outbox);
        assert_eq!(list_grammar(&a, "", "created-asc").unwrap().len(), 2);
        assert_eq!(
            a.query_row("SELECT status FROM sync_state", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            if mutation == "created_at" {
                "quarantined"
            } else {
                "upgrade_required"
            }
        );
    }
}

#[test]
fn operation_threshold_publishes_checkpoint_and_keeps_later_changes_counted() {
    let remote = MemoryStore::default();
    let mut a = replica();
    run(synchronize(&mut a, &remote)).unwrap();
    let mut settings = review_settings(&a).unwrap();
    settings.retention_percent = 91;
    set_review_settings(&a, &settings).unwrap();
    repeat_last_outbox_operation(&mut a, 2000);
    let report = run(synchronize(&mut a, &remote)).unwrap();
    assert_eq!(report.published, 2);
    assert_eq!(
        remote
            .files
            .lock()
            .unwrap()
            .values()
            .filter(
                |bytes| wire::decode_json::<wire::CommitManifest>(bytes.as_slice())
                    .is_ok_and(|m| m.commit_type == wire::CommitType::Checkpoint)
            )
            .count(),
        2
    );
    create_category(&a, "After checkpoint").unwrap();
    run(synchronize(&mut a, &remote)).unwrap();
    assert_eq!(
        a.query_row("SELECT ops_since_checkpoint FROM sync_state", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn byte_threshold_and_oversized_group_preserve_durable_outbox() {
    let mut a = replica();
    let body = "x".repeat(20_000);
    save_grammar(
        &a,
        &GrammarSaveRequest {
            operation: "large-seed".into(),
            id: None,
            revision: None,
            title: "Large seed".into(),
            body: body.clone(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap();
    let tx = a.transaction().unwrap();
    tx.execute("WITH RECURSIVE fixture(n) AS (VALUES(2) UNION ALL SELECT n+1 FROM fixture WHERE n<850) INSERT INTO sync_outbox(seq,replica_id,op_id,tx_group_id,op_type,entity_kind,entity_sync_id,payload_json,created_at) SELECT n,o.replica_id,printf('%032x',n),o.tx_group_id,o.op_type,o.entity_kind,o.entity_sync_id,json_set(o.payload_json,'$.seq',CAST(n AS TEXT),'$.op_id',printf('%032x',n),'$.entity.parent_op_id',CASE WHEN n=2 THEN o.op_id ELSE printf('%032x',n-1) END),o.created_at FROM fixture CROSS JOIN sync_outbox o WHERE o.seq=1",[]).unwrap();
    tx.execute("UPDATE sync_state SET next_seq=851 WHERE id=1", [])
        .unwrap();
    tx.commit().unwrap();
    // Synthetic whole-group fixture exercises the protocol hard bound without giant user imports.
    a.execute("UPDATE sync_outbox SET tx_group_id='whole-group',payload_json=json_set(payload_json,'$.tx_group_id','whole-group')",[]).unwrap();
    assert!(freeze_sync_batch(&mut a).is_err());
    assert_eq!(
        a.query_row("SELECT count(*) FROM sync_batches", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        a.query_row(
            "SELECT count(*) FROM sync_outbox WHERE batch_id IS NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        850
    );
    a.execute("UPDATE sync_outbox SET tx_group_id=op_id,payload_json=json_set(payload_json,'$.tx_group_id',op_id)",[]).unwrap();
    let batch = freeze_sync_batch(&mut a).unwrap().unwrap();
    assert!(batch.objects[0].len() >= 4 * 1024 * 1024);
    assert!(batch.objects[0].len() < 4 * 1024 * 1024 + 30_000);
    assert!(batch.manifest.objects[0].record_count < 850);
}

#[test]
fn merge_republishes_restored_card_history_and_category_membership() {
    let remote = MemoryStore::default();
    let mut cloud = replica();
    run(synchronize(&mut cloud, &remote)).unwrap();
    let mut source = replica();
    let n = note(&source, "restored", "Restored card");
    let n = save_grammar_card(
        &source,
        &GrammarCardRequest {
            operation: "restored-card".into(),
            id: n.id,
            revision: n.revision,
            question: "Question".into(),
            answer: "Answer".into(),
        },
        101,
    )
    .unwrap()
    .record;
    let card = n.card.unwrap().id;
    rate_card(
        &mut source,
        &RatingRequest {
            operation: "legacy-rating".into(),
            card_id: card,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_100,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let category = create_category(&source, "Restored category").unwrap();
    bulk_classify(
        &source,
        &CategoryBulkRequest {
            record_kind: "grammar".into(),
            ids: vec![n.id],
            category_id: category.id,
            action: "add".into(),
        },
    )
    .unwrap();
    let snapshot = export_learning_snapshot(&mut source, 1_800_000_101).unwrap();
    let mut local = replica();
    import_learning_snapshot(&mut local, &snapshot, 1_800_000_101).unwrap();
    assert!(sync_outbox(&local).unwrap().is_empty());
    rate_card(
        &mut local,
        &RatingRequest {
            operation: "restored-pending-rating".into(),
            card_id: card,
            expected_revision: review_progress(&source, card).unwrap().revision,
            rating: Rating::Good,
            now: 1_800_001_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    set_review_paused(&mut local, n.id, true).unwrap();
    let sid = sync_identity(&local, wire::EntityKind::Card, card)
        .unwrap()
        .sync_id;
    let expected = review_progress(&local, card).unwrap().card;
    run(connect_sync_dataset(
        &mut local,
        &remote,
        FirstConnectChoice::Merge,
        |_| Ok(()),
    ))
    .unwrap();
    assert!(
        sync_outbox(&local)
            .unwrap()
            .iter()
            .map(|op| &op.tx_group_id)
            .collect::<std::collections::HashSet<_>>()
            .len()
            >= 3
    );
    run(synchronize(&mut cloud, &remote)).unwrap();
    let received = sync_local_id(&cloud, wire::EntityKind::Card, &sid)
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(review_progress(&cloud, received).unwrap().card).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
    assert_eq!(sync_card_history(&cloud, &sid).unwrap().len(), 2);
    let id = list_grammar(&cloud, "", "created-asc").unwrap()[0].id;
    assert_eq!(get_grammar(&cloud, id).unwrap().category_ids.len(), 1);
}

#[test]
fn metadata_only_preview_waits_without_binding_or_uploading() {
    let remote = MemoryStore::default();
    let mut cloud = replica();
    run(synchronize(&mut cloud, &remote)).unwrap();
    remote
        .files
        .lock()
        .unwrap()
        .retain(|path, _| path == "dataset.json");
    let preview = run(preview_sync_dataset(&remote)).unwrap();
    assert!(!preview.ready);
    assert_eq!(preview.report.status, SyncStatus::WaitingForCompleteBatch);
    assert_eq!(remote.files.lock().unwrap().len(), 1);
    let prepared = run(prepare_sync_replacement(&remote)).unwrap();
    assert!(prepared.checkpoint.is_none());
    assert_eq!(prepared.report.status, SyncStatus::WaitingForCompleteBatch);
}

#[test]
fn first_merge_preserves_deleted_card_history_and_quota_in_a_complete_checkpoint() {
    let remote = MemoryStore::default();
    let mut cloud = replica();
    run(synchronize(&mut cloud, &remote)).unwrap();
    let mut source = replica();
    let n = note(&source, "deleted-seed", "Deleted history");
    let n = save_grammar_card(
        &source,
        &GrammarCardRequest {
            operation: "deleted-card".into(),
            id: n.id,
            revision: n.revision,
            question: "Question".into(),
            answer: "Answer".into(),
        },
        101,
    )
    .unwrap()
    .record;
    let card = n.card.unwrap().id;
    let sid = sync_identity(&source, wire::EntityKind::Card, card)
        .unwrap()
        .sync_id;
    rate_card(
        &mut source,
        &RatingRequest {
            operation: "deleted-rating".into(),
            card_id: card,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_100,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let n = get_grammar(&source, n.id).unwrap();
    delete_grammar(&source, n.id, n.revision).unwrap();
    let snapshot = export_learning_snapshot(&mut source, 1_800_000_101).unwrap();
    let mut local = replica();
    import_learning_snapshot(&mut local, &snapshot, 1_800_000_101).unwrap();
    run(connect_sync_dataset(
        &mut local,
        &remote,
        FirstConnectChoice::Merge,
        |_| Ok(()),
    ))
    .unwrap();
    run(synchronize(&mut cloud, &remote)).unwrap();
    assert!(list_grammar(&cloud, "", "created-asc").unwrap().is_empty());
    assert_eq!(
        sync_card_history(&cloud, &sid).unwrap(),
        sync_card_history(&local, &sid).unwrap()
    );
    let received = export_learning_snapshot(&mut cloud, 1_800_000_101).unwrap();
    assert_eq!(
        serde_json::to_value(received.retained_review_usage).unwrap(),
        serde_json::to_value(snapshot.retained_review_usage).unwrap()
    );
    assert_eq!(
        received.deleted_grammar_operations,
        snapshot.deleted_grammar_operations
    );
    assert_eq!(
        serde_json::to_value(&received.sync_learning.as_ref().unwrap().tombstones).unwrap(),
        serde_json::to_value(&snapshot.sync_learning.as_ref().unwrap().tombstones).unwrap()
    );
}

#[test]
fn quarantine_write_failure_preserves_the_original_protocol_error() {
    let remote = MemoryStore::default();
    remote
        .files
        .lock()
        .unwrap()
        .insert("dataset.json".into(), b"{".to_vec());
    let mut local = replica();
    let original = run(synchronize(&mut local, &remote))
        .unwrap_err()
        .to_string();
    local.execute_batch("CREATE TRIGGER fail_quarantine BEFORE UPDATE OF status ON sync_state WHEN NEW.status='quarantined' BEGIN SELECT RAISE(ABORT,'quarantine fixture failure'); END;").unwrap();
    let error = run(synchronize(&mut local, &remote))
        .unwrap_err()
        .to_string();
    assert!(error.contains(&original));
    assert!(error.contains("quarantine fixture failure"));
}

#[test]
fn merge_publishes_legacy_records_and_allows_disconnected_dataset_history() {
    let old_remote = MemoryStore::default();
    let remote = MemoryStore::default();
    let mut cloud = replica();
    let mut local = replica();
    note(&local, "old-cloud", "Old cloud record");
    run(synchronize(&mut local, &old_remote)).unwrap();
    let old_files = old_remote.files.lock().unwrap().clone();
    note(&local, "old-pending", "Old frozen pending record");
    let frozen = freeze_sync_batch(&mut local).unwrap().unwrap();
    let published: i64 = local
        .query_row(
            "SELECT count(*) FROM sync_batches WHERE state='published'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let legacy = note(&local, "restored-local", "Restored without outbox");
    local.execute("DELETE FROM sync_outbox WHERE entity_sync_id=(SELECT sync_id FROM sync_entity_identities WHERE entity_kind='grammar' AND local_id=?1)", [legacy.id]).unwrap();
    local.execute("UPDATE sync_entity_identities SET parent_op_id=NULL WHERE entity_kind='grammar' AND local_id=?1", [legacy.id]).unwrap();
    note(&cloud, "new-cloud", "New cloud record");
    run(synchronize(&mut cloud, &remote)).unwrap();
    run(connect_sync_dataset(
        &mut local,
        &remote,
        FirstConnectChoice::Merge,
        |_| Ok(()),
    ))
    .unwrap();
    run(synchronize(&mut cloud, &remote)).unwrap();
    assert_eq!(list_grammar(&cloud, "", "created-asc").unwrap().len(), 4);
    let archived: Vec<u8> = local
        .query_row(
            "SELECT snapshot_jsonl FROM sync_batches WHERE batch_id=?1",
            [&frozen.batch_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(archived, frozen.objects.concat());
    assert!(
        local
            .query_row(
                "SELECT count(*) FROM sync_batches WHERE state='published'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap()
            >= published
    );
    assert_eq!(*old_remote.files.lock().unwrap(), old_files);
}

#[test]
fn first_connect_preview_counts_post_checkpoint_operations_without_writing_remote() {
    let remote = MemoryStore::default();
    let mut db = replica();
    run(synchronize(&mut db, &remote)).unwrap();
    note(&db, "preview-post-checkpoint", "Remote grammar");
    run(synchronize(&mut db, &remote)).unwrap();
    let files = remote.files.lock().unwrap().len();
    let before = sync_outbox(&db).unwrap();
    let preview = run(preview_sync_dataset(&remote)).unwrap();
    assert_eq!(preview.summary.vocabulary, 0);
    assert_eq!(preview.summary.grammar, 1);
    assert_eq!(preview.summary.categories, 0);
    assert!(preview.summary.recent_update.is_some());
    assert!(preview.ready);
    assert_eq!(remote.files.lock().unwrap().len(), files);
    assert_eq!(sync_outbox(&db).unwrap(), before);
}

#[test]
fn checkpoint_only_category_preview_has_a_recent_update() {
    let remote = MemoryStore::default();
    let mut db = replica();
    create_category(&db, "Category before checkpoint").unwrap();
    run(synchronize(&mut db, &remote)).unwrap();
    let preview = run(preview_sync_dataset(&remote)).unwrap();
    assert!(preview.ready);
    assert_eq!(preview.summary.categories, 1);
    assert!(preview.summary.recent_update.is_some());
}

#[test]
fn cloned_pending_operations_already_published_by_original_are_not_republished() {
    let remote = MemoryStore::default();
    let mut original = replica();
    run(synchronize(&mut original, &remote)).unwrap();
    note(&original, "copied-operation", "Copied pending");
    let pending = sync_outbox(&original).unwrap();
    let mut clone = Connection::open_in_memory().unwrap();
    rusqlite::backup::Backup::new(&original, &mut clone)
        .unwrap()
        .run_to_completion(100, std::time::Duration::ZERO, None)
        .unwrap();
    rotate_sync_replica(&mut clone).unwrap();
    run(synchronize(&mut original, &remote)).unwrap();
    let files = remote.files.lock().unwrap().clone();
    let report = run(synchronize(&mut clone, &remote)).unwrap();
    assert_eq!(
        report.published, 0,
        "a remotely confirmed copied operation is not pending"
    );
    let current = remote.files.lock().unwrap();
    assert!(
        files
            .iter()
            .all(|(path, bytes)| current.get(path) == Some(bytes))
    );
    assert!(
        current
            .keys()
            .filter(|path| !files.contains_key(*path))
            .all(|path| path.starts_with("acks/")),
        "only the rotated replica acknowledgment may be added"
    );
    assert_eq!(sync_outbox(&clone).unwrap(), pending);
    assert_eq!(report.pending, 0);
}
