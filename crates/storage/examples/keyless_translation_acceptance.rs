//! Verify local translation preferences against a stopped native learning fixture.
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
    let preferences = serde_json::to_value(translation_preferences(&source, "zh")?)?;
    assert!(matches!(
        preferences["active_provider"].as_str(),
        Some("google" | "microsoft")
    ));
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_secs() as i64;
    let snapshot = export_learning_snapshot(&mut source, now)?;
    assert_eq!(snapshot.records.len(), 2);
    assert_eq!(snapshot.cards.len(), 2);
    assert_eq!(snapshot.ratings.len(), 1);
    let encoded = serde_json::to_vec_pretty(&snapshot)?;
    for excluded in [
        "translation-preferences",
        "active_provider",
        "native259-preserved",
    ] {
        assert!(!String::from_utf8_lossy(&encoded).contains(excluded));
    }
    fs::write(evidence.join("learning-snapshot.json"), &encoded)?;
    let decoded = read_learning_snapshot(encoded.as_slice(), now)?;
    let mut restored = Connection::open(evidence.join("restored.sqlite3"))?;
    initialize(&restored)?;
    import_learning_snapshot(&mut restored, &decoded, now)?;
    assert_eq!(
        serde_json::to_value(translation_preferences(&restored, "zh")?)?["active_provider"],
        "disabled"
    );
    let after = export_learning_snapshot(&mut restored, now)?;
    for key in ["records", "cards", "progress", "ratings", "save_operations"] {
        assert_eq!(
            serde_json::to_value(&after)?[key],
            serde_json::to_value(&snapshot)?[key],
            "Snapshot {key}"
        );
    }
    let records = export_sync_checkpoint(&mut restored, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")?;
    let bytes = sync::encode_jsonl(&records, sync::ObjectRole::Snapshot)?;
    for excluded in [
        "translation-preferences",
        "active_provider",
        "native259-preserved",
    ] {
        assert!(!String::from_utf8_lossy(&bytes).contains(excluded));
    }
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
    replace_sync_checkpoint(&mut replacement, stage_sync_checkpoint(&verified)?, |_| {
        Ok(())
    })?;
    for database in [&restored, &replacement] {
        assert_eq!(
            find(database, "e\u{301}cole")?.unwrap().notes,
            "Note conservée: école"
        );
        assert_eq!(
            find(database, "apprendre")?.unwrap().notes,
            "Note conservée: apprendre"
        );
    }
    let checkpoint_snapshot = export_learning_snapshot(&mut replacement, now)?;
    assert_eq!(checkpoint_snapshot.records.len(), 2);
    assert_eq!(checkpoint_snapshot.cards.len(), 2);
    assert_eq!(checkpoint_snapshot.ratings.len(), 1);
    assert_eq!(
        serde_json::to_value(translation_preferences(&source, "zh")?)?,
        preferences
    );
    fs::write(
        evidence.join("results.json"),
        serde_json::to_vec_pretty(&json!({
            "passed": true, "source_provider": preferences["active_provider"], "snapshot_excludes_translation": true,
            "sync_checkpoint_excludes_translation": true, "records": 2, "cards": 2, "ratings": 1,
            "snapshot_bytes": encoded.len(), "checkpoint_bytes": bytes.len(), "checkpoint_records": records.len(),
            "native_source_preferences_preserved": true, "canonical_headword_public_reads": true,
        }))?,
    )?;
    Ok(())
}
