use lexique_sync::*;

const DATASET: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const REPLICA: &str = "11111111111111111111111111111111";
const OTHER: &str = "22222222222222222222222222222222";

fn checkpoint(id: char, epoch: u32, frontier: &[(String, Counter)]) -> VerifiedCheckpoint {
    let mut records: Vec<SnapshotRecord> =
        serde_json::from_slice(include_bytes!("fixtures/checkpoint.json")).unwrap();
    let mut manifest: CommitManifest =
        decode_json(include_bytes!("fixtures/commit.json").as_slice()).unwrap();
    manifest.commit_id = id.to_string().repeat(32);
    manifest.epoch = epoch;
    manifest.covered_frontier = frontier.iter().cloned().collect();
    let SnapshotRecord::Header(header) = &mut records[0] else {
        panic!("header");
    };
    header.checkpoint_id = manifest.commit_id.clone();
    header.metadata.epoch = epoch;
    header.covered_frontier = manifest.covered_frontier.clone();
    let bytes = encode_jsonl(&records, ObjectRole::Snapshot).unwrap();
    manifest.objects[0].sha256 = sha256(&bytes);
    manifest.objects[0].bytes = bytes.len() as u32;
    manifest.objects[0].record_count = records.len() as u32;
    verify_checkpoint(&manifest, &[&bytes]).unwrap()
}

#[test]
fn checkpoint_selection_uses_epoch_then_dominance_then_largest_id() {
    let candidates = [
        checkpoint('f', 1, &[(REPLICA.into(), Counter(99))]),
        checkpoint('c', 2, &[(REPLICA.into(), Counter(4))]),
        checkpoint('a', 2, &[(REPLICA.into(), Counter(5))]),
        checkpoint('b', 2, &[(OTHER.into(), Counter(8))]),
    ];
    // c is dominated by a; a and b are concurrent, so b wins lexically.
    for order in [[0, 1, 2, 3], [3, 2, 1, 0], [1, 3, 0, 2], [2, 0, 3, 1]] {
        let ordered = order.map(|index| &candidates[index]);
        assert_eq!(
            select_checkpoint(&ordered)
                .unwrap()
                .unwrap()
                .manifest()
                .commit_id,
            "b".repeat(32)
        );
    }
    assert!(select_checkpoint(&[]).unwrap().is_none());
}

#[test]
fn a_rejoin_checkpoint_supersedes_its_parent_even_without_new_rating_operations() {
    let parent = checkpoint('f', 2, &[(OTHER.into(), Counter(0))]);
    let mut records = parent.records().to_vec();
    let mut manifest = parent.manifest().clone();
    manifest.commit_id = "a".repeat(32);
    manifest.parent_commit_ids = vec![parent.manifest().commit_id.clone()];
    manifest.covered_frontier = [(REPLICA.into(), Counter(0))].into();
    let SnapshotRecord::Header(header) = &mut records[0] else {
        panic!("header");
    };
    header.checkpoint_id = manifest.commit_id.clone();
    header.covered_frontier = manifest.covered_frontier.clone();
    let bytes = encode_jsonl(&records, ObjectRole::Snapshot).unwrap();
    manifest.objects[0].sha256 = sha256(&bytes);
    manifest.objects[0].bytes = bytes.len() as u32;
    let rejoin = verify_checkpoint(&manifest, &[&bytes]).unwrap();
    for ordered in [[&parent, &rejoin], [&rejoin, &parent]] {
        assert_eq!(
            select_checkpoint(&ordered)
                .unwrap()
                .unwrap()
                .manifest()
                .commit_id,
            "a".repeat(32)
        );
    }
}

fn records(start: u64, end: u64, group: &str) -> Vec<OplogRecord> {
    (start..=end)
        .map(|seq| OplogRecord {
            protocol_version: 1,
            dataset_id: DATASET.into(),
            epoch: 1,
            replica_id: REPLICA.into(),
            seq: Counter(seq),
            op_id: format!("op-{seq}"),
            tx_group_id: group.into(),
            entity: Some(EntityIdentity {
                entity_kind: EntityKind::Vocabulary,
                sync_id: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
                generation: Counter(1),
                parent_op_id: None,
            }),
            created_at: "2026-12-01T12:00:00Z".into(),
            operation: Operation::VocabSetPaused(Paused { paused: true }),
        })
        .collect()
}

fn manifest(segments: &[Vec<OplogRecord>]) -> (CommitManifest, Vec<Vec<u8>>) {
    let mut manifest: CommitManifest =
        decode_json(include_bytes!("fixtures/commit.json").as_slice()).unwrap();
    manifest.commit_type = CommitType::OplogBatch;
    manifest.covered_frontier =
        [(REPLICA.into(), segments.last().unwrap().last().unwrap().seq)].into();
    let bytes: Vec<Vec<u8>> = segments
        .iter()
        .map(|records| encode_jsonl(records, ObjectRole::Oplog).unwrap())
        .collect();
    manifest.objects = segments
        .iter()
        .zip(&bytes)
        .map(|(records, bytes)| ObjectDescriptor {
            role: ObjectRole::Oplog,
            path: format!(
                "oplogs/{REPLICA}/{}-{}-{}.jsonl",
                records[0].seq.0,
                records.last().unwrap().seq.0,
                &sha256(bytes)[..12]
            ),
            sha256: sha256(bytes),
            bytes: bytes.len() as u32,
            record_count: records.len() as u32,
            start_seq: Some(records[0].seq),
            end_seq: Some(records.last().unwrap().seq),
        })
        .collect();
    (manifest, bytes)
}

#[test]
fn committed_segments_require_contiguous_frontier_and_unsplit_transactions() {
    let base: Frontier = [(REPLICA.into(), Counter(4))].into();
    let segments = [records(5, 6, "tx-a"), records(7, 8, "tx-b")];
    let (commit, bytes) = manifest(&segments);
    let inputs: Vec<&[u8]> = bytes.iter().map(Vec::as_slice).collect();
    let verified = verify_oplog_batch(&commit, &inputs, &base).unwrap();
    assert_eq!(
        verified.covered_frontier(),
        &[(REPLICA.into(), Counter(8))].into()
    );
    assert_eq!(verified.records().len(), 4);
    assert!(matches!(
        verify_oplog_batch(&commit, &inputs[..1], &base),
        Err(ProtocolError::IncompleteBatch(_))
    ));
    assert!(matches!(
        verify_oplog_batch(&commit, &inputs, &Frontier::new()),
        Err(ProtocolError::IncompleteBatch(_))
    ));
    let (commit, bytes) = manifest(&[records(5, 6, "tx-a"), records(7, 8, "tx-a")]);
    let inputs: Vec<&[u8]> = bytes.iter().map(Vec::as_slice).collect();
    assert!(verify_oplog_batch(&commit, &inputs, &base).is_err());
    let (mut commit, bytes) = manifest(&segments);
    commit.covered_frontier.insert(OTHER.into(), Counter(1));
    let inputs: Vec<&[u8]> = bytes.iter().map(Vec::as_slice).collect();
    assert!(matches!(
        verify_oplog_batch(&commit, &inputs, &base),
        Err(ProtocolError::IncompleteBatch(_))
    ));
}

#[test]
fn checkpoint_requires_a_matching_header_and_all_settings() {
    let mut records: Vec<SnapshotRecord> =
        serde_json::from_slice(include_bytes!("fixtures/checkpoint.json")).unwrap();
    let mut commit: CommitManifest =
        decode_json(include_bytes!("fixtures/commit.json").as_slice()).unwrap();
    for mode in 0..3 {
        let mut malformed = records.clone();
        match mode {
            0 => {
                malformed.remove(0);
            }
            1 => {
                let SnapshotRecord::Header(header) = &mut malformed[0] else {
                    panic!("header");
                };
                header.metadata.dataset_id = "b".repeat(32);
            }
            _ => {
                malformed.retain(|record| !matches!(record, SnapshotRecord::Settings(_)));
            }
        }
        let bytes = encode_jsonl(&malformed, ObjectRole::Snapshot).unwrap();
        commit.objects[0].bytes = bytes.len() as u32;
        commit.objects[0].sha256 = sha256(&bytes);
        commit.objects[0].record_count = malformed.len() as u32;
        assert!(verify_checkpoint(&commit, &[&bytes]).is_err());
    }
    records.push(records[0].clone());
    let bytes = encode_jsonl(&records, ObjectRole::Snapshot).unwrap();
    commit.objects[0].bytes = bytes.len() as u32;
    commit.objects[0].sha256 = sha256(&bytes);
    commit.objects[0].record_count = records.len() as u32;
    assert!(verify_checkpoint(&commit, &[&bytes]).is_err());
}
