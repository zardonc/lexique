use lexique_sync::{DatasetMetadata, decode_json, encode_json, sha256};

#[test]
fn canonical_identity_validation_is_shared_with_native_consumers() {
    assert!(lexique_sync::validate_identity("0123456789abcdef0123456789abcdef").is_ok());
    for invalid in [
        "",
        "0123456789abcdef",
        "0123456789ABCDEF0123456789abcdef",
        "0123456789abcdef0123456789abcdeg",
        "../0123456789abcdef0123456789abc",
    ] {
        assert!(lexique_sync::validate_identity(invalid).is_err());
    }
}

#[test]
fn checkpoint_conflicts_reject_empty_branches_and_mismatched_values() {
    use lexique_sync::*;
    let value = ConflictValue::Grammar(GrammarContent {
        title: "Règle".into(),
        body: "Texte".into(),
        created_at: Timestamp(100),
        updated_at: Timestamp(100),
    });
    let conflict = SnapshotConflict {
        conflict_id: "conflict-a".into(),
        conflict_kind: ConflictKind::NoteContent,
        entity: EntityIdentity {
            entity_kind: EntityKind::Grammar,
            sync_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            generation: Counter(1),
            parent_op_id: None,
        },
        base: None,
        branch_a: ConflictBranch {
            op_ids: vec!["op-a".into()],
            value: value.clone(),
        },
        branch_b: ConflictBranch {
            op_ids: vec!["op-b".into()],
            value,
        },
    };
    assert!(
        SnapshotRecord::Conflict(conflict.clone())
            .validate()
            .is_ok()
    );
    let mut invalid = conflict.clone();
    invalid.branch_a.op_ids.clear();
    assert!(SnapshotRecord::Conflict(invalid).validate().is_err());
    let mut invalid = conflict.clone();
    invalid.conflict_id.clear();
    assert!(SnapshotRecord::Conflict(invalid).validate().is_err());
    let mut invalid = conflict;
    invalid.base = Some(ConflictValue::Deleted(EntityKind::Category));
    assert!(SnapshotRecord::Conflict(invalid).validate().is_err());
}

#[test]
fn every_v1_operation_preserves_typed_payloads() {
    let operations: Vec<lexique_sync::Operation> =
        serde_json::from_slice(include_bytes!("fixtures/operations.json")).unwrap();
    assert_eq!(operations.len(), 16);
    for operation in operations {
        let record = lexique_sync::OplogRecord {
            protocol_version: 1,
            dataset_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            epoch: 1,
            replica_id: "11111111111111111111111111111111".into(),
            seq: lexique_sync::Counter(9_007_199_254_740_993),
            op_id: "op-a".into(),
            tx_group_id: "tx-a".into(),
            entity: operation
                .entity_kind()
                .map(|entity_kind| lexique_sync::EntityIdentity {
                    entity_kind,
                    sync_id: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
                    generation: lexique_sync::Counter(1),
                    parent_op_id: None,
                }),
            created_at: "2026-12-01T12:00:00Z".into(),
            operation,
        };
        let bytes = encode_json(&record).unwrap();
        assert!(
            std::str::from_utf8(&bytes)
                .unwrap()
                .contains("\"seq\":\"9007199254740993\"")
        );
        let decoded: lexique_sync::OplogRecord = decode_json(bytes.as_slice()).unwrap();
        assert_eq!(decoded, record);
        assert_eq!(encode_json(&decoded).unwrap(), bytes);
    }
}

#[test]
fn dataset_has_deterministic_utf8_bytes_and_checksum() {
    let bytes = include_bytes!("fixtures/dataset.json");
    let dataset: DatasetMetadata = decode_json(bytes.as_slice()).unwrap();
    assert_eq!(encode_json(&dataset).unwrap(), bytes);
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn complete_checkpoint_and_manifest_round_trip() {
    use lexique_sync::*;
    let records: Vec<SnapshotRecord> =
        serde_json::from_slice(include_bytes!("fixtures/checkpoint.json")).unwrap();
    let bytes = encode_jsonl(&records, ObjectRole::Snapshot).unwrap();
    let decoded: Vec<SnapshotRecord> =
        decode_jsonl(bytes.as_slice(), ObjectRole::Snapshot).unwrap();
    assert_eq!(decoded, records);
    let SnapshotRecord::Undo(undo) = &decoded[7] else {
        panic!("undo fixture");
    };
    assert!(!undo.active);
    assert_eq!(encode_jsonl(&decoded, ObjectRole::Snapshot).unwrap(), bytes);
    assert_eq!(
        sha256(&encode_jsonl(&decoded, ObjectRole::Snapshot).unwrap()),
        sha256(&bytes)
    );
    let mut manifest: CommitManifest =
        decode_json(include_bytes!("fixtures/commit.json").as_slice()).unwrap();
    manifest.objects[0].bytes = bytes.len() as u32;
    manifest.objects[0].record_count = records.len() as u32;
    manifest.objects[0].sha256 = sha256(&bytes);
    verify_object(&manifest.objects[0], &bytes).unwrap();
    let encoded = encode_json(&manifest).unwrap();
    let decoded: CommitManifest = decode_json(encoded.as_slice()).unwrap();
    assert_eq!(decoded, manifest);
}

#[test]
fn imported_grammar_exchange_identity_survives_sync_and_tombstones() {
    use lexique_sync::*;
    let mut records: Vec<SnapshotRecord> =
        serde_json::from_slice(include_bytes!("fixtures/checkpoint.json")).unwrap();
    let SnapshotRecord::Grammar(grammar) = &mut records[2] else {
        panic!("grammar fixture");
    };
    grammar.entity.sync_id = "external-grammar-42".into();
    let bytes = encode_json(&records[2]).unwrap();
    let decoded: SnapshotRecord = decode_json(bytes.as_slice()).unwrap();
    assert_eq!(decoded, records[2]);
    let tombstone = SnapshotRecord::SyncTombstone(SyncTombstone {
        entity_kind: EntityKind::Grammar,
        sync_id: "external-grammar-42".into(),
        generation: Counter(2),
        deleted_by_op: "delete-a".into(),
        deleted_at: Timestamp(1796126400),
        context: None,
    });
    encode_json(&tombstone).unwrap();
}
