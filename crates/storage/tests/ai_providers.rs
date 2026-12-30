use lexique_storage::{
    AiProviderConfig, AiProviderMigrationCheck, AiProviderProfile, AiProviderProtocol,
    DEFAULT_MIGRATED_PROFILE_ID, TranslationPreferences, ai_providers,
    ai_providers_migration_check, ai_providers_with_migration, export_learning_snapshot,
    export_sync_checkpoint, import_learning_snapshot, initialize, preserve_ai_providers,
    replace_sync_checkpoint, set_ai_providers, set_translation_preferences, stage_sync_checkpoint,
    sync_outbox, translation_preferences,
};
use rusqlite::Connection;

#[test]
fn fresh_ai_providers_is_empty_and_invalid_json_is_reported() {
    let connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let config = ai_providers(&connection).unwrap();
    assert!(config.profiles.is_empty());

    connection
        .execute(
            "INSERT INTO app_metadata VALUES ('ai-providers', 'broken')",
            [],
        )
        .unwrap();
    assert!(ai_providers(&connection).is_err());
}

#[test]
fn ai_providers_round_trip_and_stay_excluded_from_snapshots_and_preserved_on_restore() {
    let mut source = Connection::open_in_memory().unwrap();
    let mut destination = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    initialize(&destination).unwrap();

    let config = AiProviderConfig {
        profiles: vec![
            AiProviderProfile {
                id: "local-ollama".into(),
                name: "Local Ollama".into(),
                protocol: AiProviderProtocol::OpenaiCompatible,
                base_url: "http://127.0.0.1:11434/v1".into(),
                default_model: "qwen2.5:7b".into(),
            },
            AiProviderProfile {
                id: "cloud-vision".into(),
                name: "Cloud Vision".into(),
                protocol: AiProviderProtocol::OpenaiCompatible,
                base_url: "https://api.example.com/v1".into(),
                default_model: "gpt-4o-mini".into(),
            },
        ],
    };
    set_ai_providers(&source, &config).unwrap();
    let loaded = ai_providers(&source).unwrap();
    assert_eq!(loaded, config);

    let snapshot = export_learning_snapshot(&mut source, 1).unwrap();
    let snapshot_json = serde_json::to_string(&snapshot).unwrap();
    assert!(!snapshot_json.contains("local-ollama"));
    assert!(!snapshot_json.contains("api.example.com"));

    // Importing a snapshot into a DB that already has local ai-providers succeeds (excluded from LEARNING_ROWS).
    set_ai_providers(&destination, &config).unwrap();
    import_learning_snapshot(&mut destination, &snapshot, 1).unwrap();
    assert_eq!(ai_providers(&destination).unwrap(), config);

    // preserve_ai_providers copies from source to destination and clears when absent in source.
    let empty_dest = Connection::open_in_memory().unwrap();
    initialize(&empty_dest).unwrap();
    preserve_ai_providers(&source, &empty_dest).unwrap();
    assert_eq!(ai_providers(&empty_dest).unwrap(), config);

    let empty_source = Connection::open_in_memory().unwrap();
    initialize(&empty_source).unwrap();
    preserve_ai_providers(&empty_source, &empty_dest).unwrap();
    assert!(ai_providers(&empty_dest).unwrap().profiles.is_empty());
}

#[test]
fn first_read_migrates_legacy_openai_compatible_translation_preferences() {
    let connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();

    let legacy_json = serde_json::json!({
        "active_provider": "openai_compatible",
        "source_language": "fr",
        "target_language": "zh-CN",
        "deepl": { "tier": "free" },
        "openai_compatible": {
            "base_url": "https://legacy.example/v1",
            "model": "gpt-4o-mini"
        }
    });
    let prefs: TranslationPreferences = serde_json::from_value(legacy_json).unwrap();
    set_translation_preferences(&connection, &prefs).unwrap();

    let migrated = ai_providers_with_migration(&connection, false).unwrap();
    assert_eq!(migrated.profiles.len(), 1);
    let profile = &migrated.profiles[0];
    assert_eq!(profile.id, DEFAULT_MIGRATED_PROFILE_ID);
    assert_eq!(profile.protocol, AiProviderProtocol::OpenaiCompatible);
    assert_eq!(profile.base_url, "https://legacy.example/v1");
    assert_eq!(profile.default_model, "gpt-4o-mini");

    // Subsequent read returns persisted migrated profile and translation preferences are bound to it.
    let persisted = ai_providers(&connection).unwrap();
    assert_eq!(persisted, migrated);
    let updated_prefs = translation_preferences(&connection, "zh").unwrap();
    assert_eq!(
        updated_prefs.openai_compatible.profile_id.as_deref(),
        Some(DEFAULT_MIGRATED_PROFILE_ID)
    );
}

#[test]
fn translation_preferences_supports_profile_id_and_model_override_with_backward_compat() {
    let connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();

    let json = serde_json::json!({
        "active_provider": "openai_compatible",
        "source_language": "auto",
        "target_language": "en",
        "deepl": { "tier": "free" },
        "openai_compatible": {
            "base_url": "",
            "model": "",
            "profile_id": "fast-text",
            "model_override": "gpt-4.1-nano"
        }
    });
    let prefs: TranslationPreferences = serde_json::from_value(json).unwrap();
    set_translation_preferences(&connection, &prefs).unwrap();

    let loaded = translation_preferences(&connection, "en").unwrap();
    assert_eq!(
        loaded.openai_compatible.profile_id.as_deref(),
        Some("fast-text")
    );
    assert_eq!(loaded.openai_compatible.model_override, "gpt-4.1-nano");
}

#[test]
fn checkpoint_replacement_keeps_ai_providers_outside_cloud_records() {
    let mut source = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    let source_config = AiProviderConfig {
        profiles: vec![AiProviderProfile {
            id: "source-ollama".into(),
            name: "Source Ollama".into(),
            protocol: AiProviderProtocol::OpenaiCompatible,
            base_url: "http://127.0.0.1:11434/v1".into(),
            default_model: "qwen2.5:7b".into(),
        }],
    };
    set_ai_providers(&source, &source_config).unwrap();

    let records = export_sync_checkpoint(&mut source, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    let serialized = serde_json::to_string(&records).unwrap();
    assert!(!serialized.contains("ai-providers"));
    assert!(!serialized.contains("source-ollama"));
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
    let dest_config = AiProviderConfig {
        profiles: vec![AiProviderProfile {
            id: "dest-vision".into(),
            name: "Dest Vision".into(),
            protocol: AiProviderProtocol::OpenaiCompatible,
            base_url: "https://vision.example.com/v1".into(),
            default_model: "gpt-4o".into(),
        }],
    };
    set_ai_providers(&destination, &dest_config).unwrap();

    replace_sync_checkpoint(
        &mut destination,
        stage_sync_checkpoint(&verified).unwrap(),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(ai_providers(&destination).unwrap(), dest_config);
}

#[test]
fn downgrade_boundary_keeps_schema_24_and_documents_strict_legacy_translation_reader() {
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct LegacyOpenAi {
        base_url: String,
        model: String,
    }
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct LegacyDeepl {
        tier: String,
    }
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct LegacyTranslationPreferences {
        active_provider: String,
        source_language: String,
        target_language: String,
        deepl: LegacyDeepl,
        openai_compatible: LegacyOpenAi,
    }

    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let schema: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(schema, lexique_core::DATABASE_SCHEMA_VERSION);

    set_ai_providers(
        &connection,
        &AiProviderConfig {
            profiles: vec![AiProviderProfile {
                id: "default-openai".into(),
                name: "Default".into(),
                protocol: AiProviderProtocol::OpenaiCompatible,
                base_url: "https://api.example.com/v1".into(),
                default_model: "gpt-4o-mini".into(),
            }],
        },
    )
    .unwrap();

    let prefs: TranslationPreferences = serde_json::from_value(serde_json::json!({
        "active_provider": "openai_compatible",
        "source_language": "fr",
        "target_language": "zh-CN",
        "deepl": { "tier": "free" },
        "openai_compatible": {
            "base_url": "https://api.example.com/v1",
            "model": "gpt-4o-mini",
            "profile_id": "default-openai",
            "model_override": "gpt-4.1-mini"
        }
    }))
    .unwrap();
    set_translation_preferences(&connection, &prefs).unwrap();

    // `main` uses `#[serde(deny_unknown_fields)]` on `OpenaiCompatiblePreferences`, so once
    // `profile_id` or `model_override` is persisted, the previous binary rejects the record
    // until those two fields are stripped (or `translation-preferences` is cleared).
    let raw_translation: String = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'translation-preferences'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let err = serde_json::from_str::<LegacyTranslationPreferences>(&raw_translation).unwrap_err();
    assert!(err.to_string().contains("unknown field"));

    // Documented rollback step: strip `profile_id` and `model_override` from `openai_compatible`.
    let mut rollback_json: serde_json::Value = serde_json::from_str(&raw_translation).unwrap();
    let openai_obj = rollback_json["openai_compatible"].as_object_mut().unwrap();
    openai_obj.remove("profile_id");
    openai_obj.remove("model_override");
    let legacy: LegacyTranslationPreferences = serde_json::from_value(rollback_json).unwrap();
    assert_eq!(legacy.active_provider, "openai_compatible");
    assert_eq!(
        legacy.openai_compatible.base_url,
        "https://api.example.com/v1"
    );
    assert_eq!(legacy.openai_compatible.model, "gpt-4o-mini");

    // Learning snapshot export still succeeds and remains v6 without leaking new machine-local keys.
    let snapshot = export_learning_snapshot(&mut connection, 1).unwrap();
    assert_eq!(snapshot.snapshot_version, 6);
}

#[test]
fn ai_providers_migration_is_atomic_when_second_write_fails() {
    let connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();

    let legacy_json = serde_json::json!({
        "active_provider": "openai_compatible",
        "source_language": "fr",
        "target_language": "zh-CN",
        "deepl": { "tier": "free" },
        "openai_compatible": {
            "base_url": "https://legacy.example/v1",
            "model": "gpt-4o-mini"
        }
    });
    let prefs: TranslationPreferences = serde_json::from_value(legacy_json).unwrap();
    set_translation_preferences(&connection, &prefs).unwrap();

    assert!(lexique_storage::ai_providers_needs_migration(&connection, false).unwrap());

    // Fail the second write (`translation-preferences` update) inside the migration transaction.
    connection
        .execute_batch(
            "CREATE TRIGGER fail_translation_pref_update
             BEFORE UPDATE ON app_metadata
             WHEN NEW.key = 'translation-preferences'
             BEGIN
                 SELECT RAISE(ABORT, 'simulated translation-preferences failure');
             END;",
        )
        .unwrap();

    assert!(ai_providers_with_migration(&connection, false).is_err());

    // Both writes must have rolled back: `ai-providers` stays absent and `needs_migration` remains true.
    assert!(ai_providers(&connection).unwrap().profiles.is_empty());
    let raw_ai: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'ai-providers'",
            [],
            |row| row.get(0),
        )
        .ok();
    assert!(raw_ai.is_none());
    assert!(lexique_storage::ai_providers_needs_migration(&connection, false).unwrap());
}

#[test]
fn ai_providers_migration_check_distinguishes_migrated_legacy_config_and_credential_probe() {
    let connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();

    assert_eq!(
        ai_providers_migration_check(&connection).unwrap(),
        AiProviderMigrationCheck::CheckLegacyCredential
    );

    let legacy: TranslationPreferences = serde_json::from_value(serde_json::json!({
        "active_provider": "openai_compatible",
        "source_language": "auto",
        "target_language": "zh-CN",
        "deepl": { "tier": "free" },
        "openai_compatible": {
            "base_url": "https://legacy.example/v1",
            "model": ""
        }
    }))
    .unwrap();
    set_translation_preferences(&connection, &legacy).unwrap();
    assert_eq!(
        ai_providers_migration_check(&connection).unwrap(),
        AiProviderMigrationCheck::NeedsMigration
    );

    ai_providers_with_migration(&connection, false).unwrap();
    assert_eq!(
        ai_providers_migration_check(&connection).unwrap(),
        AiProviderMigrationCheck::AlreadyMigrated
    );
}
