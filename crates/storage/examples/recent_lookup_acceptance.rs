//! Verify public snapshot and checkpoint boundaries using a stopped native fixture.
use lexique_storage::*;
use lexique_sync as sync;
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use std::{error::Error, fs, path::PathBuf, time::SystemTime};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    assert_eq!(
        args.len(),
        2,
        "Expected native database and new evidence directory"
    );
    let database = PathBuf::from(&args[0]);
    let evidence = PathBuf::from(&args[1]);
    assert!(!evidence.exists(), "Preserve earlier evidence");
    fs::create_dir(&evidence)?;
    let mut source = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let history = dictionary_recent_lookups(&source)?;
    assert_eq!(history.len(), 10);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_secs() as i64;
    let snapshot = export_learning_snapshot(&mut source, now)?;
    assert_eq!(snapshot.records.len(), 5);
    assert_eq!(snapshot.cards.len(), 2);
    assert_eq!(snapshot.ratings.len(), 1);
    let encoded = serde_json::to_vec_pretty(&snapshot)?;
    assert!(!String::from_utf8_lossy(&encoded).contains("dictionary-recent-lookups"));
    fs::write(evidence.join("learning-snapshot.json"), &encoded)?;
    let decoded = read_learning_snapshot(encoded.as_slice(), now)?;
    let mut restored = Connection::open(evidence.join("restored.sqlite3"))?;
    initialize(&restored)?;
    record_dictionary_lookup(&mut restored, "local-restored-history")?;
    import_learning_snapshot(&mut restored, &decoded, now)?;
    assert_eq!(
        dictionary_recent_lookups(&restored)?,
        ["local-restored-history"]
    );
    let after = export_learning_snapshot(&mut restored, now)?;
    for key in ["records", "cards", "progress", "ratings", "save_operations"] {
        assert_eq!(
            serde_json::to_value(&after)?[key],
            serde_json::to_value(&snapshot)?[key],
            "Snapshot {key}"
        );
    }
    for headword in ["a", "à", "été", "être", "école"] {
        let actual = find(&restored, headword)?.expect("Restored canonical headword");
        assert_eq!(actual.headword, headword);
        assert_eq!(actual.notes, format!("Note conservée: {headword}"));
    }
    assert_eq!(
        find(&restored, "e\u{301}te\u{301}")?.unwrap().headword,
        "été"
    );
    // Export through a restored writable copy; checkpoint export binds dataset metadata.
    let records = export_sync_checkpoint(&mut restored, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")?;
    let bytes = sync::encode_jsonl(&records, sync::ObjectRole::Snapshot)?;
    assert!(!String::from_utf8_lossy(&bytes).contains("local-restored-history"));
    assert!(!String::from_utf8_lossy(&bytes).contains("dictionary-recent-lookups"));
    fs::write(evidence.join("checkpoint.jsonl"), &bytes)?;
    let sync::SnapshotRecord::Header(header) = &records[0] else {
        panic!("Checkpoint header")
    };
    let manifest = sync::CommitManifest {
        protocol_version: 1,
        dataset_id: header.metadata.dataset_id.clone(),
        epoch: header.metadata.epoch,
        commit_id: header.checkpoint_id.clone(),
        commit_type: sync::CommitType::Checkpoint,
        replica_id: header.metadata.created_by_replica.clone(),
        created_at: header.metadata.created_at.clone(),
        parent_commit_ids: vec![],
        covered_frontier: header.covered_frontier.clone(),
        superseded_by: None,
        objects: vec![sync::ObjectDescriptor {
            role: sync::ObjectRole::Snapshot,
            path: format!("snapshots/{}.jsonl", header.checkpoint_id),
            sha256: sync::sha256(&bytes),
            bytes: bytes.len() as u32,
            record_count: records.len() as u32,
            start_seq: None,
            end_seq: None,
        }],
    };
    let verified = sync::verify_checkpoint(&manifest, &[&bytes])?;
    let mut replacement = Connection::open(evidence.join("replacement.sqlite3"))?;
    initialize(&replacement)?;
    record_dictionary_lookup(&mut replacement, "local-checkpoint-history")?;
    replace_sync_checkpoint(&mut replacement, stage_sync_checkpoint(&verified)?, |_| {
        Ok(())
    })?;
    assert_eq!(
        dictionary_recent_lookups(&replacement)?,
        ["local-checkpoint-history"]
    );
    for headword in ["a", "à", "été", "être", "école"] {
        let actual = find(&replacement, headword)?.expect("Checkpoint canonical headword");
        assert_eq!(actual.headword, headword);
        assert_eq!(actual.notes, format!("Note conservée: {headword}"));
    }
    assert_eq!(
        find(&replacement, "e\u{301}te\u{301}")?.unwrap().headword,
        "été"
    );
    let checkpoint_snapshot = export_learning_snapshot(&mut replacement, now)?;
    assert_eq!(checkpoint_snapshot.records.len(), 5);
    assert_eq!(checkpoint_snapshot.cards.len(), 2);
    assert_eq!(checkpoint_snapshot.ratings.len(), 1);
    let mut edit = snapshot
        .save_operations
        .into_iter()
        .next()
        .expect("Native saved operation")
        .request;
    let original = find(&restored, &edit.headword)?.expect("Imported saved operation");
    assert_eq!(save(&mut restored, &edit, None)?.record.id, original.id);
    edit.operation = "native253-post-import-edit".into();
    edit.id = Some(original.id);
    edit.revision = Some(original.revision);
    edit.notes = "Edited through public storage after snapshot import".into();
    let updated = save(&mut restored, &edit, None)?.record;
    assert_eq!(updated.id, original.id);
    assert_eq!(updated.headword, original.headword);
    assert_eq!(find(&restored, &edit.headword)?.unwrap().notes, edit.notes);
    assert_eq!(dictionary_recent_lookups(&source)?, history);
    fs::write(
        evidence.join("results.json"),
        serde_json::to_vec_pretty(&json!({
            "passed": true, "records": 5, "cards": 2, "ratings": 1, "history": history,
            "snapshot_bytes": encoded.len(), "checkpoint_bytes": bytes.len(), "checkpoint_records": records.len(),
            "restored_local_history": dictionary_recent_lookups(&restored)?,
            "replacement_local_history": dictionary_recent_lookups(&replacement)?,
        "saved_operation_replay_and_post_import_edit": true,
            "canonical_headwords": ["a", "à", "été", "être", "école"],
        }))?,
    )?;
    Ok(())
}
