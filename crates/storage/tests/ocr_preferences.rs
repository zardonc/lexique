use std::collections::BTreeMap;

use lexique_storage::{
    OcrEngineId, OcrPreferences, export_learning_snapshot, import_learning_snapshot, initialize,
    ocr_preferences, preserve_ocr_preferences, set_ocr_preferences,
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

    let mut prefs = OcrPreferences::default();
    prefs.active_engine = OcrEngineId::OnnxLocal;
    prefs.auto_fallback_to_local = true;
    prefs.merge_line_breaks = true;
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
