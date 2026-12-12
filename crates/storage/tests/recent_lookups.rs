use lexique_storage::*;
use rusqlite::Connection;

#[test]
fn recent_headwords_survive_reopening_and_equivalent_spellings_move_to_front() {
    let path = std::env::temp_dir().join(format!("lexique-recent-{}.sqlite3", std::process::id()));
    assert!(!path.exists());
    {
        let mut db = Connection::open(&path).unwrap();
        initialize(&db).unwrap();
        assert!(dictionary_recent_lookups(&db).unwrap().is_empty());
        record_dictionary_lookup(&mut db, "école").unwrap();
        record_dictionary_lookup(&mut db, "être").unwrap();
        assert_eq!(
            record_dictionary_lookup(&mut db, "e\u{301}cole").unwrap(),
            ["école", "être"]
        );
    }
    {
        let db = Connection::open(&path).unwrap();
        assert_eq!(dictionary_recent_lookups(&db).unwrap(), ["école", "être"]);
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn learning_snapshots_exclude_recent_history_and_preserve_destination_history() {
    let mut source = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    record_dictionary_lookup(&mut source, "école").unwrap();
    let snapshot = export_learning_snapshot(&mut source, 1_800_000_200).unwrap();
    assert!(!serde_json::to_string(&snapshot).unwrap().contains("école"));
    let mut destination = Connection::open_in_memory().unwrap();
    initialize(&destination).unwrap();
    record_dictionary_lookup(&mut destination, "être").unwrap();
    import_learning_snapshot(&mut destination, &snapshot, 1_800_000_200).unwrap();
    assert_eq!(dictionary_recent_lookups(&destination).unwrap(), ["être"]);
}

#[test]
fn history_limits_and_invalid_writes_preserve_the_last_valid_list() {
    let mut db = Connection::open_in_memory().unwrap();
    initialize(&db).unwrap();
    for headword in [
        "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze",
    ] {
        record_dictionary_lookup(&mut db, headword).unwrap();
    }
    assert_eq!(
        dictionary_recent_lookups(&db).unwrap(),
        [
            "onze", "dix", "neuf", "huit", "sept", "six", "cinq", "quatre", "trois", "deux"
        ]
    );
    let expected = record_dictionary_lookup(&mut db, "deux").unwrap();
    assert_eq!(
        expected,
        [
            "deux", "onze", "dix", "neuf", "huit", "sept", "six", "cinq", "quatre", "trois"
        ]
    );
    for headword in ["", "  ", "école\n", "école\0", &"a".repeat(201)] {
        assert!(record_dictionary_lookup(&mut db, headword).is_err());
        assert_eq!(dictionary_recent_lookups(&db).unwrap(), expected);
    }
    db.execute_batch("PRAGMA query_only=ON").unwrap();
    assert!(record_dictionary_lookup(&mut db, "être").is_err());
    assert_eq!(dictionary_recent_lookups(&db).unwrap(), expected);
}

#[test]
fn corrupt_saved_history_is_visible_and_cannot_be_overwritten() {
    let mut db = Connection::open_in_memory().unwrap();
    initialize(&db).unwrap();
    for value in [
        "broken",
        r#"[1]"#,
        r#"["école","école"]"#,
        r#"["école"]"#,
        r#"["a\n"]"#,
        r#"[""]"#,
    ] {
        db.execute("INSERT INTO app_metadata VALUES('dictionary-recent-lookups',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [value]).unwrap();
        assert!(
            dictionary_recent_lookups(&db)
                .unwrap_err()
                .to_string()
                .contains("Invalid saved recent lookups")
        );
        assert!(record_dictionary_lookup(&mut db, "être").is_err());
        assert!(dictionary_recent_lookups(&db).is_err());
    }
}

#[test]
fn recent_history_preserves_distinct_canonical_identities_and_accepts_the_length_limit() {
    let mut db = Connection::open_in_memory().unwrap();
    initialize(&db).unwrap();
    for headword in ["a", "à", "Paris", "paris", "aujourd'hui", "aujourd’hui"] {
        record_dictionary_lookup(&mut db, headword).unwrap();
    }
    assert_eq!(
        dictionary_recent_lookups(&db).unwrap(),
        ["aujourd’hui", "aujourd'hui", "paris", "Paris", "à", "a"]
    );
    let longest = "é".repeat(200);
    assert_eq!(
        record_dictionary_lookup(&mut db, &longest).unwrap()[0],
        longest
    );
}

#[test]
fn checkpoint_replacement_keeps_local_history_outside_cloud_records() {
    let mut source = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    record_dictionary_lookup(&mut source, "école").unwrap();
    let records = export_sync_checkpoint(&mut source, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    assert!(!serde_json::to_string(&records).unwrap().contains("école"));
    assert!(sync_outbox(&source).unwrap().is_empty());
    let lexique_sync::SnapshotRecord::Header(header) = &records[0] else {
        panic!("header")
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
    record_dictionary_lookup(&mut destination, "être").unwrap();
    replace_sync_checkpoint(
        &mut destination,
        stage_sync_checkpoint(&verified).unwrap(),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(dictionary_recent_lookups(&destination).unwrap(), ["être"]);
}

#[test]
fn preserve_recent_lookups_copies_valid_clears_empty_and_rejects_corrupt() {
    let mut source = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    let mut destination = Connection::open_in_memory().unwrap();
    initialize(&destination).unwrap();

    record_dictionary_lookup(&mut source, "être").unwrap();
    record_dictionary_lookup(&mut source, "école").unwrap();
    record_dictionary_lookup(&mut destination, "ancien").unwrap();
    preserve_dictionary_recent_lookups(&source, &destination).unwrap();
    assert_eq!(
        dictionary_recent_lookups(&destination).unwrap(),
        ["école", "être"]
    );

    let empty_source = Connection::open_in_memory().unwrap();
    initialize(&empty_source).unwrap();
    preserve_dictionary_recent_lookups(&empty_source, &destination).unwrap();
    assert!(dictionary_recent_lookups(&destination).unwrap().is_empty());

    record_dictionary_lookup(&mut destination, "gardé").unwrap();
    source
        .execute(
            "INSERT INTO app_metadata VALUES('dictionary-recent-lookups','broken')
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [],
        )
        .unwrap();
    assert!(preserve_dictionary_recent_lookups(&source, &destination).is_err());
    assert_eq!(dictionary_recent_lookups(&destination).unwrap(), ["gardé"]);
}
