use lexique_storage::{
    AiProviderConfig, AiProviderProfile, AiProviderProtocol, DEFAULT_MIGRATED_PROFILE_ID,
    TranslationPreferences, ai_providers, ai_providers_with_migration, export_learning_snapshot,
    import_learning_snapshot, initialize, preserve_ai_providers, set_ai_providers,
    set_translation_preferences, translation_preferences,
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
