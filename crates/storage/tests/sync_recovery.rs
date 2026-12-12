use lexique_storage::*;
use rusqlite::{Connection, OpenFlags};
use std::{
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT_PATH_ID: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "lexique-sync-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_PATH_ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn request(operation: &str) -> GrammarSaveRequest {
    GrammarSaveRequest {
        operation: operation.into(),
        id: None,
        revision: None,
        title: "Règle".into(),
        body: "Une règle".into(),
        category_ids: vec![],
    }
}

#[test]
fn schema21_upgrade_preserves_learning_progress_quota_audio_and_portable_snapshot() {
    let mut db = Connection::open_in_memory().unwrap();
    initialize(&db).unwrap();
    let category = create_category(&db, "Temps").unwrap();
    let mut draft = request("migration-note");
    draft.category_ids.push(category.id);
    let saved = save_grammar(&db, &draft, 100).unwrap().record;
    let saved = save_grammar_card(
        &db,
        &GrammarCardRequest {
            operation: "migration-qa".into(),
            id: saved.id,
            revision: saved.revision,
            question: "Quand ?".into(),
            answer: "Maintenant".into(),
        },
        101,
    )
    .unwrap()
    .record;
    rate_card(
        &mut db,
        &RatingRequest {
            operation: "migration-rating".into(),
            card_id: saved.card.as_ref().unwrap().id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_100,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    db.execute("INSERT INTO vocabulary(headword,snapshot,notes,created_at,updated_at) VALUES('école',?1,'keep',100,100)",[serde_json::json!({"reference":null,"digest":[],"import_source":{"filename":"fixture.csv","format":"csv"}}).to_string()]).unwrap();
    let word = db.last_insert_rowid();
    let key = register_speech(&db, &SpeechSpec::word("école", SpeechVoice::Female)).unwrap();
    let audio = prepare_source_audio(&db, &key, &content_hash(b"OggSsynthetic"), 13, 1000).unwrap();
    verify_audio_content(&db, &audio.locator, 13).unwrap();
    complete_source_audio(&db, &audio.locator).unwrap();
    attach_word_audio_at(&db, word, 1000).unwrap();
    let mut before =
        serde_json::to_value(export_learning_snapshot(&mut db, 1_800_000_100).unwrap()).unwrap();
    let selected = selected_audio(&db, word).unwrap().unwrap().locator;
    db.execute_batch(include_str!("fixtures/remove_sync_schema.sql"))
        .unwrap();
    db.pragma_update(None, "user_version", 21).unwrap();
    initialize(&db).unwrap();
    let mut after =
        serde_json::to_value(export_learning_snapshot(&mut db, 1_800_000_100).unwrap()).unwrap();
    let old_sync = before
        .as_object_mut()
        .unwrap()
        .remove("sync_learning")
        .unwrap();
    let migrated_sync = after
        .as_object_mut()
        .unwrap()
        .remove("sync_learning")
        .unwrap();
    assert_eq!(migrated_sync["identities"].as_array().unwrap().len(), 4);
    assert_eq!(migrated_sync["history"].as_array().unwrap().len(), 1);
    assert_eq!(
        migrated_sync["history"][0]["local_operation"],
        "migration-rating"
    );
    assert_eq!(
        migrated_sync["history"][0]["record"]["payload"]["rating"],
        old_sync["history"][0]["record"]["payload"]["rating"]
    );
    assert_eq!(
        migrated_sync["history"][0]["record"]["payload"]["active"],
        true
    );
    assert_eq!(after, before);
    assert_eq!(
        selected_audio(&db, word).unwrap().unwrap().locator,
        selected
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM sync_entity_identities", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        4
    );
    assert!(sync_outbox(&db).unwrap().is_empty());
    let identity = sync_identity(&db, lexique_sync::EntityKind::Grammar, saved.id).unwrap();
    initialize(&db).unwrap();
    assert_eq!(
        serde_json::to_value(export_learning_snapshot(&mut db, 1_800_000_100).unwrap()).unwrap()["sync_learning"],
        migrated_sync
    );
    assert_eq!(
        sync_identity(&db, lexique_sync::EntityKind::Grammar, saved.id).unwrap(),
        identity
    );
    export_sync_checkpoint(&mut db, "cccccccccccccccccccccccccccccccc").unwrap();
}

#[test]
fn schema22_upgrade_preserves_outbox_frozen_bytes_identities_histories_preferences_and_audio() {
    let mut db = Connection::open_in_memory().unwrap();
    initialize(&db).unwrap();
    let note = save_grammar(&db, &request("schema22-note"), 100)
        .unwrap()
        .record;
    let note = save_grammar_card(
        &db,
        &GrammarCardRequest {
            operation: "schema22-card".into(),
            id: note.id,
            revision: note.revision,
            question: "Question".into(),
            answer: "Answer".into(),
        },
        101,
    )
    .unwrap()
    .record;
    rate_card(
        &mut db,
        &RatingRequest {
            operation: "schema22-rating".into(),
            card_id: note.card.unwrap().id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_100,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    set_sort_preference(&db, "headword-asc").unwrap();
    let speech = register_speech(&db, &SpeechSpec::word("école", SpeechVoice::Female)).unwrap();
    let audio =
        prepare_source_audio(&db, &speech, &content_hash(b"OggSsynthetic"), 13, 1000).unwrap();
    verify_audio_content(&db, &audio.locator, 13).unwrap();
    complete_source_audio(&db, &audio.locator).unwrap();
    let snapshot =
        serde_json::to_value(export_learning_snapshot(&mut db, 1_800_000_100).unwrap()).unwrap();
    let outbox = sync_outbox(&db).unwrap();
    let identity = sync_identity(&db, lexique_sync::EntityKind::Grammar, note.id).unwrap();
    let frozen = freeze_sync_batch(&mut db).unwrap().unwrap();
    db.execute_batch(include_str!("fixtures/remove_sync_engine.sql"))
        .unwrap();
    db.pragma_update(None, "user_version", 22).unwrap();
    initialize(&db).unwrap();
    assert_eq!(sync_outbox(&db).unwrap(), outbox);
    assert_eq!(
        sync_identity(&db, lexique_sync::EntityKind::Grammar, note.id).unwrap(),
        identity
    );
    let recovered = freeze_sync_batch(&mut db).unwrap().unwrap();
    assert_eq!(recovered.batch_id, frozen.batch_id);
    assert_eq!(recovered.objects, frozen.objects);
    assert_eq!(recovered.manifest.objects, frozen.manifest.objects);
    assert_eq!(
        serde_json::to_value(export_learning_snapshot(&mut db, 1_800_000_100).unwrap()).unwrap(),
        snapshot
    );
    assert_eq!(sort_preference(&db).unwrap(), "headword-asc");
    assert_eq!(
        db.query_row("SELECT count(*) FROM sync_operation_records", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn read_only_reopens_apply_the_same_connection_pragmas() {
    let fixture = Fixture::new();
    let path = fixture.0.join("learning.sqlite3");
    let db = Connection::open(&path).unwrap();
    initialize(&db).unwrap();
    drop(db);
    let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    configure_learning_connection(&db).unwrap();
    for (pragma, expected) in [
        ("foreign_keys", 1),
        ("busy_timeout", 5000),
        ("synchronous", 2),
    ] {
        assert_eq!(
            db.pragma_query_value(None, pragma, |r| r.get::<_, i32>(0))
                .unwrap(),
            expected
        );
    }
}

#[test]
fn process_exit_on_either_side_of_commit_keeps_business_and_outbox_together() {
    for phase in ["before", "after"] {
        let fixture = Fixture::new();
        let path = fixture.0.join("learning.sqlite3");
        let db = Connection::open(&path).unwrap();
        initialize(&db).unwrap();
        drop(db);
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "sync_process_exit_child", "--nocapture"])
            .env("LEXIQUE_SYNC_CRASH_DB", &path)
            .env("LEXIQUE_SYNC_CRASH_PHASE", phase)
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stderr)
        );
        let db = Connection::open(&path).unwrap();
        initialize(&db).unwrap();
        let expected = usize::from(phase == "after");
        assert_eq!(
            list_grammar(&db, "", "created-asc").unwrap().len(),
            expected
        );
        assert_eq!(sync_outbox(&db).unwrap().len(), expected);
        assert_eq!(sync_state(&db).unwrap().next_seq, expected as u64 + 1);
        save_grammar(&db, &request("after-restart"), 101).unwrap();
        let pending = sync_outbox(&db).unwrap();
        assert_eq!(pending.last().unwrap().seq.0, expected as u64 + 1);
        assert_eq!(pending.len(), expected + 1);
    }
}

#[test]
fn sync_process_exit_child() {
    let Some(path) = std::env::var_os("LEXIQUE_SYNC_CRASH_DB") else {
        return;
    };
    let db = Connection::open(path).unwrap();
    initialize(&db).unwrap();
    if std::env::var("LEXIQUE_SYNC_CRASH_PHASE").unwrap() == "before" {
        db.commit_hook(Some(|| std::process::exit(0))).unwrap();
    }
    save_grammar(&db, &request("crash-save"), 100).unwrap();
    std::process::exit(0);
}

#[test]
fn checkpoint_view_excludes_a_writer_committing_mid_export() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let fixture = Fixture::new();
    let path = fixture.0.join("learning.sqlite3");
    let mut db = Connection::open(&path).unwrap();
    initialize(&db).unwrap();
    db.pragma_update(None, "journal_mode", "WAL").unwrap();
    save_grammar(&db, &request("before-view"), 100).unwrap();
    let fired = Arc::new(AtomicBool::new(false));
    let observed = fired.clone();
    db.authorizer(Some(move |context: AuthContext<'_>| {
        if matches!(
            context.action,
            AuthAction::Read {
                table_name: "vocabulary",
                ..
            }
        ) && !observed.swap(true, Ordering::SeqCst)
        {
            let other = Connection::open(&path).unwrap();
            initialize(&other).unwrap();
            save_grammar(&other, &request("during-view"), 101).unwrap();
        }
        Authorization::Allow
    }))
    .unwrap();
    let records = export_sync_checkpoint(&mut db, "cccccccccccccccccccccccccccccccc").unwrap();
    db.authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        .unwrap();
    assert!(fired.load(Ordering::SeqCst));
    let lexique_sync::SnapshotRecord::Header(header) = &records[0] else {
        panic!("missing header")
    };
    assert_eq!(
        header.covered_frontier[&sync_state(&db).unwrap().replica_id].0,
        1
    );
    assert_eq!(
        records
            .iter()
            .filter(|r| matches!(r, lexique_sync::SnapshotRecord::Grammar(_)))
            .count(),
        1
    );
    assert_eq!(sync_outbox(&db).unwrap().len(), 2);
}

#[test]
fn oversized_local_import_survives_restart_and_rotation_but_cannot_publish() {
    let fixture = Fixture::new();
    let path = fixture.0.join("large.sqlite3");
    let mut db = Connection::open(&path).unwrap();
    initialize(&db).unwrap();
    let content = NoteImportContent {
        headword: "grand exemple".into(),
        notes: Some("A complete local import".into()),
        examples: Some(
            (0..31)
                .map(|i| NoteExample {
                    fr: format!("{i:02}{}", "f".repeat(19_998)),
                    zh: "z".repeat(20_000),
                })
                .collect(),
        ),
    };
    let request = content.create_request("large-local").unwrap();
    let saved = save_imported_note(
        &mut db,
        &request,
        None,
        ImportSource {
            format: NoteFormat::Csv,
            filename: "large.csv".into(),
        },
    )
    .unwrap()
    .record;
    let pending = sync_outbox(&db).unwrap();
    assert_eq!(pending.len(), 1);
    assert!(lexique_sync::encode_json(&pending[0]).is_err());
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    initialize(&db).unwrap();
    assert!(content.matches(&get(&db, saved.id).unwrap()));
    assert_eq!(sync_outbox(&db).unwrap(), pending);
    bind_sync_dataset(&mut db, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 1).unwrap();
    let rebound = sync_outbox(&db).unwrap();
    rotate_sync_replica(&mut db).unwrap();
    assert_eq!(sync_outbox(&db).unwrap(), rebound);
    assert_eq!(sync_state(&db).unwrap().next_seq, 1);
    let error = freeze_sync_batch(&mut db).unwrap_err();
    assert!(error.to_string().contains("1 MiB JSON line"), "{error}");
    assert_eq!(sync_outbox(&db).unwrap(), rebound);
    assert!(content.matches(&get(&db, saved.id).unwrap()));
}
