use lexique_storage::{export_learning_snapshot, initialize};
use rusqlite::Connection;

#[test]
fn manual_web_snapshot_keeps_nullable_dictionary_data_through_native_edit_and_export() {
    use lexique_storage::{
        SaveRequest, find, import_learning_snapshot, read_learning_snapshot, save,
    };
    let fixtures: serde_json::Value =
        serde_json::from_str(include_str!("../../core/tests/fixtures/learning.json")).unwrap();
    let input = &fixtures
        .as_array()
        .unwrap()
        .iter()
        .find(|fixture| fixture["name"] == "manual_vocabulary_without_invented_import_provenance")
        .unwrap()["input"];
    let now = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64)
        .max(input["captured_at"].as_i64().unwrap())
        + 60;
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let mut portable =
        serde_json::to_value(export_learning_snapshot(&mut connection, now).unwrap()).unwrap();
    for field in ["records", "identities", "sync_learning"] {
        portable[field] = input["snapshot"][field].clone();
    }
    let snapshot =
        read_learning_snapshot(serde_json::to_vec(&portable).unwrap().as_slice(), now).unwrap();
    import_learning_snapshot(&mut connection, &snapshot, now).unwrap();
    let record = find(&connection, "école").unwrap().unwrap();
    assert!(record.reference.is_none());
    assert!(record.import_source.is_none());
    let saved = save(
        &mut connection,
        &SaveRequest {
            operation: "native-manual-edit".into(),
            headword: record.headword,
            notes: "edited on desktop".into(),
            example_fr: "Je vais à l’école.".into(),
            example_zh: String::new(),
            example_source: None,
            example_sense: None,
            more_examples: vec![],
            id: Some(record.id),
            revision: Some(record.revision),
            category_ids: vec![],
        },
        None,
    )
    .unwrap();
    assert_eq!(saved.outcome, "updated");
    let exported = export_learning_snapshot(&mut connection, now).unwrap();
    let bytes = serde_json::to_vec(&exported).unwrap();
    let restored = read_learning_snapshot(bytes.as_slice(), now).unwrap();
    assert!(restored.records[0].reference.is_none());
    assert!(restored.records[0].digest.is_empty());
    assert!(restored.records[0].import_source.is_none());
    assert_eq!(restored.records[0].example_fr, "Je vais à l’école.");
}

fn saved_word(connection: &mut Connection, headword: &str) -> i64 {
    use lexique_storage::*;
    save(
        connection,
        &SaveRequest {
            category_ids: vec![],
            operation: format!("save-{}", headword.len()),
            headword: headword.into(),
            notes: "historical notes".into(),
            example_fr: "Une école.".into(),
            example_zh: String::new(),
            example_source: None,
            example_sense: Some(0),
            more_examples: vec![],
            id: None,
            revision: None,
        },
        Some(Snapshot {
            reference: Reference {
                dictionary_id: Some("mdx-99".into()),
                dictionary: "Removed synthetic source".into(),
                lookup_key: headword.into(),
                version: "1".into(),
                attribution: None,
                license: None,
                source_url: None,
                license_url: None,
                sha256: "a".repeat(64),
            },
            digest: vec![DigestEntry {
                pronunciations: vec![],
                grammar: vec!["n".into()],
                translation: Some("学校".into()),
                core: None,
            }],
        }),
    )
    .unwrap()
    .record
    .id
}

#[test]
fn invalid_review_scopes_are_rejected_before_snapshot_import_changes_learning_data() {
    use lexique_storage::*;
    use serde_json::json;
    let mut source = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    create_category(&source, "Voyage").unwrap();
    let snapshot = export_learning_snapshot(&mut source, 1_800_000_000).unwrap();
    let mut destination = Connection::open_in_memory().unwrap();
    initialize(&destination).unwrap();
    let id = saved_word(&mut destination, "destination");
    let before =
        serde_json::to_value(export_learning_snapshot(&mut destination, 1_800_000_000).unwrap())
            .unwrap();
    for scope in [
        json!({"kind":"vocabulary","category_ids":[1,1],"include_uncategorized":false}),
        json!({"kind":"vocabulary","category_ids":[2],"include_uncategorized":false}),
        json!({"kind":"vocabulary","category_ids":[0],"include_uncategorized":true}),
        json!({"kind":"vocabulary","category_ids":[-1],"include_uncategorized":false}),
        json!({"kind":"vocabulary","category_ids":[9_007_199_254_740_992_i64],"include_uncategorized":false}),
        json!({"kind":"vocabulary","category_ids":[],"include_uncategorized":false}),
        json!({"kind":"vocabulary","category_ids":[1]}),
        json!({"kind":"vocabulary","include_uncategorized":true}),
        json!({"kind":"vocabulary","category_ids":[1.5],"include_uncategorized":false}),
        json!({"kind":"vocabulary","category_ids":["1"],"include_uncategorized":false}),
        json!({"kind":"vocabulary","category_ids":[1],"include_uncategorized":"yes"}),
        json!({"kind":"all","category_ids":[1]}),
        json!({"kind":"needs_selection","pending":{"kind":"all"}}),
        json!({"kind":"unknown"}),
        json!({}),
        json!(null),
    ] {
        let mut value = serde_json::to_value(&snapshot).unwrap();
        value["preferences"]["review_scope"] = scope.clone();
        let bytes = serde_json::to_vec(&value).unwrap();
        assert!(
            read_learning_snapshot(bytes.as_slice(), 1_800_000_000).is_err(),
            "{scope}"
        );
        if let Ok(decoded) = serde_json::from_value::<LearningSnapshot>(value) {
            let mut empty = Connection::open_in_memory().unwrap();
            initialize(&empty).unwrap();
            assert!(import_learning_snapshot(&mut empty, &decoded, 1_800_000_000).is_err());
            assert!(learning_categories(&empty).unwrap().is_empty());
        }
        assert_eq!(get(&destination, id).unwrap().headword, "destination");
        assert_eq!(
            serde_json::to_value(
                export_learning_snapshot(&mut destination, 1_800_000_000).unwrap()
            )
            .unwrap(),
            before
        );
    }
}

#[test]
fn export_normalizes_stale_current_scope_and_roundtrips_the_remaining_choice() {
    use lexique_storage::*;
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let category = create_category(&connection, "Voyage").unwrap();
    for (ids, uncategorized, expected) in [
        (
            vec![category.id, 99],
            false,
            ReviewScope::Vocabulary {
                category_ids: vec![category.id],
                include_uncategorized: false,
            },
        ),
        (
            vec![99],
            true,
            ReviewScope::Vocabulary {
                category_ids: vec![],
                include_uncategorized: true,
            },
        ),
        (vec![99], false, ReviewScope::NeedsSelection {}),
    ] {
        let stale = ReviewScope::Vocabulary {
            category_ids: ids,
            include_uncategorized: uncategorized,
        };
        connection
            .execute(
                "INSERT OR REPLACE INTO app_metadata(key,value) VALUES('review-scope',?1)",
                [serde_json::to_string(&stale).unwrap()],
            )
            .unwrap();
        let snapshot = export_learning_snapshot(&mut connection, 1_800_000_000).unwrap();
        assert_eq!(snapshot.preferences.review_scope, expected);
        assert_eq!(review_scope(&connection).unwrap(), expected);
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let decoded = read_learning_snapshot(bytes.as_slice(), 1_800_000_000).unwrap();
        let mut destination = Connection::open_in_memory().unwrap();
        initialize(&destination).unwrap();
        import_learning_snapshot(&mut destination, &decoded, 1_800_000_000).unwrap();
        assert_eq!(review_scope(&destination).unwrap(), expected);
    }
}

#[test]
fn historical_batch_voice_survives_a_later_audio_replacement() {
    use lexique_storage::*;
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection, "école");
    add_review_batch(
        &mut connection,
        "first-batch",
        &[id, id, 999],
        1_800_000_001,
    )
    .unwrap();
    detach_word_audio(&mut connection, id, 1_800_000_002).unwrap();
    let (replacement, _) = request_selected_speech(
        &mut connection,
        &SpeechSpec::word("école", SpeechVoice::Male),
        id,
        1_800_000_002,
        true,
        Some("new-voice"),
    )
    .unwrap();
    let snapshot = export_learning_snapshot(&mut connection, 1_800_000_003).unwrap();
    let encoded = serde_json::to_vec(&snapshot).unwrap();
    let decoded = read_learning_snapshot(encoded.as_slice(), 1_800_000_003).unwrap();
    assert_eq!(
        decoded.batches[0].requested_vocabulary_ids,
        vec![id, id, 999]
    );
    assert_eq!(decoded.batches[0].voice, SpeechVoice::Female);
    assert_eq!(decoded.batches[0].items[1].vocabulary_id, 999);
    assert!(decoded.batches[0].items[1].error.is_some());
    let original_key = decoded.batches[0].items[0].semantic_key.as_deref().unwrap();
    assert_ne!(original_key, replacement);
    assert!(
        decoded
            .speech_sources
            .iter()
            .any(|source| source.semantic_key == original_key && source.spec.voice == "female")
    );
    assert!(
        decoded
            .speech_owners
            .iter()
            .any(|owner| owner.vocabulary_id == id && owner.semantic_key == replacement)
    );
    assert!(
        decoded
            .speech_owners
            .iter()
            .all(|owner| owner.semantic_key != original_key)
    );
}

#[test]
fn empty_snapshot_contains_the_complete_portable_contract() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    connection
        .execute(
            "INSERT INTO app_metadata(key,value) VALUES('private-service','secret-device-path')",
            [],
        )
        .unwrap();
    let snapshot = export_learning_snapshot(&mut connection, 1_800_000_000).unwrap();
    let value = serde_json::to_value(snapshot).unwrap();
    assert_eq!(value["snapshot_version"], 6);
    for collection in [
        "records",
        "save_operations",
        "cards",
        "progress",
        "ratings",
        "paused_vocabulary_ids",
        "batches",
        "speech_sources",
        "speech_owners",
        "speech_tasks",
        "audio_versions",
        "audio_selections",
        "audio_imports",
        "legacy_audio",
        "audio_operations",
        "audio_publications",
        "audio_repairs",
        "grammar_records",
        "grammar_exchange_identities",
        "grammar_save_operations",
        "deleted_grammar_operations",
        "categories",
        "retained_review_usage",
    ] {
        assert_eq!(value[collection], serde_json::json!([]), "{collection}");
    }
    assert_eq!(
        value["queue"],
        serde_json::json!({"context": null, "entries": []})
    );
    assert_eq!(
        value["preferences"]["interface"],
        serde_json::json!({"locale": "zh", "theme": "neo_ink"})
    );
    assert_eq!(
        value["preferences"]["speech"],
        serde_json::json!({"voice": "female", "wpm": 180})
    );
    assert_eq!(value["preferences"]["auto_enroll"], false);
    assert_eq!(
        value["preferences"]["review_scope"],
        serde_json::json!({"kind": "all"})
    );
    assert_eq!(value["preferences"]["grammar_sort"], "updated-desc");
    assert_eq!(value["preferences"]["undo_blocked"], false);
    assert_eq!(
        value["identities"],
        serde_json::json!({"records": 0, "cards": 0, "categories": 0})
    );
    assert_eq!(value["dictionary_catalog"]["next_id"], 1);
    assert_eq!(
        value["dictionary_catalog"]["entries"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        value["sync_learning"],
        serde_json::json!({"identities":[],"history":[],"conflicts":[],"aliases":[],"tombstones":[],"retained_usage":[]})
    );
    assert_eq!(value.as_object().unwrap().len(), 29);
    assert!(!value.to_string().contains("secret-device-path"));
}

#[test]
fn old_save_requests_and_unknown_example_sources_keep_their_original_meaning() {
    use lexique_storage::{
        DigestEntry, Example, Reference, SaveRequest, Snapshot, add_review, read_learning_snapshot,
        save,
    };
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let saved = save(
        &mut connection,
        &SaveRequest {
            category_ids: vec![],
            operation: "legacy-save".into(),
            headword: "école".into(),
            notes: "Mon\n筆記".into(),
            example_fr: String::new(),
            example_zh: String::new(),
            example_source: None,
            example_sense: Some(0),
            more_examples: vec![Example {
                sense: None,
                fr: "Une école.".into(),
                zh: String::new(),
                source: None,
            }],
            id: None,
            revision: None,
        },
        Some(Snapshot {
            reference: Reference {
                dictionary_id: None,
                dictionary: "synthetic".into(),
                lookup_key: "école".into(),
                version: "1".into(),
                attribution: None,
                license: Some("MIT".into()),
                source_url: None,
                license_url: None,
                sha256: "a".repeat(64),
            },
            digest: vec![DigestEntry {
                pronunciations: vec!["e.kɔl".into()],
                grammar: vec!["n".into()],
                translation: Some("学校".into()),
                core: None,
            }],
        }),
    )
    .unwrap();
    add_review(&mut connection, saved.record.id).unwrap();
    let snapshot = export_learning_snapshot(&mut connection, 1_800_000_000).unwrap();
    let mut value = serde_json::to_value(snapshot).unwrap();
    value["snapshot_version"] = serde_json::json!(1);
    value.as_object_mut().unwrap().remove("sync_learning");
    value["dictionary_catalog"]["entries"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["id"] != "builtin-core");
    assert_eq!(value["records"][0]["headword"], "école");
    assert_eq!(value["records"][0]["notes"], "Mon\n筆記");
    assert_eq!(
        value["records"][0]["example_source"],
        serde_json::Value::Null
    );
    assert_eq!(
        value["records"][0]["reference"]["dictionary_id"],
        serde_json::Value::Null
    );
    assert_eq!(
        value["records"][0]["more_examples"][0]["source"],
        serde_json::Value::Null
    );
    assert!(
        value["records"][0]
            .as_object()
            .unwrap()
            .contains_key("example_source")
    );
    assert!(
        value["records"][0]["more_examples"][0]
            .as_object()
            .unwrap()
            .contains_key("source")
    );
    assert_eq!(value["cards"].as_array().unwrap().len(), 2);
    assert_eq!(value["progress"], serde_json::json!([]));
    let request = value["save_operations"][0]["request"]
        .as_object_mut()
        .unwrap();
    for field in [
        "example_fr",
        "example_zh",
        "example_sense",
        "more_examples",
        "example_source",
    ] {
        request.remove(field);
    }
    let encoded = serde_json::to_vec(&value).unwrap();
    let decoded = read_learning_snapshot(encoded.as_slice(), 1_800_000_000).unwrap();
    assert_eq!(decoded.save_operations[0].request.example_fr, "");
    assert_eq!(decoded.save_operations[0].request.example_sense, None);
    assert_eq!(decoded.save_operations[0].request.more_examples.len(), 0);
    assert_eq!(decoded.records[0].more_examples[0].source, None);
}

#[test]
fn v2_core_senses_keep_all_fields_and_the_example_association_through_restore() {
    use lexique_storage::{get, import_learning_snapshot, read_learning_snapshot};
    use serde_json::json;
    let mut original = Connection::open_in_memory().unwrap();
    initialize(&original).unwrap();
    let id = saved_word(&mut original, "être");
    let mut value =
        serde_json::to_value(export_learning_snapshot(&mut original, 1_800_000_000).unwrap())
            .unwrap();
    let source = json!({
        "title": "Contract fixture", "version": "1", "attribution": "Fixture author",
        "source_url": "https://example.org/etre", "license": "CC BY-SA 4.0",
        "license_url": "https://creativecommons.org/licenses/by-sa/4.0/",
        "span": "selected sense 1", "modification": "Scoped fixture explanation"
    });
    let digest = json!([{
        "pronunciations": ["ɛtʁ"], "grammar": ["VER"], "translation": null,
        "core": {
            "sense_id": "3-1", "frozen_row": 3, "headword": "être", "source_headword": "être",
            "pos": "VER", "usage": "Verbe attributif : sujet + être + attribut.",
            "definition_fr": "Relier le sujet à une qualité ou à une identité.",
            "ipa": "ɛtʁ", "meaning_en": "to be, linking a subject to a quality or identity",
            "meaning_zh": "是；将主语与性质或身份相联系。",
            "field_sources": {"definition_fr": source, "ipa": source,
                "meaning_en": source, "meaning_zh": source}
        }
    }]);
    value["records"][0]["digest"] = digest.clone();
    value["records"][0]["reference"]["dictionary_id"] = json!("builtin-core");
    value["records"][0]["example_fr"] = json!("Elle est calme.");
    value["save_operations"][0]["request"]["example_fr"] = json!("Elle est calme.");
    let snapshot = read_learning_snapshot(
        serde_json::to_vec(&value).unwrap().as_slice(),
        1_800_000_000,
    )
    .unwrap();
    let mut restored = Connection::open_in_memory().unwrap();
    initialize(&restored).unwrap();
    import_learning_snapshot(&mut restored, &snapshot, 1_800_000_000).unwrap();
    let record = get(&restored, id).unwrap();
    assert_eq!(serde_json::to_value(record.digest).unwrap(), digest);
    assert_eq!(record.example_sense, Some(0));
    assert_eq!(record.example_fr, "Elle est calme.");
    for (path, invalid) in [
        ("/snapshot_version", json!(1)),
        ("/records/0/digest/0/core/meaning_zh", json!("")),
        (
            "/records/0/digest/0/core/field_sources/meaning_en/source_url",
            json!("javascript:alert(1)"),
        ),
    ] {
        let mut malformed = value.clone();
        *malformed.pointer_mut(path).unwrap() = invalid;
        assert!(
            read_learning_snapshot(
                serde_json::to_vec(&malformed).unwrap().as_slice(),
                1_800_000_000
            )
            .is_err(),
            "invalid core contract at {path}"
        );
    }
}
