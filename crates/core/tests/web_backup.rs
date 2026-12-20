use serde_json::Value;

const CAPTURED: i64 = 1_797_800_000;

fn read(bytes: &[u8]) -> Value {
    let mut input = CAPTURED.to_le_bytes().to_vec();
    input.extend_from_slice(bytes);
    serde_json::from_slice(&lexique_core::json::execute_json(14, &input)).unwrap()
}

#[test]
fn public_backup_boundary_reads_legacy_json_versions_and_both_stored_archive_names() {
    let empty: Value =
        serde_json::from_str(include_str!("fixtures/empty-learning-v6.json")).unwrap();
    for version in 1..=6 {
        let mut snapshot = empty.clone();
        snapshot["snapshot_version"] = version.into();
        if version < 6 {
            snapshot.as_object_mut().unwrap().remove("sync_learning");
        }
        let result = read(&serde_json::to_vec(&snapshot).unwrap());
        assert_eq!(result["Ok"]["snapshot_version"], version, "{result}");
        assert_eq!(result["Ok"]["records"], serde_json::json!([]));
    }
    for bytes in [
        include_bytes!("fixtures/desktop-stored-backup.lexique-backup").as_slice(),
        include_bytes!("fixtures/documented-stored-backup.lexique-backup").as_slice(),
    ] {
        let result = read(bytes);
        assert_eq!(result["Ok"]["records"][0]["headword"], "école", "{result}");
        assert_eq!(result["Ok"]["cards"].as_array().unwrap().len(), 3);
        assert_eq!(result["Ok"]["ratings"][0]["operation"], "exchange-rating");
    }
}

#[test]
fn web_backup_discards_included_audio_while_preserving_logical_selection() {
    for bytes in [
        include_bytes!("fixtures/included-learning-v6.json").as_slice(),
        include_bytes!("fixtures/included-stored-backup.lexique-backup").as_slice(),
    ] {
        let result = read(bytes);
        assert_eq!(
            result["Ok"]["audio_versions"][0]["payload_status"], "source_missing",
            "{result}"
        );
        assert_eq!(result["Ok"]["audio_versions"][0]["verification"], "missing");
        assert_eq!(
            result["Ok"]["audio_selections"][0]["current_version"],
            "a".repeat(64)
        );
    }
    let mut legacy: Value =
        serde_json::from_str(include_str!("fixtures/empty-learning-v6.json")).unwrap();
    let source: Value =
        serde_json::from_str(include_str!("fixtures/included-learning-v6.json")).unwrap();
    legacy["records"] = source["records"].clone();
    legacy["identities"]["records"] = 2.into();
    legacy["sync_learning"]["identities"] = Value::Array(
        source["sync_learning"]["identities"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["entity"]["entity_kind"] == "vocabulary")
            .cloned()
            .collect(),
    );
    legacy["legacy_audio"] = serde_json::json!([{"vocabulary_id":1,"content_hash":"a".repeat(64),"payload_status":"included","exclusion_reason":null}]);
    assert_eq!(
        read(&serde_json::to_vec(&legacy).unwrap())["Ok"]["legacy_audio"][0]["payload_status"],
        "source_missing"
    );
}

#[test]
fn public_backup_boundary_rejects_corruption_ambiguity_compression_and_unknown_versions() {
    let mut snapshot: Value =
        serde_json::from_str(include_str!("fixtures/empty-learning-v6.json")).unwrap();
    snapshot["snapshot_version"] = 7.into();
    for bytes in [
        serde_json::to_vec(&snapshot).unwrap(),
        b"{broken".to_vec(),
        b"{\"snapshot_version\":6,\"snapshot_version\":6}".to_vec(),
        include_bytes!("fixtures/ambiguous-stored-backup.lexique-backup").to_vec(),
        b"null".to_vec(),
        b"[]".to_vec(),
        b"\"text\"".to_vec(),
    ] {
        assert!(read(&bytes)["Err"].is_string());
    }
    let valid = include_bytes!("fixtures/documented-stored-backup.lexique-backup");
    let central = valid.windows(4).position(|s| s == b"PK\x01\x02").unwrap();
    for offset in [14, 30, central + 10, central + 8, central + 42] {
        let mut corrupt = valid.to_vec();
        corrupt[offset] ^= 1;
        assert!(read(&corrupt)["Err"].is_string(), "mutated offset {offset}");
    }
    assert!(read(&valid[..valid.len() - 1])["Err"].is_string());
    assert!(
        serde_json::from_slice::<Value>(&lexique_core::json::execute_json(14, &[])).unwrap()["Err"]
            .is_string()
    );
}
