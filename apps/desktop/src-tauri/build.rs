mod google_oauth_build;

fn main() {
    println!("cargo:rerun-if-env-changed=LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG");
    let source =
        std::env::var_os("LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG").map(std::path::PathBuf::from);
    if let Some(path) = &source {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    google_oauth_build::stage(
        source.as_deref(),
        &std::path::PathBuf::from(
            std::env::var_os("OUT_DIR").expect("Cargo output directory missing"),
        )
        .join("google-oauth.json"),
    )
    .expect("Native Desktop OAuth build configuration could not be staged");
    println!("cargo:rerun-if-env-changed=LEXIQUE_SPEECH_PACK_SHA256");
    println!("cargo:rerun-if-env-changed=LEXIQUE_OCR_MANIFEST_URLS");
    println!("cargo:rerun-if-env-changed=LEXIQUE_OCR_RUNTIME_SHA256");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Library test hosts use the same Common Controls v6 APIs as the desktop binary.
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
        // Tauri embeds the desktop manifest in resource.lib.
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for source in [
        "scripts/dictionary_sample.py",
        "resources/freedict-fra-zho-2025.11.23",
        "scripts/core_pilot.py",
        "scripts/core_source.py",
        "scripts/core_batches.py",
        "resources/cefr-alignment.json",
        "resources/core-pilot-79",
        "resources/core-source-304",
        "scripts/frequency_sample.py",
        "resources/lexique-3.83",
        "scripts/conjugation_sample.py",
        "scripts/conjugation_metadata.py",
        "scripts/conjugation_generation.py",
        "scripts/conjugation_syntax.py",
        "scripts/conjugation_meanings.py",
        "scripts/conjugation_pronominal.py",
        "scripts/conjugation_runtime.py",
        "scripts/conjugation_coloring.py",
        "scripts/conjugation_endings.json",
        "resources/lefff-3.4",
        "resources/grammalecte-2.3.0",
        "resources/lefff-syntax",
        "resources/freedict-fra-eng-0.4.1",
        "resources/freedict-fra-eng-mdx-0.4.1",
        "resources/backup-dependencies",
        "scripts/freedict_mdx.py",
        "target/desktop-dictionary-sample/report.json",
        "target/desktop-core-pilot/report.json",
        "target/desktop-conjugation-v6-stats/report.json",
        "target/desktop-frequency-v1/report.json",
        "LICENSE",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(source).display());
    }
    let status = std::process::Command::new("python")
        .args([
            "-X",
            "utf8",
            "scripts/dictionary_sample.py",
            "prepare",
            "target/desktop-dictionary-sample",
        ])
        .current_dir(&root)
        .status()
        .expect("Python 3.12+ is required to prepare the bundled dictionary");
    assert!(status.success(), "Bundled dictionary preparation failed");
    let status = std::process::Command::new("python")
        .args([
            "-B",
            "-X",
            "utf8",
            "scripts/core_pilot.py",
            "prepare",
            "target/desktop-core-pilot",
            "--authority",
            "resources/core-source-304/source.json",
        ])
        .current_dir(&root)
        .status()
        .expect("Python 3.12+ is required to prepare the bundled four-field core");
    assert!(
        status.success(),
        "Bundled core preparation or admission self-check failed"
    );
    let verified = std::process::Command::new("python")
        .args(["-B", "-X", "utf8", "scripts/freedict_mdx.py"])
        .current_dir(&root)
        .output()
        .expect("Python 3.12+ is required to verify the bundled MDX");
    assert!(
        verified.status.success(),
        "Bundled MDX verification failed: {}",
        String::from_utf8_lossy(&verified.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root.join("target/desktop-dictionary-sample/report.json"))
            .expect("Missing dictionary report"),
    )
    .expect("Invalid dictionary report");
    println!(
        "cargo:rustc-env=LEXIQUE_DICTIONARY_SHA256={}",
        report["sqlite_sha256"]
            .as_str()
            .expect("Missing dictionary hash")
    );
    let core_report: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root.join("target/desktop-core-pilot/report.json"))
            .expect("Missing core admission report"),
    )
    .expect("Invalid core admission report");
    println!(
        "cargo:rustc-env=LEXIQUE_CORE_SHA256={}",
        core_report["sqlite_sha256"]
            .as_str()
            .expect("Missing core hash")
    );
    println!(
        "cargo:rustc-env=LEXIQUE_BUILTIN_CEFR={}",
        root.join("target/desktop-core-pilot/builtin-cefr.json")
            .display()
    );
    let prepared = std::process::Command::new("python")
        .args([
            "-X",
            "utf8",
            "scripts/conjugation_sample.py",
            "prepare",
            "target/desktop-conjugation-v6-stats",
        ])
        .current_dir(&root)
        .output()
        .expect("Python 3.12+ is required to prepare bundled conjugations");
    assert!(
        prepared.status.success(),
        "Bundled conjugation preparation failed: {}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let conjugation: serde_json::Value =
        serde_json::from_slice(&prepared.stdout).expect("Invalid conjugation report");
    println!(
        "cargo:rustc-env=LEXIQUE_CONJUGATION_SHA256={}",
        conjugation["sqlite_sha256"]
            .as_str()
            .expect("Missing conjugation hash")
    );
    let prepared = std::process::Command::new("python")
        .args([
            "-B",
            "-X",
            "utf8",
            "scripts/frequency_sample.py",
            "target/desktop-frequency-v1",
        ])
        .current_dir(&root)
        .output()
        .expect("Python 3.12+ is required to prepare bundled frequencies");
    assert!(
        prepared.status.success(),
        "Bundled frequency preparation failed: {}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let frequency: serde_json::Value =
        serde_json::from_slice(&prepared.stdout).expect("Invalid frequency report");
    println!(
        "cargo:rustc-env=LEXIQUE_FREQUENCY_SHA256={}",
        frequency["sqlite_sha256"]
            .as_str()
            .expect("Missing frequency hash")
    );
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "sync_status",
            "sync_action",
            "translation_settings",
            "translation_clear_key",
            "translation_execute",
            "translation_cancel",
            "translation_test_connection",
            "ai_provider_settings",
            "ai_provider_delete_profile",
            "ai_provider_clear_key",
            "ai_provider_test_text",
            "runtime_status",
            "dictionary_lookup",
            "dictionary_recent_lookups",
            "dictionary_settings",
            "dictionary_import",
            "dictionary_relink",
            "dictionary_remove",
            "dictionary_resource_open",
            "frequency_lookup",
            "cefr_settings",
            "cefr_import",
            "cefr_remove",
            "cefr_lookup",
            "selection_capture",
            "selection_cancel",
            "selection_shortcut",
            "ocr_shortcut",
            "ocr_image",
            "ocr_settings",
            "ocr_available_engines",
            "ocr_tencent_credentials",
            "ocr_tencent_clear_credentials",
            "ocr_test_tencent_cloud",
            "ocr_recognize",
            "ocr_test_ai_vision",
            "ocr_cancel",
            "ocr_clear_cache",
            "ocr_open_screen_recording_settings",
            "ocr_onnx_status",
            "ocr_onnx_check_updates",
            "ocr_onnx_download",
            "ocr_onnx_cancel_download",
            "ocr_onnx_import_zip",
            "ocr_onnx_delete",
            "ocr_capture",
            "ocr_locale",
            "ocr_screen",
            "ocr_region",
            "ocr_abort",
            "conjugation_lookup",
            "conjugation_preferences",
            "interface_preferences",
            "conjugation_block_order",
            "vocabulary_find",
            "vocabulary_list",
            "note_export_snapshot",
            "note_export_csv",
            "note_export_markdown",
            "note_export_zip",
            "grammar_list",
            "grammar_get",
            "grammar_save",
            "grammar_card_save",
            "grammar_delete",
            "grammar_sort",
            "learning_categories",
            "category_create",
            "category_rename",
            "category_delete",
            "category_bulk",
            "vocabulary_save",
            "note_import_preview",
            "note_import_remap",
            "note_import_commit",
            "note_import_cancel",
            "vocabulary_sort",
            "review_add",
            "review_add_batch",
            "review_batch_status",
            "review_cancel_batch",
            "speech_retry_missing",
            "review_pause",
            "review_auto_enroll",
            "review_cards",
            "review_availability",
            "review_scope",
            "review_progress",
            "review_rate",
            "review_undo_target",
            "review_undo",
            "review_queue",
            "review_settings",
            "speech_cached",
            "speech_generate",
            "speech_preview",
            "speech_preferences",
            "speech_pack_status",
            "speech_pack_install",
            "backup_export_start",
            "backup_operation_status",
            "backup_operation_cancel",
            "backup_preview_start",
            "backup_preview_status",
            "backup_preview_cancel",
            "startup_status",
            "startup_retry",
            "backup_restore_cleanup_begin",
            "backup_restore_cleanup_complete",
            "backup_restore_start",
            "backup_restore_status",
            "backup_retained_directory_open",
            "finish_close",
        ]),
    ))
    .expect("Tauri build metadata could not be generated");
}
