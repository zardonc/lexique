use lexique_core::scheduling::Rating;
use lexique_storage::{
    DigestEntry, Reference, SaveRequest, Snapshot, add_review, initialize, review_cards, save,
};
use rusqlite::Connection;
use std::sync::atomic::{AtomicUsize, Ordering};

static POSITION_QUERIES: AtomicUsize = AtomicUsize::new(0);
static PROGRESS_QUERIES: AtomicUsize = AtomicUsize::new(0);
static INITIAL_POSITION_UPDATES: AtomicUsize = AtomicUsize::new(0);

#[test]
fn initial_bulk_order_assigns_positions_without_repeated_renumbering() {
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    for index in 0..25 {
        connection.execute("INSERT INTO vocabulary(headword,snapshot,notes,created_at,updated_at) VALUES(?1,'{}','',1,1)", [format!("bulk-{index}")]).unwrap();
        let id = connection.last_insert_rowid();
        add_review(&mut connection, id).unwrap();
    }
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.new_limit = 100;
    settings.review_limit = 100;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    INITIAL_POSITION_UPDATES.store(0, Ordering::SeqCst);
    connection.trace_v2(
        TraceEventCodes::SQLITE_TRACE_STMT,
        Some(|event| {
            if let TraceEvent::Stmt(_, sql) = event
                && sql.starts_with("UPDATE review_queue_entries SET position")
            {
                INITIAL_POSITION_UPDATES.fetch_add(1, Ordering::SeqCst);
            }
        }),
    );
    let queue = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    connection.trace_v2(TraceEventCodes::empty(), None);
    assert_eq!(queue.cards.len(), 50);
    assert_eq!(INITIAL_POSITION_UPDATES.load(Ordering::SeqCst), 0);
    assert_eq!(
        queue.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        (1..=50).collect::<Vec<_>>()
    );
}

#[test]
fn queue_reindexes_positions_near_the_integer_limit() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let now = 1_700_000_000;
    lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    for (index, card) in cards.iter().enumerate() {
        connection
            .execute(
                "UPDATE review_queue_entries SET position=?1 WHERE card_id=?2",
                rusqlite::params![i64::MAX - 1 + index as i64, card.id],
            )
            .unwrap();
    }
    connection.execute("INSERT INTO vocabulary(headword,snapshot,notes,created_at,updated_at) VALUES('new','{}','',1,1)", []).unwrap();
    let other = connection.last_insert_rowid();
    add_review(&mut connection, other).unwrap();
    let positions = |connection: &Connection| {
        connection
            .prepare("SELECT card_id,position FROM review_queue_entries ORDER BY position")
            .unwrap()
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    let before = positions(&connection);
    connection.commit_hook(Some(|| true)).unwrap();
    assert!(lexique_storage::review_queue(&mut connection, now, "UTC").is_err());
    connection.commit_hook(None::<fn() -> bool>).unwrap();
    assert_eq!(positions(&connection), before);
    let queue = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert_eq!(queue.cards.len(), 4);
    let stable = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert_eq!(queue.cards, stable.cards);
}

#[test]
fn exhausted_position_gap_rolls_back_and_preserves_undo_after_reopening() {
    let path = std::env::temp_dir().join(format!(
        "lexique-position-gap-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let now = 1_700_000_000;
    let expected;
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        let first = saved_word(&mut connection);
        let mut cards = add_review(&mut connection, first).unwrap();
        connection.execute("INSERT INTO vocabulary(headword,snapshot,notes,created_at,updated_at) VALUES('second','{}','',1,1)", []).unwrap();
        let second = connection.last_insert_rowid();
        cards.extend(add_review(&mut connection, second).unwrap());
        let hidden = cards[2].id;
        lexique_storage::review_queue_filtered(&mut connection, now, "UTC", |card| {
            Ok(card.id != hidden)
        })
        .unwrap();
        let positions = |connection: &Connection| {
            connection
                .prepare("SELECT card_id,position FROM review_queue_entries ORDER BY position")
                .unwrap()
                .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        for (index, (id, _)) in positions(&connection).iter().enumerate() {
            connection
                .execute(
                    "UPDATE review_queue_entries SET position=?1 WHERE card_id=?2",
                    rusqlite::params![index as i64, id],
                )
                .unwrap();
        }
        let before = positions(&connection);
        connection.commit_hook(Some(|| true)).unwrap();
        assert!(lexique_storage::review_queue(&mut connection, now, "UTC").is_err());
        connection.commit_hook(None::<fn() -> bool>).unwrap();
        assert_eq!(positions(&connection), before);
        expected = cards.iter().map(|card| card.id).collect::<Vec<_>>();
        let queue = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
        assert_eq!(
            queue.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
            expected
        );
        assert!(
            positions(&connection)
                .windows(2)
                .all(|pair| pair[1].1 - pair[0].1 > 1)
        );
        lexique_storage::rate_card(
            &mut connection,
            &lexique_storage::RatingRequest {
                operation: "gap-rating".into(),
                card_id: expected[0],
                expected_revision: 0,
                rating: Rating::Good,
                now,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
    }
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        lexique_storage::undo_rating(&mut connection, "gap-undo", "gap-rating").unwrap();
        lexique_storage::undo_rating(&mut connection, "gap-undo", "gap-rating").unwrap();
        assert_eq!(
            lexique_storage::review_queue(&mut connection, now, "UTC")
                .unwrap()
                .cards
                .iter()
                .map(|card| card.id)
                .collect::<Vec<_>>(),
            expected
        );
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn zero_limits_preserve_both_due_intraday_cards() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let now = 1_700_000_000;
    for card in &cards {
        connection.execute("INSERT INTO review_progress VALUES(?1,1,?2)", rusqlite::params![card.id, serde_json::json!({"phase":"learning_first","memory":null,"last_review_at":now-120,"due_at":now-60}).to_string()]).unwrap();
    }
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.new_limit = 0;
    settings.review_limit = 0;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let inventory = lexique_storage::review_card_inventory(&connection).unwrap();
    assert_eq!(inventory.len(), 2);
    let queue = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert_eq!(
        queue.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        cards.iter().map(|card| card.id).collect::<Vec<_>>()
    );
}

#[test]
fn queue_audio_checks_do_not_hold_a_database_snapshot() {
    let path = std::env::temp_dir().join(format!(
        "lexique-queue-io-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut connection = Connection::open(&path).unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    add_review(&mut connection, word).unwrap();
    let writer = Connection::open(&path).unwrap();
    writer.busy_timeout(std::time::Duration::ZERO).unwrap();
    let mut committed = false;
    let result =
        lexique_storage::review_queue_filtered(&mut connection, 1_700_000_000, "UTC", |_| {
            if !committed {
                writer
                    .execute_batch(
                        "BEGIN IMMEDIATE; UPDATE review_settings SET new_limit=0; COMMIT",
                    )
                    .unwrap();
                committed = true;
            }
            Ok(true)
        });
    assert!(committed);
    // A concurrent eligibility change must never return the obsolete snapshot.
    assert!(result.unwrap().cards.is_empty());
    let mut probes = 0;
    let result =
        lexique_storage::review_queue_filtered(&mut connection, 1_700_000_000, "UTC", |_| {
            probes += 1;
            writer
                .execute("UPDATE review_settings SET new_limit=new_limit+1", [])
                .unwrap();
            Ok(true)
        });
    assert!(matches!(
        result,
        Err(lexique_storage::StorageError::QueueChanged)
    ));
    assert_eq!(probes, 6, "three bounded attempts over two cards");
    drop(writer);
    drop(connection);
    std::fs::remove_file(path).unwrap();
}

fn count_position_queries(event: rusqlite::trace::TraceEvent<'_>) {
    if let rusqlite::trace::TraceEvent::Stmt(_, sql) = event {
        if sql.starts_with("SELECT position FROM review_queue_entries WHERE card_id") {
            POSITION_QUERIES.fetch_add(1, Ordering::Relaxed);
        }
        if sql.starts_with("SELECT c.id, p.revision, p.state FROM review_cards") {
            PROGRESS_QUERIES.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[test]
fn warm_queue_reuses_the_loaded_positions() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let now = 1_700_000_000;
    lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    POSITION_QUERIES.store(0, Ordering::Relaxed);
    PROGRESS_QUERIES.store(0, Ordering::Relaxed);
    connection.trace_v2(
        rusqlite::trace::TraceEventCodes::SQLITE_TRACE_STMT,
        Some(count_position_queries),
    );
    let queue = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    let progress =
        lexique_storage::review_progress_batch(&connection, &[cards[1].id, cards[0].id]).unwrap();
    assert!(
        progress
            .iter()
            .all(|progress| progress.revision == 0 && progress.card.due_at.is_none())
    );
    connection.trace_v2(rusqlite::trace::TraceEventCodes::empty(), None);
    assert_eq!(queue.cards.len(), cards.len());
    assert_eq!(POSITION_QUERIES.load(Ordering::Relaxed), 0);
    assert_eq!(PROGRESS_QUERIES.load(Ordering::Relaxed), 0);
}

fn saved_word(connection: &mut Connection) -> i64 {
    let request = SaveRequest {
        category_ids: vec![],
        operation: "create-review-word".into(),
        headword: "école".into(),
        notes: "my notes".into(),
        example_fr: String::new(),
        example_zh: String::new(),
        example_source: None,
        example_sense: None,
        more_examples: vec![],
        id: None,
        revision: None,
    };
    let snapshot = Snapshot {
        reference: Reference {
            dictionary_id: None,
            dictionary: "FreeDict".into(),
            lookup_key: "école".into(),
            version: "1".into(),
            attribution: Some("source".into()),
            license: Some("CC-BY-SA-3.0".into()),
            source_url: Some("https://example.org".into()),
            license_url: Some("https://example.org".into()),
            sha256: "a".repeat(64),
        },
        digest: vec![DigestEntry {
            pronunciations: vec![],
            grammar: vec![],
            translation: Some("学校".into()),
            core: None,
        }],
    };
    save(connection, &request, Some(snapshot))
        .unwrap()
        .record
        .id
}

#[test]
fn batch_progress_preserves_order_duplicates_defaults_and_errors() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    connection
        .execute(
            "INSERT INTO review_progress VALUES(?1,7,?2)",
            rusqlite::params![
                cards[1].id,
                r#"{"phase":"learning_first","memory":null,"last_review_at":900,"due_at":1010}"#
            ],
        )
        .unwrap();
    let mut ids = vec![cards[1].id; 101];
    ids[1] = cards[0].id;
    let before = connection.total_changes();
    let progress = lexique_storage::review_progress_batch(&connection, &ids).unwrap();
    assert_eq!(progress.len(), 101);
    assert_eq!(progress[0].revision, 7);
    assert_eq!(progress[0].card.due_at, Some(1010));
    assert_eq!(progress[1].revision, 0);
    assert_eq!(progress[1].card.due_at, None);
    assert_eq!(progress[100].revision, 7);
    assert!(
        lexique_storage::review_progress_batch(&connection, &[])
            .unwrap()
            .is_empty()
    );
    assert!(lexique_storage::review_progress_batch(&connection, &[i64::MAX]).is_err());
    assert_eq!(connection.total_changes(), before);
    connection
        .execute("UPDATE review_progress SET state='invalid'", [])
        .unwrap();
    assert!(lexique_storage::review_progress_batch(&connection, &[cards[1].id]).is_err());
}

#[test]
fn stable_queue_can_read_while_another_connection_owns_the_writer() {
    let path = std::env::temp_dir().join(format!(
        "lexique-queue-reader-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut connection = Connection::open(&path).unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    add_review(&mut connection, word).unwrap();
    let now = 1_700_000_000;
    let expected = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    connection.busy_timeout(std::time::Duration::ZERO).unwrap();
    let writer = Connection::open(&path).unwrap();
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    let actual = lexique_storage::review_queue(&mut connection, now, "UTC");
    writer.execute_batch("ROLLBACK").unwrap();
    drop(writer);
    drop(connection);
    std::fs::remove_file(path).unwrap();
    assert_eq!(actual.unwrap().cards, expected.cards);
}

#[test]
fn pausing_both_cards_survives_undo_and_resume_preserves_progress() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let now = 1_700_000_000;
    lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "pause-rating".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    lexique_storage::set_review_paused(&mut connection, word, true).unwrap();
    assert!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .is_empty()
    );
    assert_eq!(
        lexique_storage::review_availability(&connection, cards[1].id, now, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        Some("paused")
    );
    lexique_storage::undo_rating(&mut connection, "pause-undo", "pause-rating").unwrap();
    assert!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .is_empty()
    );
    assert_eq!(add_review(&mut connection, word).unwrap(), cards);
    lexique_storage::set_review_paused(&mut connection, word, false).unwrap();
    assert_eq!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .len(),
        2
    );
    assert_eq!(
        lexique_storage::review_progress(&connection, cards[0].id)
            .unwrap()
            .card
            .phase,
        lexique_core::scheduling::Phase::New
    );
}

#[test]
fn resumed_cards_respect_quota_and_audio() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let now = 1_700_000_000;
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.new_limit = 1;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    lexique_storage::set_review_paused(&mut connection, word, true).unwrap();
    assert!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .is_empty()
    );
    lexique_storage::set_review_paused(&mut connection, word, false).unwrap();

    let queue = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert_eq!(queue.cards.len(), 1);
    assert_eq!(queue.cards[0].id, cards[0].id);
    settings.new_limit = 2;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    assert_eq!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .len(),
        2
    );
    let without_audio =
        lexique_storage::review_queue_filtered(&mut connection, now, "UTC", |card| {
            Ok(card.kind != "listening")
        })
        .unwrap();
    assert_eq!(without_audio.cards.len(), 1);
    assert_eq!(without_audio.cards[0].id, cards[0].id);

    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "resume-deferral".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    lexique_storage::set_review_paused(&mut connection, word, true).unwrap();
    lexique_storage::set_review_paused(&mut connection, word, false).unwrap();
    assert_eq!(
        lexique_storage::review_availability(&connection, cards[1].id, now, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        None
    );
    assert!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .iter()
            .any(|card| card.id == cards[1].id)
    );
}

#[test]
fn auto_enrollment_applies_only_to_newly_saved_words() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let existing = saved_word(&mut connection);
    assert!(!lexique_storage::auto_enroll(&connection).unwrap());
    lexique_storage::set_auto_enroll(&connection, true).unwrap();
    assert!(review_cards(&connection, existing).unwrap().is_empty());
    let original = lexique_storage::get(&connection, existing).unwrap();
    let request = SaveRequest {
        category_ids: vec![],
        operation: "new-auto-word".into(),
        headword: "bonjour".into(),
        notes: String::new(),
        example_fr: String::new(),
        example_zh: String::new(),
        example_source: None,
        example_sense: None,
        more_examples: vec![],
        id: None,
        revision: None,
    };
    let snapshot = Snapshot {
        reference: original.reference.unwrap(),
        digest: original.digest,
    };
    let result = save(&mut connection, &request, Some(snapshot)).unwrap();
    let cards = review_cards(&connection, result.record.id).unwrap();
    assert_eq!(cards.len(), 2);
    assert_eq!(
        add_review(&mut connection, result.record.id).unwrap(),
        cards
    );
    assert_eq!(
        save(&mut connection, &request, None).unwrap().record.id,
        result.record.id
    );
    assert_eq!(review_cards(&connection, result.record.id).unwrap(), cards);
    lexique_storage::set_auto_enroll(&connection, false).unwrap();
    assert_eq!(review_cards(&connection, result.record.id).unwrap(), cards);
}

#[test]
fn auto_enrollment_rolls_back_word_and_cards_when_card_creation_fails() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let existing = saved_word(&mut connection);
    let original = lexique_storage::get(&connection, existing).unwrap();
    lexique_storage::set_auto_enroll(&connection, true).unwrap();
    connection.execute_batch("CREATE TRIGGER fail_listening BEFORE INSERT ON review_cards WHEN NEW.kind = 'listening' BEGIN SELECT RAISE(ABORT, 'card creation failed'); END;").unwrap();
    let request = SaveRequest {
        category_ids: vec![],
        operation: "failed-auto-word".into(),
        headword: "bonjour".into(),
        notes: String::new(),
        example_fr: String::new(),
        example_zh: String::new(),
        example_source: None,
        example_sense: None,
        more_examples: vec![],
        id: None,
        revision: None,
    };
    let snapshot = Snapshot {
        reference: original.reference.unwrap(),
        digest: original.digest,
    };
    assert!(save(&mut connection, &request, Some(snapshot)).is_err());
    let word_count: i64 = connection
        .query_row("SELECT count(*) FROM vocabulary", [], |row| row.get(0))
        .unwrap();
    let card_count: i64 = connection
        .query_row("SELECT count(*) FROM review_cards", [], |row| row.get(0))
        .unwrap();
    assert_eq!(word_count, 1);
    assert_eq!(card_count, 0);
}

#[test]
fn paused_cards_and_auto_enrollment_persist_after_reopening() {
    let path = std::env::temp_dir().join(format!(
        "lexique-management-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut connection = Connection::open(&path).unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    lexique_storage::set_auto_enroll(&connection, true).unwrap();
    lexique_storage::set_review_paused(&mut connection, word, true).unwrap();
    drop(connection);
    let mut connection = Connection::open(&path).unwrap();
    initialize(&connection).unwrap();
    assert!(lexique_storage::auto_enroll(&connection).unwrap());
    assert!(lexique_storage::review_paused(&connection, word).unwrap());
    assert!(
        lexique_storage::rate_card(
            &mut connection,
            &lexique_storage::RatingRequest {
                operation: "paused-attempt".into(),
                card_id: cards[0].id,
                expected_revision: 0,
                rating: Rating::Good,
                now: 1_700_000_000,
                timezone: "UTC".into(),
            }
        )
        .is_err()
    );
    assert_eq!(add_review(&mut connection, word).unwrap(), cards);
    assert!(lexique_storage::review_paused(&connection, word).unwrap());
    lexique_storage::set_review_paused(&mut connection, word, false).unwrap();
    assert_eq!(
        lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC")
            .unwrap()
            .cards
            .len(),
        2
    );
    drop(connection);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn undo_rating_restores_queue_and_can_be_retried() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let before = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "undo-rating".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    lexique_storage::undo_rating(&mut connection, "undo-1", "undo-rating").unwrap();
    lexique_storage::undo_rating(&mut connection, "undo-1", "undo-rating").unwrap();
    let retry = lexique_storage::RatingRequest {
        operation: "undo-rating".into(),
        card_id: cards[0].id,
        expected_revision: 0,
        rating: Rating::Good,
        now: 1_700_000_000,
        timezone: "UTC".into(),
    };
    assert!(lexique_storage::rate_card(&mut connection, &retry).is_err());
    let progress = lexique_storage::review_progress(&connection, cards[0].id).unwrap();
    assert_eq!(progress.card.phase, lexique_core::scheduling::Phase::New);
    let after = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    assert_eq!(after.cards, before.cards);
    let next = lexique_storage::RatingRequest {
        operation: "after-undo".into(),
        card_id: cards[0].id,
        expected_revision: progress.revision,
        rating: Rating::Easy,
        now: 1_700_000_000,
        timezone: "UTC".into(),
    };
    lexique_storage::rate_card(&mut connection, &next).unwrap();
    lexique_storage::undo_rating(&mut connection, "undo-1", "undo-rating").unwrap();
    assert_eq!(
        lexique_storage::undo_target(&connection)
            .unwrap()
            .as_deref(),
        Some("after-undo")
    );
    assert!(
        lexique_storage::undo_rating(&mut connection, "different-undo", "undo-rating").is_err()
    );
}

#[test]
fn undo_rating_outside_queue_keeps_later_notes_and_settings() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    lexique_storage::review_queue_filtered(&mut connection, 1_700_000_000, "UTC", |card| {
        Ok(card.id != cards[0].id)
    })
    .unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "direct-rating".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let record = lexique_storage::get(&connection, word).unwrap();
    let edited = save(
        &mut connection,
        &SaveRequest {
            category_ids: vec![],
            operation: "edit-after-rating".into(),
            headword: record.headword,
            notes: "Notes saved after the rating\nÉcole : mon exemple.".into(),
            example_fr: "Je vais à l'école.".into(),
            example_source: None,
            example_sense: Some(0),
            example_zh: "我去学校。".into(),
            more_examples: vec![],
            id: Some(word),
            revision: Some(record.revision),
        },
        None,
    )
    .unwrap();
    assert_eq!(edited.outcome, "updated");
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.new_limit = 1;
    settings.review_limit = 7;
    settings.retention_percent = 85;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    lexique_storage::undo_rating(&mut connection, "direct-undo", "direct-rating").unwrap();
    assert_eq!(
        lexique_storage::review_settings(&connection).unwrap(),
        settings
    );
    assert_eq!(
        serde_json::to_value(lexique_storage::get(&connection, word).unwrap()).unwrap(),
        serde_json::to_value(edited.record).unwrap()
    );
    assert_eq!(
        lexique_storage::review_progress(&connection, cards[0].id)
            .unwrap()
            .card
            .phase,
        lexique_core::scheduling::Phase::New
    );
}

#[test]
fn stale_undo_from_another_connection_preserves_newer_rating() {
    let path = std::env::temp_dir().join(format!(
        "lexique-undo-concurrent-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    {
        let mut first = Connection::open(&path).unwrap();
        initialize(&first).unwrap();
        let mut second = Connection::open(&path).unwrap();
        initialize(&second).unwrap();
        let word = saved_word(&mut first);
        let card = add_review(&mut first, word).unwrap()[0].id;
        lexique_storage::rate_card(
            &mut first,
            &lexique_storage::RatingRequest {
                operation: "first-connection-rating".into(),
                card_id: card,
                expected_revision: 0,
                rating: Rating::Good,
                now: 1_700_000_000,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        let target = lexique_storage::undo_target(&first).unwrap().unwrap();
        let before = lexique_storage::review_progress(&second, card).unwrap();
        let now = before.card.due_at.unwrap();
        lexique_storage::rate_card(
            &mut second,
            &lexique_storage::RatingRequest {
                operation: "second-connection-rating".into(),
                card_id: card,
                expected_revision: before.revision,
                rating: Rating::Easy,
                now,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        let newer = lexique_storage::review_progress(&second, card).unwrap();
        assert!(matches!(
            lexique_storage::undo_rating(&mut first, "stale-connection-undo", &target),
            Err(lexique_storage::StorageError::Invalid(_))
        ));
        assert_eq!(
            serde_json::to_value(lexique_storage::review_progress(&first, card).unwrap()).unwrap(),
            serde_json::to_value(newer).unwrap()
        );
        assert_eq!(
            lexique_storage::undo_target(&first).unwrap().as_deref(),
            Some("second-connection-rating")
        );
        lexique_storage::undo_rating(
            &mut first,
            "current-connection-undo",
            "second-connection-rating",
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(
                lexique_storage::review_progress(&second, card)
                    .unwrap()
                    .card
            )
            .unwrap(),
            serde_json::to_value(before.card).unwrap()
        );
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn undo_restores_queue_after_timezone_change_within_learning_day() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let before = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "timezone-rating".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "Europe/Paris".into(),
        },
    )
    .unwrap();
    lexique_storage::undo_rating(&mut connection, "timezone-undo", "timezone-rating").unwrap();
    let after =
        lexique_storage::review_queue(&mut connection, 1_700_000_000, "Europe/Paris").unwrap();
    assert_eq!(after.cards, before.cards);
}

#[test]
fn undo_prior_learning_day_does_not_change_current_day_quota_after_travel() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let first = saved_word(&mut connection);
    let cards = add_review(&mut connection, first).unwrap();
    connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES ('second', '{}', '', 1, 1)", []).unwrap();
    let second_id = connection.last_insert_rowid();
    let second = add_review(&mut connection, second_id).unwrap();
    lexique_storage::set_review_settings(
        &connection,
        &lexique_storage::ReviewSettings {
            retention_percent: 90,
            new_limit: 1,
            review_limit: 50,
            new_cards_ignore_review_limit: false,
        },
    )
    .unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "travel-undo-rating".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let before = lexique_storage::review_availability(
        &connection,
        second[0].id,
        1_700_000_000,
        "Asia/Tokyo",
    )
    .unwrap();
    assert_eq!(before.reason, None);
    lexique_storage::undo_rating(&mut connection, "travel-undo", "travel-undo-rating").unwrap();
    let after = lexique_storage::review_availability(
        &connection,
        second[0].id,
        1_700_000_000,
        "Asia/Tokyo",
    )
    .unwrap();
    assert_eq!(after.reason, None);
}

#[test]
fn undo_restores_minute_and_long_term_states() {
    for (initial, name) in [(Rating::Good, "minute"), (Rating::Easy, "long")] {
        let mut connection = Connection::open_in_memory().unwrap();
        initialize(&connection).unwrap();
        let word = saved_word(&mut connection);
        let card = add_review(&mut connection, word).unwrap()[0].id;
        lexique_storage::rate_card(
            &mut connection,
            &lexique_storage::RatingRequest {
                operation: format!("{name}-first"),
                card_id: card,
                expected_revision: 0,
                rating: initial,
                now: 1_700_000_000,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        let before = lexique_storage::review_progress(&connection, card).unwrap();
        let due = before.card.due_at.unwrap();
        lexique_storage::review_queue(&mut connection, due, "UTC").unwrap();
        lexique_storage::rate_card(
            &mut connection,
            &lexique_storage::RatingRequest {
                operation: format!("{name}-second"),
                card_id: card,
                expected_revision: before.revision,
                rating: Rating::Good,
                now: due,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        lexique_storage::undo_rating(
            &mut connection,
            &format!("{name}-undo"),
            &format!("{name}-second"),
        )
        .unwrap();
        let restored = lexique_storage::review_progress(&connection, card).unwrap();
        assert_eq!(
            serde_json::to_value(restored.card).unwrap(),
            serde_json::to_value(before.card).unwrap()
        );
    }
}

#[test]
fn undo_legacy_position_only_snapshot_rebuilds_queue_and_reports_retry() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let card = add_review(&mut connection, word).unwrap()[0].id;
    lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "legacy-rating".into(),
            card_id: card,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    connection.execute("UPDATE review_ratings SET queue_before = json_remove(queue_before, '$.ordered_cards') WHERE operation = 'legacy-rating'", []).unwrap();
    assert!(lexique_storage::undo_rating(&mut connection, "legacy-undo", "legacy-rating").unwrap());
    assert!(lexique_storage::undo_rating(&mut connection, "legacy-undo", "legacy-rating").unwrap());
    let after = lexique_storage::review_progress(&connection, card).unwrap();
    assert_eq!(after.card.phase, lexique_core::scheduling::Phase::New);
    assert!(
        lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC")
            .unwrap()
            .cards
            .iter()
            .any(|entry| entry.id == card)
    );
}

#[test]
fn legacy_schema_upgrade_undo_retry_survives_reopening() {
    let path = std::env::temp_dir().join(format!(
        "lexique-legacy-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        let word = saved_word(&mut connection);
        let card = add_review(&mut connection, word).unwrap()[0].id;
        lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
        lexique_storage::rate_card(
            &mut connection,
            &lexique_storage::RatingRequest {
                operation: "legacy-file".into(),
                card_id: card,
                expected_revision: 0,
                rating: Rating::Good,
                now: 1_700_000_000,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        connection.execute("UPDATE review_ratings SET queue_before = json_remove(queue_before, '$.ordered_cards')", []).unwrap();
        connection
            .execute_batch(include_str!("fixtures/remove_sync_schema.sql"))
            .unwrap();
        connection
            .execute_batch("DROP TRIGGER grammar_exchange_identity_insert; DROP TABLE grammar_exchange_identities;")
            .unwrap();
        let triggers = connection.prepare("SELECT name FROM sqlite_master WHERE type='trigger' AND name LIKE 'queue_revision_%'").unwrap().query_map([], |row| row.get::<_,String>(0)).unwrap().collect::<Result<Vec<_>,_>>().unwrap();
        for trigger in triggers {
            connection
                .execute_batch(&format!("DROP TRIGGER {trigger}"))
                .unwrap();
        }
        connection.execute_batch("DROP TABLE grammar_cards; DROP TABLE record_categories; DROP TABLE learning_categories; DROP TABLE retained_review_usage; DROP TABLE deleted_grammar_operations; DROP VIEW audio_version_protection; DROP TABLE review_queue_changes; DROP TABLE word_audio_repairs; DROP TABLE word_audio_operations; DROP TABLE word_audio_publications; DROP TABLE word_audio_imports; DROP TABLE word_audio_selections; DROP TABLE speech_versions; DROP TABLE review_batch_items; DROP TABLE review_batches; DROP TABLE speech_tasks; DROP TABLE speech_owners; DROP TABLE legacy_speech; DROP TABLE speech_assets;").unwrap();
        connection.execute_batch("DROP TABLE review_paused; DROP INDEX review_ratings_undo_operation; ALTER TABLE review_ratings DROP COLUMN undo_operation; ALTER TABLE review_ratings DROP COLUMN undo_queue_rebuilt; ALTER TABLE vocabulary DROP COLUMN example_fr; ALTER TABLE vocabulary DROP COLUMN example_zh; ALTER TABLE vocabulary DROP COLUMN more_examples; ALTER TABLE vocabulary DROP COLUMN example_sense; ALTER TABLE vocabulary DROP COLUMN example_source; PRAGMA user_version = 5;").unwrap();
    }
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        lexique_storage::review_queue(&mut connection, 1_700_086_400, "UTC").unwrap();
        assert!(
            lexique_storage::undo_rating(&mut connection, "legacy-file-undo", "legacy-file")
                .unwrap()
        );
    }
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        assert!(
            lexique_storage::undo_rating(&mut connection, "legacy-file-undo", "legacy-file")
                .unwrap()
        );
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn undo_rejects_invalid_saved_card_state_without_changing_progress() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let card = add_review(&mut connection, word).unwrap()[0].id;
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "invalid-before".into(),
            card_id: card,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    connection.execute("UPDATE review_ratings SET before_state = '{\"phase\":\"review\",\"memory\":null,\"last_review_at\":null,\"due_at\":null}' WHERE operation = 'invalid-before'", []).unwrap();
    let before = lexique_storage::review_progress(&connection, card).unwrap();
    assert!(
        lexique_storage::undo_rating(&mut connection, "invalid-undo", "invalid-before").is_err()
    );
    assert_eq!(
        serde_json::to_value(before).unwrap(),
        serde_json::to_value(lexique_storage::review_progress(&connection, card).unwrap()).unwrap()
    );
}

#[test]
fn undo_survives_reopening_and_failed_commit_across_learning_days() {
    let path = std::env::temp_dir().join(format!(
        "lexique-undo-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let card;
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        let word = saved_word(&mut connection);
        card = add_review(&mut connection, word).unwrap()[0].id;
        lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
        lexique_storage::rate_card(
            &mut connection,
            &lexique_storage::RatingRequest {
                operation: "persist-rating".into(),
                card_id: card,
                expected_revision: 0,
                rating: Rating::Good,
                now: 1_700_000_000,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
    }
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        assert_eq!(
            lexique_storage::undo_target(&connection)
                .unwrap()
                .as_deref(),
            Some("persist-rating")
        );
        lexique_storage::review_queue(&mut connection, 1_700_086_400, "UTC").unwrap();
        connection.commit_hook(Some(|| true)).unwrap();
        assert!(
            lexique_storage::undo_rating(&mut connection, "persist-undo", "persist-rating")
                .is_err()
        );
        connection.commit_hook(None::<fn() -> bool>).unwrap();
        assert_eq!(
            lexique_storage::review_progress(&connection, card)
                .unwrap()
                .card
                .phase,
            lexique_core::scheduling::Phase::LearningLast
        );
        lexique_storage::undo_rating(&mut connection, "persist-undo", "persist-rating").unwrap();
        assert_eq!(
            lexique_storage::review_progress(&connection, card)
                .unwrap()
                .card
                .phase,
            lexique_core::scheduling::Phase::New
        );
    }
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        assert_eq!(lexique_storage::undo_target(&connection).unwrap(), None);
        lexique_storage::undo_rating(&mut connection, "persist-undo", "persist-rating").unwrap();
        assert!(
            lexique_storage::review_queue(&mut connection, 1_700_086_400, "UTC")
                .unwrap()
                .cards
                .iter()
                .any(|entry| entry.id == card)
        );
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn queue_preserves_order_and_retains_a_rated_cards_sibling() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let first = saved_word(&mut connection);
    let first_cards = add_review(&mut connection, first).unwrap();
    connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES ('second', '{}', '', 1, 1)", []).unwrap();
    let second = connection.last_insert_rowid();
    let second_cards = add_review(&mut connection, second).unwrap();
    let before = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    assert_eq!(
        before.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        vec![
            first_cards[0].id,
            first_cards[1].id,
            second_cards[0].id,
            second_cards[1].id
        ]
    );
    let repeated = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    assert_eq!(before.cards, repeated.cards);
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "queue-first".into(),
            card_id: first_cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let saved: String = connection
        .query_row(
            "SELECT queue_before FROM review_ratings WHERE operation = 'queue-first'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        snapshot["ordered_cards"],
        serde_json::json!(before.cards.iter().map(|card| card.id).collect::<Vec<_>>())
    );
    let after = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    assert_eq!(
        after.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        vec![first_cards[1].id, second_cards[0].id, second_cards[1].id]
    );
}

#[test]
fn queue_limits_admission_without_forgetting_original_order() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let cards = add_review(&mut connection, id).unwrap();
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.new_limit = 1;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let queue = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    assert_eq!(queue.cards.len(), 1);
    assert_eq!(queue.cards[0].id, cards[0].id);
    settings.new_limit = 2;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let expanded = lexique_storage::review_queue(&mut connection, 1_700_000_000, "UTC").unwrap();
    assert_eq!(
        expanded
            .cards
            .iter()
            .map(|card| card.id)
            .collect::<Vec<_>>(),
        vec![cards[0].id, cards[1].id]
    );
}

#[test]
fn queue_excludes_unavailable_audio_before_using_quota() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let cards = add_review(&mut connection, id).unwrap();
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.new_limit = 1;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let queue =
        lexique_storage::review_queue_filtered(&mut connection, 1_700_000_000, "UTC", |card| {
            Ok(card.kind != "recognition")
        })
        .unwrap();
    assert_eq!(queue.cards.len(), 1);
    assert_eq!(queue.cards[0].id, cards[1].id);
}

#[test]
fn mixed_queue_uses_admitted_counts_and_survives_reopening() {
    let path = std::env::temp_dir().join(format!(
        "lexique-queue-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let expected;
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        let id = saved_word(&mut connection);
        let cards = add_review(&mut connection, id).unwrap();
        lexique_storage::rate_card(
            &mut connection,
            &lexique_storage::RatingRequest {
                operation: "mixed-old".into(),
                card_id: cards[0].id,
                expected_revision: 0,
                rating: Rating::Easy,
                now: 1_700_000_000,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        for number in 0..3 {
            connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES (?1, '{}', '', 1, 1)", [format!("mixed-{number}")]).unwrap();
            let id = connection.last_insert_rowid();
            add_review(&mut connection, id).unwrap();
        }
        let settings = lexique_storage::ReviewSettings {
            retention_percent: 90,
            new_limit: 2,
            review_limit: 1,
            new_cards_ignore_review_limit: true,
        };
        lexique_storage::set_review_settings(&connection, &settings).unwrap();
        let queue = lexique_storage::review_queue(&mut connection, 1_702_592_000, "UTC").unwrap();
        expected = queue.cards.iter().map(|card| card.id).collect::<Vec<_>>();
        assert_eq!(expected.len(), 3);
        assert_eq!(expected[1], cards[0].id);
    }
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        let queue = lexique_storage::review_queue(&mut connection, 1_702_592_000, "UTC").unwrap();
        assert_eq!(
            queue.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
            expected
        );
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn minute_learning_takes_priority_and_daily_quota_resets() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let cards = add_review(&mut connection, id).unwrap();
    let settings = lexique_storage::ReviewSettings {
        retention_percent: 90,
        new_limit: 1,
        review_limit: 1,
        new_cards_ignore_review_limit: true,
    };
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "minute-first".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Again,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let waiting = lexique_storage::review_queue(&mut connection, 1_700_000_030, "UTC").unwrap();
    assert!(waiting.cards.is_empty());
    assert_eq!(waiting.reason.as_deref(), Some("due"));
    assert_eq!(waiting.available_at, Some(1_700_000_060));
    let due = lexique_storage::review_queue(&mut connection, 1_700_000_060, "UTC").unwrap();
    assert_eq!(due.cards[0].id, cards[0].id);
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "minute-repeat".into(),
            card_id: cards[0].id,
            expected_revision: 1,
            rating: Rating::Again,
            now: 1_700_000_060,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let exhausted = lexique_storage::review_queue(&mut connection, 1_700_000_120, "UTC").unwrap();
    assert_eq!(exhausted.cards[0].id, cards[0].id);
    let tomorrow = lexique_storage::review_queue(&mut connection, 1_700_086_400, "UTC").unwrap();
    assert_eq!(tomorrow.cards[0].id, cards[0].id);
    assert!(tomorrow.cards.iter().any(|card| card.id == cards[1].id));
}

#[test]
fn raising_review_limit_interleaves_newly_admitted_cards() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let old = add_review(&mut connection, id).unwrap();
    lexique_storage::rate_card(
        &mut connection,
        &lexique_storage::RatingRequest {
            operation: "expand-old".into(),
            card_id: old[0].id,
            expected_revision: 0,
            rating: Rating::Easy,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    let mut settings = lexique_storage::ReviewSettings {
        retention_percent: 90,
        new_limit: 2,
        review_limit: 0,
        new_cards_ignore_review_limit: true,
    };
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let before = lexique_storage::review_queue(&mut connection, 1_702_592_000, "UTC").unwrap();
    assert_eq!(before.cards.len(), 1);
    connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES ('expand-new', '{}', '', 1, 1)", []).unwrap();
    let id = connection.last_insert_rowid();
    add_review(&mut connection, id).unwrap();
    let before = lexique_storage::review_queue(&mut connection, 1_702_592_000, "UTC").unwrap();
    assert_eq!(before.cards.len(), 2);
    settings.review_limit = 1;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let after = lexique_storage::review_queue(&mut connection, 1_702_592_000, "UTC").unwrap();
    assert_eq!(
        after.cards.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![before.cards[0].id, old[0].id, before.cards[1].id]
    );
}

#[test]
fn review_settings_control_future_ratings_and_preserve_daily_usage() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let defaults = lexique_storage::review_settings(&connection).unwrap();
    assert_eq!(
        (
            defaults.retention_percent,
            defaults.new_limit,
            defaults.review_limit
        ),
        (90, 20, 50)
    );
    let id = saved_word(&mut connection);
    let cards = add_review(&mut connection, id).unwrap();
    let request = lexique_storage::RatingRequest {
        operation: "settings-first".into(),
        card_id: cards[0].id,
        expected_revision: 0,
        rating: Rating::Good,
        now: 1_700_000_000,
        timezone: "UTC".into(),
    };
    lexique_storage::rate_card(&mut connection, &request).unwrap();
    let settings = lexique_storage::ReviewSettings {
        retention_percent: 80,
        new_limit: 0,
        review_limit: 0,
        new_cards_ignore_review_limit: false,
    };
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    assert_eq!(
        lexique_storage::review_settings(&connection).unwrap(),
        settings
    );
    assert_eq!(
        lexique_storage::review_availability(&connection, cards[0].id, request.now + 600, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        None
    );
    let next = lexique_storage::RatingRequest {
        operation: "settings-next".into(),
        expected_revision: 1,
        now: request.now + 600,
        ..request
    };
    let scheduled = lexique_storage::rate_card(&mut connection, &next).unwrap();
    assert_eq!(scheduled["retention_percent"], 80);
    let raised = lexique_storage::ReviewSettings {
        review_limit: 1,
        ..settings
    };
    lexique_storage::set_review_settings(&connection, &raised).unwrap();
    let replayed = lexique_storage::rate_card(&mut connection, &next).unwrap();
    assert_eq!(replayed, scheduled);
    let invalid = lexique_storage::ReviewSettings {
        retention_percent: 69,
        ..raised
    };
    assert!(lexique_storage::set_review_settings(&connection, &invalid).is_err());
    assert_eq!(
        lexique_storage::review_settings(&connection).unwrap(),
        raised
    );
}

#[test]
fn rating_a_card_is_persistent_and_retry_is_idempotent() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let cards = add_review(&mut connection, id).unwrap();
    let request = lexique_storage::RatingRequest {
        operation: "rating-1".into(),
        card_id: cards[0].id,
        expected_revision: 0,
        rating: Rating::Good,
        now: 1_700_000_000,
        timezone: "UTC".into(),
    };
    let first = lexique_storage::rate_card(&mut connection, &request).unwrap();
    assert_eq!(first["card"]["due_at"], 1_700_000_600);
    let progress = lexique_storage::review_progress(&connection, cards[0].id).unwrap();
    assert_eq!(progress.revision, 1);
    assert_eq!(progress.card.due_at, Some(1_700_000_600));
    let retry = lexique_storage::rate_card(&mut connection, &request).unwrap();
    assert_eq!(
        serde_json::to_value(first).unwrap(),
        serde_json::to_value(retry).unwrap()
    );
    let delayed = lexique_storage::RatingRequest {
        now: request.now + 100,
        ..request
    };
    assert!(lexique_storage::rate_card(&mut connection, &delayed).is_ok());
    let stale = lexique_storage::RatingRequest {
        operation: "rating-2".into(),
        ..delayed
    };
    assert!(lexique_storage::rate_card(&mut connection, &stale).is_err());
}

#[test]
fn failed_rating_commit_can_be_retried_without_advancing_progress() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let card = add_review(&mut connection, id).unwrap().remove(0);
    let request = lexique_storage::RatingRequest {
        operation: "failed-rating".into(),
        card_id: card.id,
        expected_revision: 0,
        rating: Rating::Again,
        now: 1_700_000_000,
        timezone: "UTC".into(),
    };
    connection.commit_hook(Some(|| true)).unwrap();
    assert!(lexique_storage::rate_card(&mut connection, &request).is_err());
    connection.commit_hook(None::<fn() -> bool>).unwrap();
    let result = lexique_storage::rate_card(&mut connection, &request).unwrap();
    assert_eq!(result["card"]["due_at"], 1_700_000_060);
}

#[test]
fn rating_allows_the_other_new_card_on_the_same_learning_day() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let cards = add_review(&mut connection, id).unwrap();
    let first = lexique_storage::RatingRequest {
        operation: "first".into(),
        card_id: cards[0].id,
        expected_revision: 0,
        rating: Rating::Good,
        now: 1_700_000_000,
        timezone: "UTC".into(),
    };
    lexique_storage::rate_card(&mut connection, &first).unwrap();
    let availability =
        lexique_storage::review_availability(&connection, cards[1].id, first.now, "UTC").unwrap();
    assert_eq!(availability.reason, None);
    assert_eq!(availability.available_at, None);
    assert!(
        lexique_storage::review_queue(&mut connection, first.now, "UTC")
            .unwrap()
            .cards
            .iter()
            .any(|card| card.id == cards[1].id)
    );
    let sibling = lexique_storage::RatingRequest {
        operation: "sibling".into(),
        card_id: cards[1].id,
        ..first
    };
    assert!(lexique_storage::rate_card(&mut connection, &sibling).is_ok());
}

#[test]
fn sibling_remains_available_after_travel() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let cards = add_review(&mut connection, id).unwrap();
    let first = lexique_storage::RatingRequest {
        operation: "travel-first".into(),
        card_id: cards[0].id,
        expected_revision: 0,
        rating: Rating::Good,
        now: 1_700_000_000,
        timezone: "UTC".into(),
    };
    lexique_storage::rate_card(&mut connection, &first).unwrap();
    let second = lexique_storage::RatingRequest {
        operation: "travel-second".into(),
        card_id: cards[1].id,
        timezone: "Asia/Tokyo".into(),
        ..first
    };
    assert!(lexique_storage::rate_card(&mut connection, &second).is_ok());
}

#[test]
fn daily_new_limit_counts_each_card_and_rolls_over_added_cards() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let now = 1_700_000_000;
    for index in 0..10 {
        connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES (?1, '{}', '', 1, 1)", [format!("daily-{index}")]).unwrap();
        let word = connection.last_insert_rowid();
        let cards = add_review(&mut connection, word).unwrap();
        assert_eq!(cards.len(), 2);
        for card in cards {
            lexique_storage::rate_card(
                &mut connection,
                &lexique_storage::RatingRequest {
                    operation: format!("daily-{}", card.id),
                    card_id: card.id,
                    expected_revision: 0,
                    rating: Rating::Easy,
                    now,
                    timezone: "UTC".into(),
                },
            )
            .unwrap();
        }
    }
    connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES ('next-day', '{}', '', 1, 1)", []).unwrap();
    let later_id = connection.last_insert_rowid();
    let later = add_review(&mut connection, later_id).unwrap();
    let today = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert!(today.cards.is_empty());
    assert_eq!(today.reason.as_deref(), Some("quota"));
    let tomorrow = lexique_core::scheduling::next_learning_day_at(now, "UTC").unwrap();
    let queue = lexique_storage::review_queue(&mut connection, tomorrow, "UTC").unwrap();
    assert_eq!(
        queue.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        later.iter().map(|card| card.id).collect::<Vec<_>>()
    );
}

#[test]
fn new_card_limit_counts_successful_ratings_once_per_learning_day() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let mut last = None;
    for number in 0..21 {
        connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES (?1, '{}', '', 1, 1)", [format!("word-{number}")]).unwrap();
        let id = connection.last_insert_rowid();
        let card = add_review(&mut connection, id).unwrap().remove(0);
        let request = lexique_storage::RatingRequest {
            operation: format!("quota-{number}"),
            card_id: card.id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        };
        if number < 20 {
            assert!(lexique_storage::rate_card(&mut connection, &request).is_ok());
            assert!(lexique_storage::rate_card(&mut connection, &request).is_ok());
        } else {
            last = Some(request);
        }
    }
    let request = last.unwrap();
    assert!(lexique_storage::rate_card(&mut connection, &request).is_err());
    let tomorrow = lexique_storage::RatingRequest {
        now: request.now + 86_400,
        ..request
    };
    assert!(lexique_storage::rate_card(&mut connection, &tomorrow).is_ok());
}

#[test]
fn anki_intraday_learning_does_not_consume_review_limit() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    let card = add_review(&mut connection, id).unwrap().remove(0);
    for revision in 0..52 {
        let request = lexique_storage::RatingRequest {
            operation: format!("repeat-{revision}"),
            card_id: card.id,
            expected_revision: revision,
            rating: Rating::Again,
            now: 1_700_000_000 + revision * 60,
            timezone: "UTC".into(),
        };
        assert!(lexique_storage::rate_card(&mut connection, &request).is_ok());
    }
}

#[test]
fn anki_review_limit_blocks_new_cards_by_default() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.review_limit = 0;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let now = 1_700_000_000;
    let queue = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert!(queue.cards.is_empty());
    assert_eq!(queue.reason.as_deref(), Some("quota"));
    assert_eq!(
        lexique_storage::review_availability(&connection, cards[0].id, now, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        Some("quota")
    );
}

#[test]
fn anki_interday_cards_precede_reviews_and_undo_restores_quota() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES ('backlog', '{}', '', 1, 1)", []).unwrap();
    let other = connection.last_insert_rowid();
    let new = add_review(&mut connection, other).unwrap();
    let now = 1_700_000_000;
    for (card, phase) in [(cards[0].id, "review"), (cards[1].id, "learning_first")] {
        let state = serde_json::json!({"phase": phase, "memory": {"stability": 1.0, "difficulty": 5.0}, "last_review_at": now - 86_400, "due_at": now - 60});
        connection
            .execute(
                "INSERT INTO review_progress (card_id, revision, state) VALUES (?1, 1, ?2)",
                rusqlite::params![card, state.to_string()],
            )
            .unwrap();
    }
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.new_limit = 2;
    settings.review_limit = 1;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let queue = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert_eq!(
        queue.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        vec![cards[1].id]
    );
    let request = lexique_storage::RatingRequest {
        operation: "interday-first".into(),
        card_id: cards[1].id,
        expected_revision: 1,
        rating: Rating::Again,
        now,
        timezone: "UTC".into(),
    };
    lexique_storage::rate_card(&mut connection, &request).unwrap();
    let next = lexique_storage::review_queue(&mut connection, now + 60, "UTC").unwrap();
    assert_eq!(
        next.cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        vec![cards[1].id]
    );
    assert_eq!(
        lexique_storage::review_availability(&connection, cards[0].id, now + 60, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        Some("quota")
    );
    lexique_storage::undo_rating(&mut connection, "interday-undo", "interday-first").unwrap();
    let restored = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert_eq!(restored.cards[0].id, cards[1].id);
    settings.new_cards_ignore_review_limit = true;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let independent = lexique_storage::review_queue(&mut connection, now, "UTC").unwrap();
    assert_eq!(independent.cards.len(), 3);
    assert!(independent.cards.iter().any(|card| card.id == new[0].id));
    assert!(independent.cards.iter().any(|card| card.id == new[1].id));
}

#[test]
fn anki_new_card_consumes_review_capacity_only_when_enabled() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let word = saved_word(&mut connection);
    let cards = add_review(&mut connection, word).unwrap();
    let mut settings = lexique_storage::review_settings(&connection).unwrap();
    settings.review_limit = 1;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    let now = 1_700_000_000;
    assert_eq!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .len(),
        1
    );
    let request = lexique_storage::RatingRequest {
        operation: "new-capacity".into(),
        card_id: cards[0].id,
        expected_revision: 0,
        rating: Rating::Good,
        now,
        timezone: "UTC".into(),
    };
    lexique_storage::rate_card(&mut connection, &request).unwrap();
    assert_eq!(
        lexique_storage::review_availability(&connection, cards[1].id, now, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        Some("quota")
    );
    settings.new_cards_ignore_review_limit = true;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    assert_eq!(
        lexique_storage::review_settings(&connection).unwrap(),
        settings
    );
    assert!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .iter()
            .any(|card| card.id == cards[1].id)
    );
    lexique_storage::undo_rating(&mut connection, "new-capacity-undo", "new-capacity").unwrap();
    settings.new_cards_ignore_review_limit = false;
    lexique_storage::set_review_settings(&connection, &settings).unwrap();
    assert_eq!(
        lexique_storage::review_queue(&mut connection, now, "UTC")
            .unwrap()
            .cards
            .len(),
        1
    );
}

#[test]
fn anki_limit_settings_are_atomic_and_survive_reopening() {
    let path = std::env::temp_dir().join(format!(
        "lexique-limits-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let connection = Connection::open(&path).unwrap();
    initialize(&connection).unwrap();
    let original = lexique_storage::review_settings(&connection).unwrap();
    let mut changed = lexique_storage::ReviewSettings {
        new_limit: 3,
        review_limit: 4,
        new_cards_ignore_review_limit: true,
        ..original
    };
    connection.commit_hook(Some(|| true)).unwrap();
    assert!(lexique_storage::set_review_settings(&connection, &changed).is_err());
    connection.commit_hook(None::<fn() -> bool>).unwrap();
    assert!(
        !lexique_storage::review_settings(&connection)
            .unwrap()
            .new_cards_ignore_review_limit
    );
    assert_eq!(
        lexique_storage::review_settings(&connection)
            .unwrap()
            .new_limit,
        20
    );
    lexique_storage::set_review_settings(&connection, &changed).unwrap();
    drop(connection);
    let connection = Connection::open(&path).unwrap();
    initialize(&connection).unwrap();
    assert_eq!(
        lexique_storage::review_settings(&connection).unwrap(),
        changed
    );
    changed.new_limit = 5;
    lexique_storage::set_review_settings(&connection, &changed).unwrap();
    drop(connection);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn adding_a_saved_word_creates_two_cards_once_without_changing_the_record() {
    let mut source = Connection::open_in_memory().unwrap();
    initialize(&source).unwrap();
    let source_id = saved_word(&mut source);
    let source_record = lexique_storage::get(&source, source_id).unwrap();
    let snapshot = Snapshot {
        reference: source_record.reference.unwrap(),
        digest: source_record.digest,
    };
    let mut connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch(include_str!("../migrations/0001_initial.sql"))
        .unwrap();
    connection
        .execute_batch(include_str!("../migrations/0002_vocabulary.sql"))
        .unwrap();
    connection.execute("INSERT INTO vocabulary (headword, snapshot, notes, created_at, updated_at) VALUES (?1, ?2, ?3, 1, 1)", rusqlite::params!["école", serde_json::to_string(&snapshot).unwrap(), "my notes"]).unwrap();
    let id = connection.last_insert_rowid();
    assert_eq!(
        initialize(&connection).unwrap(),
        lexique_core::DATABASE_SCHEMA_VERSION
    );
    let original = lexique_storage::get(&connection, id).unwrap();
    assert_eq!(original.notes, "my notes");
    assert_eq!(original.example_fr, "");
    assert!(review_cards(&connection, id).unwrap().is_empty());
    let first = add_review(&mut connection, id).unwrap();
    assert_eq!(first.len(), 2);
    assert_eq!(
        first
            .iter()
            .map(|card| card.kind.as_str())
            .collect::<Vec<_>>(),
        ["recognition", "listening"]
    );
    let retry = add_review(&mut connection, id).unwrap();
    assert_eq!(first, retry);
    assert_eq!(
        serde_json::to_value(lexique_storage::get(&connection, id).unwrap()).unwrap(),
        serde_json::to_value(original).unwrap()
    );
}

#[test]
fn adding_an_unknown_word_fails_without_creating_cards() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    assert!(add_review(&mut connection, 123).is_err());
    assert!(review_cards(&connection, 123).unwrap().is_empty());
}

#[test]
fn failed_commit_leaves_no_cards_and_retry_creates_both() {
    let mut connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let id = saved_word(&mut connection);
    connection.commit_hook(Some(|| true)).unwrap();
    assert!(add_review(&mut connection, id).is_err());
    connection.commit_hook(None::<fn() -> bool>).unwrap();
    assert!(review_cards(&connection, id).unwrap().is_empty());
    assert_eq!(add_review(&mut connection, id).unwrap().len(), 2);
}

#[test]
fn cards_keep_their_identity_after_reopening_the_database() {
    let path = std::env::temp_dir().join(format!(
        "lexique-review-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let cards;
    let id;
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        id = saved_word(&mut connection);
        cards = add_review(&mut connection, id).unwrap();
        let request = lexique_storage::RatingRequest {
            operation: "reopen-rating".into(),
            card_id: cards[0].id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        };
        lexique_storage::rate_card(&mut connection, &request).unwrap();
    }
    {
        let mut connection = Connection::open(&path).unwrap();
        initialize(&connection).unwrap();
        assert_eq!(review_cards(&connection, id).unwrap(), cards);
        assert_eq!(add_review(&mut connection, id).unwrap(), cards);
        let progress = lexique_storage::review_progress(&connection, cards[0].id).unwrap();
        assert_eq!(progress.revision, 1);
        assert_eq!(progress.card.due_at, Some(1_700_000_600));
        let sibling = lexique_storage::RatingRequest {
            operation: "reopen-sibling".into(),
            card_id: cards[1].id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_700_000_000,
            timezone: "UTC".into(),
        };
        assert!(lexique_storage::rate_card(&mut connection, &sibling).is_ok());
    }
    std::fs::remove_file(path).unwrap();
}
