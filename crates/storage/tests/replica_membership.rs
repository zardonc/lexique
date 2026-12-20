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
    assert_eq!(published[0].platform, wire::ReplicaPlatform::Windows);
}

fn join(owner: &Connection, cloud: &Cloud) -> Connection {
    let mut other = db();
    let state = sync_state(owner).unwrap();
    bind_sync_dataset(&mut other, &state.dataset_id, state.epoch).unwrap();
    run(synchronize(&mut other, cloud)).unwrap();
    other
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
