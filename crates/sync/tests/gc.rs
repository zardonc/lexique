use lexique_sync::*;

const REPLICA: &str = "11111111111111111111111111111111";
const OTHER: &str = "22222222222222222222222222222222";

fn checkpoint(id: char, seq: u64) -> VerifiedCheckpoint {
    let mut records: Vec<SnapshotRecord> =
        serde_json::from_slice(include_bytes!("fixtures/checkpoint.json")).unwrap();
    let mut manifest: CommitManifest =
        decode_json(include_bytes!("fixtures/commit.json").as_slice()).unwrap();
    manifest.commit_id = id.to_string().repeat(32);
    manifest.covered_frontier = [(REPLICA.into(), Counter(seq))].into();
    let SnapshotRecord::Header(header) = &mut records[0] else {
        panic!("header")
    };
    header.checkpoint_id = manifest.commit_id.clone();
    header.covered_frontier = manifest.covered_frontier.clone();
    let bytes = encode_jsonl(&records, ObjectRole::Snapshot).unwrap();
    manifest.objects[0].path = format!("snapshots/{}/part.jsonl", manifest.commit_id);
    manifest.objects[0].sha256 = sha256(&bytes);
    manifest.objects[0].bytes = bytes.len() as u32;
    manifest.objects[0].record_count = records.len() as u32;
    verify_checkpoint(&manifest, &[&bytes]).unwrap()
}

fn ack(checkpoint: &CommitManifest, replica: &str) -> ReplicaAck {
    ReplicaAck {
        protocol_version: 1,
        dataset_id: checkpoint.dataset_id.clone(),
        epoch: 1,
        replica_id: replica.into(),
        ack_id: "d".repeat(32),
        checkpoint_id: checkpoint.commit_id.clone(),
        covered_frontier: checkpoint.covered_frontier.clone(),
        platform: ReplicaPlatform::Web,
        first_sync_at: "2026-12-20T00:00:00Z".into(),
        last_sync_at: "2026-12-20T00:00:00Z".into(),
    }
}

fn segment(id: char, start: u64, end: u64) -> CommitManifest {
    let mut m = checkpoint('a', end).manifest().clone();
    m.commit_id = id.to_string().repeat(32);
    m.commit_type = CommitType::OplogBatch;
    m.objects[0].role = ObjectRole::Oplog;
    m.objects[0].path = format!("oplogs/{REPLICA}/{start}-{end}.jsonl");
    m.objects[0].start_seq = Some(Counter(start));
    m.objects[0].end_seq = Some(Counter(end));
    m.objects[0].record_count = (end - start + 1) as u32;
    m
}

#[test]
fn confirmed_dual_checkpoints_retain_the_recovery_chain_and_replace_only_covered_transport() {
    let previous = checkpoint('b', 3);
    let latest = checkpoint('c', 6);
    let request = GcRequest {
        dataset_id: latest.manifest().dataset_id.clone(),
        epoch: 1,
        commit_id: "e".repeat(32),
        parent_replacement_id: None,
        manifests: vec![
            previous.manifest().clone(),
            latest.manifest().clone(),
            segment('f', 1, 3),
            segment('a', 4, 6),
        ],
        acks: vec![
            ack(latest.manifest(), REPLICA),
            ack(latest.manifest(), OTHER),
        ],
        membership: None,
        known_replicas: [REPLICA.into(), OTHER.into()].into(),
        frontier: [(REPLICA.into(), Counter(6))].into(),
        conflicts: false,
        pending_outbox: false,
    };
    let replacement = plan_gc(&request, &[&latest, &previous])
        .unwrap()
        .expect("all replicas durably confirmed the latest checkpoint");
    assert_eq!(replacement.previous.commit_id, "b".repeat(32));
    assert_eq!(replacement.latest.commit_id, "c".repeat(32));
    assert_eq!(replacement.cleanup_frontier[REPLICA], Counter(3));
    assert_eq!(
        replacement
            .obsolete_commits
            .iter()
            .map(|m| &m.commit_id)
            .collect::<Vec<_>>(),
        vec![&"f".repeat(32)]
    );
    assert_eq!(
        replacement
            .retained_chain
            .iter()
            .map(|m| &m.commit_id)
            .collect::<Vec<_>>(),
        vec![&"a".repeat(32)]
    );
    assert!(
        verify_gc_replay(
            &replacement,
            &latest,
            latest.records(),
            &latest.manifest().covered_frontier
        )
        .unwrap()
    );
    for kind in ["undo", "rating", "usage", "grammar"] {
        let mut recovered = latest.records().to_vec();
        recovered.retain(|r| {
            !matches!(
                (kind, r),
                ("undo", SnapshotRecord::Undo(_))
                    | ("rating", SnapshotRecord::Rating(_))
                    | ("usage", SnapshotRecord::RetainedReviewUsage(_))
                    | ("grammar", SnapshotRecord::Grammar(_))
            )
        });
        assert!(
            !verify_gc_replay(
                &replacement,
                &latest,
                &recovered,
                &latest.manifest().covered_frontier
            )
            .unwrap(),
            "{kind}"
        );
    }
}

#[test]
fn missing_ack_old_baseline_gap_conflict_and_unpublished_outbox_each_block_collection() {
    let previous = checkpoint('b', 3);
    let latest = checkpoint('c', 6);
    let eligible = GcRequest {
        dataset_id: latest.manifest().dataset_id.clone(),
        epoch: 1,
        commit_id: "e".repeat(32),
        parent_replacement_id: None,
        manifests: vec![
            previous.manifest().clone(),
            latest.manifest().clone(),
            segment('f', 1, 3),
            segment('a', 4, 6),
        ],
        acks: vec![
            ack(latest.manifest(), REPLICA),
            ack(latest.manifest(), OTHER),
        ],
        membership: None,
        known_replicas: [REPLICA.into(), OTHER.into()].into(),
        frontier: [(REPLICA.into(), Counter(6))].into(),
        conflicts: false,
        pending_outbox: false,
    };
    for reason in ["missing ack", "old baseline", "gap", "conflict", "outbox"] {
        let mut request = eligible.clone();
        match reason {
            "missing ack" => {
                request.acks.pop();
            }
            "old baseline" => {
                request.acks[1] = ack(previous.manifest(), OTHER);
            }
            "gap" => {
                request.manifests.pop();
            }
            "conflict" => request.conflicts = true,
            "outbox" => request.pending_outbox = true,
            _ => unreachable!(),
        }
        assert!(
            plan_gc(&request, &[&previous, &latest]).unwrap().is_none(),
            "{reason}"
        );
    }
    let fork = checkpoint('d', 6);
    assert!(
        plan_gc(&eligible, &[&previous, &latest, &fork])
            .unwrap()
            .is_none()
    );
    let proof = plan_gc(&eligible, &[&previous, &latest]).unwrap().unwrap();
    let bytes = encode_json(&proof).unwrap();
    assert!(matches!(
        decode_json::<CommitManifest>(bytes.as_slice()),
        Err(ProtocolError::UnsupportedVersion(2))
    ));
    assert_eq!(
        decode_current_json::<GcReplacement>(bytes.as_slice()).unwrap(),
        proof
    );
    assert!(
        proof
            .deletions()
            .unwrap()
            .iter()
            .all(|o| o.path().starts_with("commits/") || o.path().starts_with("oplogs/"))
    );
    assert!(
        select_replacement(
            &proof.dataset_id,
            &[GcReplacement {
                parent_replacement_id: Some("9".repeat(32)),
                ..proof.clone()
            }]
        )
        .is_err()
    );
}
