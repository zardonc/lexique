use std::collections::BTreeMap;

use lexique_storage::{
    OcrEngineId, OcrPreferences, export_learning_snapshot, export_sync_checkpoint,
    import_learning_snapshot, initialize, ocr_preferences, preserve_ocr_preferences,
    replace_sync_checkpoint, set_ocr_preferences, stage_sync_checkpoint, sync_outbox,
};
use rusqlite::Connection;

#[test]
fn fresh_ocr_preferences_use_platform_defaults_and_reject_corrupt_json() {
    let connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();

    let defaults = ocr_preferences(&connection).unwrap();
    if cfg!(target_os = "macos") {
        assert_eq!(defaults.active_engine, OcrEngineId::AppleVision);
    } else {
        assert_eq!(defaults.active_engine, OcrEngineId::WebWorker);
    }
    assert!(!defaults.auto_fallback_to_local);
    assert!(!defaults.merge_line_breaks);
    assert_eq!(defaults.web_worker.languages, "fra+eng");
    assert!(defaults.web_worker.upscale_small_images);
    assert!(defaults.web_worker.auto_invert_dark);
    assert!(!defaults.web_worker.adaptive_threshold);
    assert_eq!(defaults.web_worker.idle_timeout_minutes, 10);
    assert_eq!(defaults.onnx_local.active_runtime_version, None);
    assert!(defaults.onnx_local.active_pack_versions.is_empty());

    connection
        .execute(
            "INSERT INTO app_metadata VALUES ('ocr-preferences', '{broken')",
            [],
        )
        .unwrap();
    assert!(ocr_preferences(&connection).is_err());
}

#[test]
fn ocr_preferences_round_trip_and_stay_excluded_from_snapshots_and_preserved_on_restore() {
    let mut source = Connection::open_in_memory().unwrap();
    let mut destination = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    initialize(&destination).unwrap();

    let mut prefs = OcrPreferences {
        active_engine: OcrEngineId::OnnxLocal,
        auto_fallback_to_local: true,
        merge_line_breaks: true,
        ..Default::default()
    };
    prefs.web_worker.languages = "fra".into();
    prefs.web_worker.adaptive_threshold = true;
    prefs.web_worker.idle_timeout_minutes = 15;
    prefs.onnx_local.active_runtime_version = Some("1.20.0".into());
    prefs.onnx_local.active_pack_versions =
        BTreeMap::from([("ppocr-v4-mobile-latin".into(), "2026.12.1".into())]);

    set_ocr_preferences(&source, &prefs).unwrap();
    assert_eq!(ocr_preferences(&source).unwrap(), prefs);

    // Excluded from learning snapshot export
    let snapshot = export_learning_snapshot(&mut source, 1).unwrap();
    let snapshot_json = serde_json::to_string(&snapshot).unwrap();
    assert!(!snapshot_json.contains("ocr-preferences"));
    assert!(!snapshot_json.contains("ppocr-v4-mobile-latin"));

    // Excluded from LEARNING_ROWS: destination with ocr-preferences still accepts snapshot import
    set_ocr_preferences(&destination, &prefs).unwrap();
    import_learning_snapshot(&mut destination, &snapshot, 1).unwrap();
    assert_eq!(ocr_preferences(&destination).unwrap(), prefs);

    // Preserved across full restore (both present and absent)
    let restore_target = Connection::open_in_memory().unwrap();
    initialize(&restore_target).unwrap();
    preserve_ocr_preferences(&source, &restore_target).unwrap();
    assert_eq!(ocr_preferences(&restore_target).unwrap(), prefs);

    let empty_source = Connection::open_in_memory().unwrap();
    initialize(&empty_source).unwrap();
    preserve_ocr_preferences(&empty_source, &restore_target).unwrap();
    assert_eq!(
        ocr_preferences(&restore_target).unwrap(),
        OcrPreferences::default()
    );
}

#[test]
fn checkpoint_replacement_keeps_ocr_preferences_outside_cloud_records() {
    let mut source = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    let source_prefs = OcrPreferences {
        active_engine: OcrEngineId::TencentCloud,
        auto_fallback_to_local: true,
        ..Default::default()
    };
    set_ocr_preferences(&source, &source_prefs).unwrap();

    let records = export_sync_checkpoint(&mut source, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    let serialized = serde_json::to_string(&records).unwrap();
    assert!(!serialized.contains("ocr-preferences"));
    assert!(!serialized.contains("tencent_cloud"));
    assert!(sync_outbox(&source).unwrap().is_empty());

    let lexique_sync::SnapshotRecord::Header(header) = &records[0] else {
        panic!("expected checkpoint header")
    };
    let bytes = lexique_sync::encode_jsonl(&records, lexique_sync::ObjectRole::Snapshot).unwrap();
    let manifest = lexique_sync::CommitManifest {
        protocol_version: 1,
        dataset_id: header.metadata.dataset_id.clone(),
        epoch: header.metadata.epoch,
        commit_id: header.checkpoint_id.clone(),
        commit_type: lexique_sync::CommitType::Checkpoint,
        replica_id: header.metadata.created_by_replica.clone(),
        created_at: header.metadata.created_at.clone(),
        parent_commit_ids: vec![],
        covered_frontier: header.covered_frontier.clone(),
        superseded_by: None,
        objects: vec![lexique_sync::ObjectDescriptor {
            role: lexique_sync::ObjectRole::Snapshot,
            path: format!("snapshots/{}.jsonl", header.checkpoint_id),
            sha256: lexique_sync::sha256(&bytes),
            bytes: bytes.len() as u32,
            record_count: records.len() as u32,
            start_seq: None,
            end_seq: None,
        }],
    };
    let verified = lexique_sync::verify_checkpoint(&manifest, &[&bytes]).unwrap();

    let mut destination = Connection::open_in_memory().unwrap();
    initialize(&destination).unwrap();
    let mut dest_prefs = OcrPreferences {
        active_engine: OcrEngineId::OnnxLocal,
        merge_line_breaks: true,
        ..Default::default()
    };
    dest_prefs.onnx_local.active_runtime_version = Some("1.23.2".into());
    set_ocr_preferences(&destination, &dest_prefs).unwrap();

    replace_sync_checkpoint(
        &mut destination,
        stage_sync_checkpoint(&verified).unwrap(),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(ocr_preferences(&destination).unwrap(), dest_prefs);
}
