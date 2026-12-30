use serde_json::{Value, json};

#[test]
fn original_learning_day_and_overquota_history_are_preserved() {
    let request = json!({
        "day":"2026-12-19", "now":1797724800,
        "settings":{"retention_percent":80,"new_limit":1,"review_limit":2,"new_cards_ignore_review_limit":false},
        "usage":[
            {"learning_day":"2026-12-19","reviewed_at":1797720000,"new_cards":2,"review_cards":3},
            {"learning_day":"2026-12-18","reviewed_at":1797720000,"new_cards":8,"review_cards":9}
        ]
    });
    let actual: Value =
        serde_json::from_str(&lexique_core::learning::usage_json(&request.to_string())).unwrap();
    assert_eq!(
        actual,
        json!({"Ok":{"new_cards":2,"review_cards":3,"remaining_new":0,"remaining_review":0}})
    );
}

#[test]
fn web_snapshot_fills_only_host_metadata_and_rejects_missing_learning_state() {
    let request = json!({"captured_at":1797724800,"snapshot":{
        "snapshot_version":6,"records":[],"save_operations":[],"cards":[],"progress":[],"ratings":[],
        "queue":{"context":null,"entries":[]},"paused_vocabulary_ids":[],
        "grammar_records":[],"grammar_save_operations":[],"deleted_grammar_operations":[],"categories":[],
        "retained_review_usage":[],"identities":{"records":0,"cards":0,"categories":0},
        "sync_learning":{"identities":[],"history":[],"conflicts":[],"aliases":[],"tombstones":[],"retained_usage":[]},
        "preferences":{"review":{"retention_percent":80,"new_limit":20,"review_limit":200,"new_cards_ignore_review_limit":false},
            "review_scope":{"kind":"all"},"auto_enroll":false,"vocabulary_sort":"updated-desc","grammar_sort":"updated-desc"}
    }});
    let actual: Value = serde_json::from_str(&lexique_core::portable::snapshot_build_json(
        &request.to_string(),
    ))
    .unwrap();
    assert_eq!(actual["Ok"]["audio_versions"], json!([]));
    assert_eq!(
        actual["Ok"]["preferences"]["speech"],
        json!({"voice":"female","wpm":180})
    );
    assert_eq!(actual["Ok"]["dictionary_catalog"]["next_id"], json!(1));
    let mut invalid = request;
    invalid["snapshot"]
        .as_object_mut()
        .unwrap()
        .remove("ratings");
    let actual: Value = serde_json::from_str(&lexique_core::portable::snapshot_build_json(
        &invalid.to_string(),
    ))
    .unwrap();
    assert!(actual["Err"].as_str().unwrap().contains("ratings"));
}

#[test]
fn scope_pause_and_sort_keep_same_word_cards_independent() {
    let card = json!({"phase":"new","memory":null,"last_review_at":null,"due_at":null});
    let request = json!({"now":1797724800,"timezone":"UTC","scope":{"kind":"vocabulary","category_ids":[1],"include_uncategorized":false},
    "settings":{"retention_percent":80,"new_limit":20,"review_limit":200,"new_cards_ignore_review_limit":false},"usage":[],
    "candidates":[
        {"id":2,"vocabulary_id":1,"kind":"listening","category_ids":[1],"paused":false,"locked":false,"card":card},
        {"id":1,"vocabulary_id":1,"kind":"recognition","category_ids":[1],"paused":false,"locked":false,"card":card},
        {"id":3,"vocabulary_id":2,"kind":"recognition","category_ids":[1],"paused":true,"locked":false,"card":card},
        {"id":4,"vocabulary_id":3,"kind":"grammar","category_ids":[1],"paused":false,"locked":false,"card":card},
        {"id":5,"vocabulary_id":4,"kind":"recognition","category_ids":[2],"paused":false,"locked":false,"card":card}
    ]});
    let actual: Value =
        serde_json::from_str(&lexique_core::learning::queue_json(&request.to_string())).unwrap();
    assert_eq!(actual, json!({"Ok":{"order":[1,2],"quota_blocked":false}}));
}

#[test]
fn json_boundary_rejects_oversize_utf8_and_noncanonical_host_identity() {
    let oversized = vec![b' '; 16385];
    let actual: Value =
        serde_json::from_slice(&lexique_core::json::execute_json(1, &oversized)).unwrap();
    assert!(actual["Err"].as_str().unwrap().contains("limit"));
    let actual: Value =
        serde_json::from_slice(&lexique_core::json::execute_json(1, &[0xff])).unwrap();
    assert!(actual["Err"].as_str().unwrap().contains("UTF-8"));
    let actual: Value = serde_json::from_slice(&lexique_core::json::execute_json(
        11,
        br#"{"now":1797724800,"id":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}"#,
    ))
    .unwrap();
    assert!(actual["Err"].as_str().unwrap().contains("lowercase"));
}
