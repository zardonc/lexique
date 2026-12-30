use lexique_storage::*;
use rusqlite::Connection;

#[path = "fixtures/database.rs"]
mod fixture_database;

#[test]
fn initialized_database_has_durable_sync_schema() {
    let db = Connection::open_in_memory().unwrap();
    assert_eq!(
        initialize(&db).unwrap(),
        lexique_core::DATABASE_SCHEMA_VERSION
    );
    assert_eq!(
        db.pragma_query_value(None, "foreign_keys", |r| r.get::<_, i32>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.pragma_query_value(None, "busy_timeout", |r| r.get::<_, i32>(0))
            .unwrap(),
        5000
    );
    assert_eq!(
        db.pragma_query_value(None, "synchronous", |r| r.get::<_, i32>(0))
            .unwrap(),
        2
    );
    let replica: String = db
        .query_row("SELECT replica_id FROM sync_state", [], |r| r.get(0))
        .unwrap();
    assert_eq!(replica.len(), 32);
}

fn grammar_request(operation: &str) -> GrammarSaveRequest {
    GrammarSaveRequest {
        operation: operation.into(),
        id: None,
        revision: None,
        title: "Passé composé".into(),
        body: "Une règle".into(),
        category_ids: vec![],
    }
}

#[test]
fn category_lifecycle_and_membership_are_synced_without_deleting_notes() {
    let db = fixture_database::open();
    initialize(&db).unwrap();
    let category = create_category(&db, "Temps").unwrap();
    let mut request = grammar_request("category-note");
    request.category_ids.push(category.id);
    let saved = save_grammar(&db, &request, 100).unwrap().record;
    rename_category(&db, category.id, "Temps verbaux").unwrap();
    delete_category(&db, category.id).unwrap();
    assert!(get_grammar(&db, saved.id).unwrap().category_ids.is_empty());
    let pending = sync_outbox(&db).unwrap();
    assert_eq!(pending.len(), 5);
    assert!(matches!(
        pending[0].operation,
        lexique_sync::Operation::CategoryCreate(_)
    ));
    assert!(matches!(
        pending[2].operation,
        lexique_sync::Operation::CategorySetMembership(_)
    ));
    assert_eq!(pending[1].tx_group_id, pending[2].tx_group_id);
    assert!(matches!(
        pending[3].operation,
        lexique_sync::Operation::CategoryRename(_)
    ));
    assert!(matches!(
        pending[4].operation,
        lexique_sync::Operation::CategoryDelete(_)
    ));
    let tombstones: i64 = db
        .query_row("SELECT count(*) FROM sync_tombstones", [], |r| r.get(0))
        .unwrap();
    assert_eq!(tombstones, 1);
}

#[test]
fn grammar_card_rating_undo_and_delete_keep_wire_history_and_quota() {
    use lexique_sync::Operation;
    let mut db = fixture_database::open();
    initialize(&db).unwrap();
    let saved = save_grammar(&db, &grammar_request("review-note"), 100)
        .unwrap()
        .record;
    let saved = save_grammar_card(
        &db,
        &GrammarCardRequest {
            operation: "qa-one".into(),
            id: saved.id,
            revision: saved.revision,
            question: "Question ?".into(),
            answer: "Réponse".into(),
        },
        101,
    )
    .unwrap()
    .record;
    let card = saved.card.as_ref().unwrap().id;
    let request = RatingRequest {
        operation: "rating-one".into(),
        card_id: card,
        expected_revision: 0,
        rating: Rating::Good,
        now: 1_800_000_100,
        timezone: "Europe/Paris".into(),
    };
    rate_card(&mut db, &request).unwrap();
    undo_rating(&mut db, "undo-one", "rating-one").unwrap();
    rate_card(
        &mut db,
        &RatingRequest {
            operation: "rating-two".into(),
            expected_revision: 2,
            ..request
        },
    )
    .unwrap();
    delete_grammar(&db, saved.id, saved.revision).unwrap();
    let pending = sync_outbox(&db).unwrap();
    assert!(
        pending
            .iter()
            .any(|op| matches!(op.operation, Operation::CardEnsure(_)))
    );
    let ratings: Vec<_> = pending
        .iter()
        .filter(|op| matches!(op.operation, Operation::CardRate(_)))
        .collect();
    assert_eq!(ratings.len(), 2);
    let undo = pending
        .iter()
        .find(|op| matches!(op.operation, Operation::CardUndo(_)))
        .unwrap();
    assert!(
        matches!(&undo.operation,Operation::CardUndo(value) if value.rating_op_id==ratings[0].op_id)
    );
    let deletion = pending.last().unwrap();
    assert!(
        matches!(&deletion.operation,Operation::GrammarDelete(value) if value.retained_review_usage.len()==1 && value.retained_review_usage[0].new_cards.0==1 && value.deleted_grammar_operations.len()==2)
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM sync_tombstones", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn scheduling_settings_are_atomic_field_operations_and_local_preferences_stay_local() {
    let db = fixture_database::open();
    initialize(&db).unwrap();
    let settings = ReviewSettings {
        retention_percent: 91,
        new_limit: 25,
        review_limit: 250,
        new_cards_ignore_review_limit: true,
    };
    set_review_settings(&db, &settings).unwrap();
    set_auto_enroll(&db, true).unwrap();
    let pending = sync_outbox(&db).unwrap();
    assert_eq!(pending.len(), 5);
    assert!(pending.iter().all(|r| matches!(
        r.operation,
        lexique_sync::Operation::SettingsSetScheduling(_)
    ) && r.entity.is_none()));
    assert!(
        pending[..4]
            .iter()
            .all(|r| r.tx_group_id == pending[0].tx_group_id)
    );
    set_sort_preference(&db, "headword-asc").unwrap();
    set_grammar_sort_preference(&db, "headword-desc").unwrap();
    set_review_scope(&db, &ReviewScope::All {}).unwrap();
    set_interface_preferences(
        &db,
        &InterfacePreferences {
            locale: InterfaceLocale::En,
            theme: InterfaceTheme::GrayEink,
        },
    )
    .unwrap();
    assert_eq!(sync_outbox(&db).unwrap(), pending);
    set_review_settings(&db, &settings).unwrap();
    set_auto_enroll(&db, true).unwrap();
    assert_eq!(sync_outbox(&db).unwrap(), pending);
}

#[test]
fn failed_outbox_insert_rolls_back_business_identity_and_sequence() {
    let db = fixture_database::open();
    initialize(&db).unwrap();
    db.execute_batch("CREATE TRIGGER reject_sync BEFORE INSERT ON sync_outbox BEGIN SELECT RAISE(ABORT,'injected outbox failure'); END;").unwrap();
    assert!(save_grammar(&db, &grammar_request("atomic-save"), 100).is_err());
    assert!(list_grammar(&db, "", "created-asc").unwrap().is_empty());
    assert!(sync_outbox(&db).unwrap().is_empty());
    assert_eq!(sync_state(&db).unwrap().next_seq, 1);
    assert_eq!(
        db.query_row("SELECT count(*) FROM sync_entity_identities", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("DROP TRIGGER reject_sync").unwrap();
    save_grammar(&db, &grammar_request("atomic-save"), 100).unwrap();
    assert_eq!(sync_outbox(&db).unwrap()[0].seq.0, 1);
}

#[test]
fn checkpoint_exports_consistent_frontier_and_staging_preserves_live_new_writes() {
    let mut live = fixture_database::open();
    initialize(&live).unwrap();
    save_grammar(&live, &grammar_request("checkpoint-note"), 100).unwrap();
    let records = export_sync_checkpoint(&mut live, "cccccccccccccccccccccccccccccccc").unwrap();
    let lexique_sync::SnapshotRecord::Header(header) = &records[0] else {
        panic!("missing header")
    };
    assert_eq!(
        header.covered_frontier[&sync_state(&live).unwrap().replica_id].0,
        1
    );
    let staged = stage_sync_checkpoint(&verified_checkpoint(&records)).unwrap();
    save_grammar(&live, &grammar_request("concurrent-local-note"), 101).unwrap();
    let pending = sync_outbox(&live).unwrap();
    assert!(matches!(
        activate_sync_checkpoint(&mut live, staged).unwrap(),
        CheckpointActivation::ReconciliationRequired { .. }
    ));
    assert_eq!(sync_outbox(&live).unwrap(), pending);
    assert_eq!(list_grammar(&live, "", "created-asc").unwrap().len(), 2);
}

#[test]
fn staged_checkpoint_installs_complete_learning_without_outbox_or_device_preferences() {
    let mut source = fixture_database::open();
    initialize(&source).unwrap();
    let category = create_category(&source, "Temps").unwrap();
    let mut request = grammar_request("import-note");
    request.category_ids.push(category.id);
    let saved = save_grammar(&source, &request, 100).unwrap().record;
    let saved = save_grammar_card(
        &source,
        &GrammarCardRequest {
            operation: "import-qa".into(),
            id: saved.id,
            revision: saved.revision,
            question: "Question ?".into(),
            answer: "Réponse".into(),
        },
        101,
    )
    .unwrap()
    .record;
    rate_card(
        &mut source,
        &RatingRequest {
            operation: "import-rating".into(),
            card_id: saved.card.as_ref().unwrap().id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_100,
            timezone: "Europe/Paris".into(),
        },
    )
    .unwrap();
    undo_rating(&mut source, "import-undo", "import-rating").unwrap();
    set_review_settings(
        &source,
        &ReviewSettings {
            retention_percent: 92,
            new_limit: 15,
            review_limit: 150,
            new_cards_ignore_review_limit: true,
        },
    )
    .unwrap();
    let records = export_sync_checkpoint(&mut source, "cccccccccccccccccccccccccccccccc").unwrap();
    let staged = stage_sync_checkpoint(&verified_checkpoint(&records)).unwrap();
    assert_eq!(
        list_grammar(staged.connection(), "", "created-asc")
            .unwrap()
            .len(),
        1
    );
    let mut destination = fixture_database::open();
    initialize(&destination).unwrap();
    let device = InterfacePreferences {
        locale: InterfaceLocale::En,
        theme: InterfaceTheme::GrayEink,
    };
    set_interface_preferences(&destination, &device).unwrap();
    assert!(matches!(
        activate_sync_checkpoint(&mut destination, staged).unwrap(),
        CheckpointActivation::Installed
    ));
    assert_eq!(
        serde_json::to_value(interface_preferences(&destination).unwrap()).unwrap(),
        serde_json::to_value(device).unwrap()
    );
    assert!(sync_outbox(&destination).unwrap().is_empty());
    let restored =
        export_sync_checkpoint(&mut destination, "dddddddddddddddddddddddddddddddd").unwrap();
    assert_eq!(&restored[1..], &records[1..]);
    assert_eq!(
        review_progress(
            &destination,
            list_grammar(&destination, "", "created-asc").unwrap()[0]
                .card
                .as_ref()
                .unwrap()
                .id
        )
        .unwrap()
        .revision,
        2
    );
}

#[test]
fn checkpoint_import_preserves_none_quota_in_wire_history() {
    let mut source = fixture_database::open();
    initialize(&source).unwrap();
    let saved = save_grammar(&source, &grammar_request("none-quota-note"), 100)
        .unwrap()
        .record;
    let saved = save_grammar_card(
        &source,
        &GrammarCardRequest {
            operation: "none-quota-card".into(),
            id: saved.id,
            revision: saved.revision,
            question: "Question ?".into(),
            answer: "Réponse".into(),
        },
        101,
    )
    .unwrap()
    .record;
    rate_card(
        &mut source,
        &RatingRequest {
            operation: "none-quota-rating".into(),
            card_id: saved.card.unwrap().id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_100,
            timezone: "Europe/Paris".into(),
        },
    )
    .unwrap();
    let mut records =
        export_sync_checkpoint(&mut source, "cccccccccccccccccccccccccccccccc").unwrap();
    let rating = records
        .iter_mut()
        .find_map(|record| match record {
            lexique_sync::SnapshotRecord::Rating(row) => Some(row),
            _ => None,
        })
        .unwrap();
    rating.rating.quota = lexique_sync::Quota::None;
    let staged = stage_sync_checkpoint(&verified_checkpoint(&records)).unwrap();
    assert_eq!(
        staged
            .connection()
            .query_row("SELECT quota FROM review_ratings", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        "review"
    );
    let mut destination = fixture_database::open();
    initialize(&destination).unwrap();
    assert!(matches!(
        activate_sync_checkpoint(&mut destination, staged).unwrap(),
        CheckpointActivation::Installed
    ));
    let restored =
        export_sync_checkpoint(&mut destination, "dddddddddddddddddddddddddddddddd").unwrap();
    assert_eq!(&restored[1..], &records[1..]);
}

#[test]
fn portable_v5_restore_allocates_a_new_replica_and_complete_entity_mappings() {
    let mut source = fixture_database::open();
    initialize(&source).unwrap();
    let saved = save_grammar(&source, &grammar_request("backup-note"), 100)
        .unwrap()
        .record;
    let saved = save_grammar_card(
        &source,
        &GrammarCardRequest {
            operation: "backup-qa".into(),
            id: saved.id,
            revision: saved.revision,
            question: "Question ?".into(),
            answer: "Réponse".into(),
        },
        101,
    )
    .unwrap()
    .record;
    let snapshot = export_learning_snapshot(&mut source, 1_800_000_100).unwrap();
    let mut destination = fixture_database::open();
    initialize(&destination).unwrap();
    let before = sync_state(&destination).unwrap();
    import_learning_snapshot(&mut destination, &snapshot, 1_800_000_100).unwrap();
    let after = sync_state(&destination).unwrap();
    assert_ne!(after.replica_id, before.replica_id);
    assert_ne!(after.replica_id, sync_state(&source).unwrap().replica_id);
    assert_eq!(after.next_seq, 1);
    assert!(sync_outbox(&destination).unwrap().is_empty());
    assert_eq!(
        sync_identity(&destination, lexique_sync::EntityKind::Grammar, saved.id)
            .unwrap()
            .sync_id,
        sync_identity(&source, lexique_sync::EntityKind::Grammar, saved.id)
            .unwrap()
            .sync_id
    );
    sync_identity(
        &destination,
        lexique_sync::EntityKind::Card,
        saved.card.as_ref().unwrap().id,
    )
    .unwrap();
    export_sync_checkpoint(&mut destination, "cccccccccccccccccccccccccccccccc").unwrap();
}

#[test]
fn malformed_checkpoint_relations_fail_in_staging_and_do_not_touch_local_state() {
    use lexique_sync::{Membership, RecordKind, SnapshotRecord};
    let mut live = fixture_database::open();
    initialize(&live).unwrap();
    save_grammar(&live, &grammar_request("untouched-note"), 100).unwrap();
    let pending = sync_outbox(&live).unwrap();
    let mut records =
        export_sync_checkpoint(&mut live, "cccccccccccccccccccccccccccccccc").unwrap();
    records.push(SnapshotRecord::Membership(Membership {
        record_kind: RecordKind::Grammar,
        record_sync_id: pending[0].entity.as_ref().unwrap().sync_id.clone(),
        category_sync_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        present: true,
    }));
    assert!(stage_sync_checkpoint(&verified_checkpoint(&records)).is_err());
    assert_eq!(sync_outbox(&live).unwrap(), pending);
    assert_eq!(list_grammar(&live, "", "created-asc").unwrap().len(), 1);
}

#[test]
fn outbox_failures_roll_back_compound_card_category_pause_and_settings_writes() {
    let mut db = fixture_database::open();
    initialize(&db).unwrap();
    let category = create_category(&db, "Temps").unwrap();
    let saved = save_grammar(&db, &grammar_request("failure-note"), 100)
        .unwrap()
        .record;
    let before =
        serde_json::to_value(export_learning_snapshot(&mut db, 1_800_000_100).unwrap()).unwrap();
    let pending = sync_outbox(&db).unwrap();
    db.execute_batch("CREATE TRIGGER reject_sync BEFORE INSERT ON sync_outbox BEGIN SELECT RAISE(ABORT,'injected outbox failure'); END").unwrap();
    assert!(
        save_grammar_card(
            &db,
            &GrammarCardRequest {
                operation: "failure-qa".into(),
                id: saved.id,
                revision: saved.revision,
                question: "Question ?".into(),
                answer: "Réponse".into()
            },
            101
        )
        .is_err()
    );
    assert!(delete_grammar(&db, saved.id, saved.revision).is_err());
    assert!(delete_category(&db, category.id).is_err());
    assert!(rename_category(&db, category.id, "Autre").is_err());
    assert!(set_auto_enroll(&db, true).is_err());
    assert!(
        set_review_settings(
            &db,
            &ReviewSettings {
                retention_percent: 91,
                new_limit: 25,
                review_limit: 250,
                new_cards_ignore_review_limit: true
            }
        )
        .is_err()
    );
    let results = bulk_classify(
        &db,
        &CategoryBulkRequest {
            record_kind: "grammar".into(),
            ids: vec![saved.id],
            category_id: category.id,
            action: "add".into(),
        },
    )
    .unwrap();
    assert_eq!(results[0].status, "failed");
    assert_eq!(
        serde_json::to_value(export_learning_snapshot(&mut db, 1_800_000_100).unwrap()).unwrap(),
        before
    );
    assert_eq!(sync_outbox(&db).unwrap(), pending);
    assert_eq!(sync_state(&db).unwrap().next_seq, 3);
}

#[test]
fn vocabulary_save_examples_auto_enroll_and_pause_share_the_required_outbox() {
    let mut db = fixture_database::open();
    initialize(&db).unwrap();
    set_auto_enroll(&db, true).unwrap();
    let request = SaveRequest {
        operation: "word-one".into(),
        headword: "école".into(),
        notes: "Une note".into(),
        example_fr: "L’école".into(),
        example_zh: "学校".into(),
        example_source: None,
        example_sense: Some(0),
        more_examples: vec![],
        id: None,
        revision: None,
        category_ids: vec![],
    };
    let saved = save(
        &mut db,
        &request,
        Some(Snapshot {
            reference: Reference {
                dictionary_id: None,
                dictionary: "Synthetic".into(),
                lookup_key: "école".into(),
                version: "1".into(),
                attribution: Some("Fixture".into()),
                license: Some("MIT".into()),
                source_url: None,
                license_url: None,
                sha256: "a".repeat(64),
            },
            digest: vec![DigestEntry {
                pronunciations: vec![],
                grammar: vec![],
                translation: Some("school".into()),
                core: None,
            }],
        }),
    )
    .unwrap()
    .record;
    let pending = sync_outbox(&db).unwrap();
    assert_eq!(pending.len(), 4);
    assert!(matches!(
        pending[1].operation,
        lexique_sync::Operation::VocabUpsert(_)
    ));
    assert!(pending[2..].iter().all(|r| matches!(
        r.operation,
        lexique_sync::Operation::CardEnsure(_)
    ) && r.tx_group_id == pending[1].tx_group_id));
    set_review_paused(&mut db, saved.id, true).unwrap();
    let edit = SaveRequest {
        operation: "word-edit".into(),
        id: Some(saved.id),
        revision: Some(saved.revision),
        notes: "Edited".into(),
        ..request
    };
    save(&mut db, &edit, None).unwrap();
    assert_eq!(sync_outbox(&db).unwrap().len(), 6);
    let checkpoint = export_sync_checkpoint(&mut db, "cccccccccccccccccccccccccccccccc").unwrap();
    let staged = stage_sync_checkpoint(&verified_checkpoint(&checkpoint)).unwrap();
    let word = find(staged.connection(), "e\u{301}cole").unwrap().unwrap();
    assert_eq!(word.notes, "Edited");
    assert_eq!(word.example_fr, "L’école");
    assert!(review_paused(staged.connection(), word.id).unwrap());
}

#[test]
fn rating_and_undo_operation_names_keep_their_existing_independent_namespaces() {
    let mut db = fixture_database::open();
    initialize(&db).unwrap();
    let saved = save_grammar(&db, &grammar_request("namespace-note"), 100)
        .unwrap()
        .record;
    let saved = save_grammar_card(
        &db,
        &GrammarCardRequest {
            operation: "namespace-qa".into(),
            id: saved.id,
            revision: saved.revision,
            question: "Question ?".into(),
            answer: "Réponse".into(),
        },
        101,
    )
    .unwrap()
    .record;
    rate_card(
        &mut db,
        &RatingRequest {
            operation: "same-id".into(),
            card_id: saved.card.as_ref().unwrap().id,
            expected_revision: 0,
            rating: Rating::Good,
            now: 1_800_000_100,
            timezone: "UTC".into(),
        },
    )
    .unwrap();
    undo_rating(&mut db, "same-id", "same-id").unwrap();
    let pending = sync_outbox(&db).unwrap();
    assert_eq!(pending.len(), 6);
    assert!(matches!(
        pending[4].operation,
        lexique_sync::Operation::CardRate(_)
    ));
    assert!(matches!(
        pending[5].operation,
        lexique_sync::Operation::CardUndo(_)
    ));
    assert_ne!(pending[4].op_id, pending[5].op_id);
}

fn verified_checkpoint(
    records: &[lexique_sync::SnapshotRecord],
) -> lexique_sync::VerifiedCheckpoint {
    use lexique_sync::*;
    let SnapshotRecord::Header(header) = &records[0] else {
        panic!("missing header")
    };
    let bytes = encode_jsonl(records, ObjectRole::Snapshot).unwrap();
    let object = ObjectDescriptor {
        role: ObjectRole::Snapshot,
        path: format!("snapshots/{}.jsonl", header.checkpoint_id),
        sha256: sha256(&bytes),
        bytes: bytes.len() as u32,
        record_count: records.len() as u32,
        start_seq: None,
        end_seq: None,
    };
    let manifest = CommitManifest {
        protocol_version: 1,
        dataset_id: header.metadata.dataset_id.clone(),
        epoch: 1,
        commit_id: header.checkpoint_id.clone(),
        commit_type: CommitType::Checkpoint,
        replica_id: header.metadata.created_by_replica.clone(),
        created_at: header.metadata.created_at.clone(),
        parent_commit_ids: vec![],
        covered_frontier: header.covered_frontier.clone(),
        objects: vec![object],
        superseded_by: None,
    };
    verify_checkpoint(&manifest, &[&bytes]).unwrap()
}

#[test]
fn checkpoint_staging_rejects_invalid_conflict_content_without_touching_live_data() {
    use lexique_sync::*;
    let mut live = fixture_database::open();
    initialize(&live).unwrap();
    save_grammar(&live, &grammar_request("conflict-content"), 100).unwrap();
    let mut records =
        export_sync_checkpoint(&mut live, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    let row = records
        .iter()
        .find_map(|r| {
            if let SnapshotRecord::Grammar(r) = r {
                Some(r.clone())
            } else {
                None
            }
        })
        .unwrap();
    let mut content = row.content.clone();
    content.title.clear();
    records.push(SnapshotRecord::Conflict(SnapshotConflict {
        conflict_id: "invalid-content".into(),
        conflict_kind: ConflictKind::NoteContent,
        entity: row.entity,
        base: None,
        branch_a: ConflictBranch {
            op_ids: vec!["branch-a".into()],
            value: ConflictValue::Grammar(content),
        },
        branch_b: ConflictBranch {
            op_ids: vec!["branch-b".into()],
            value: ConflictValue::Grammar(row.content),
        },
    }));
    let before = export_learning_snapshot(&mut live, 101).unwrap();
    assert!(stage_sync_checkpoint(&verified_checkpoint(&records)).is_err());
    assert_eq!(
        serde_json::to_value(export_learning_snapshot(&mut live, 101).unwrap()).unwrap(),
        serde_json::to_value(before).unwrap()
    );
}

#[test]
fn grammar_save_commits_one_durable_operation_and_retry_emits_nothing() {
    let db = fixture_database::open();
    initialize(&db).unwrap();
    let request = GrammarSaveRequest {
        operation: "save-one".into(),
        id: None,
        revision: None,
        title: "Passé composé".into(),
        body: "Une règle".into(),
        category_ids: vec![],
    };
    let saved = save_grammar(&db, &request, 100).unwrap().record;
    let pending = sync_outbox(&db).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].seq.0, 1);
    assert!(
        matches!(&pending[0].operation, lexique_sync::Operation::GrammarUpsert(content) if content.body == "Une règle")
    );
    let exchange: String = db
        .query_row(
            "SELECT exchange_id FROM grammar_exchange_identities WHERE record_id=?1",
            [saved.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pending[0].entity.as_ref().unwrap().sync_id, exchange);
    assert_eq!(save_grammar(&db, &request, 101).unwrap().record, saved);
    assert_eq!(sync_outbox(&db).unwrap(), pending);
}

#[test]
fn replacement_preserves_native_binding_and_reserved_retry_ids_before_next_network_await() {
    let mut live = fixture_database::open();
    initialize(&live).unwrap();
    live.execute("UPDATE sync_state SET installation_id='installation',remote_root_id='selected-folder',remote_root_name='Selected'", []).unwrap();
    live.execute("INSERT INTO sync_upload_sessions VALUES('google_drive','selected-folder','commits/reserved.json',json_object('file_id','reserved-provider-id'))", []).unwrap();
    live.execute("INSERT INTO sync_cycle_history(started_at,finished_at,status,applied,published,pending) VALUES('start','end','offline',0,0,1)", []).unwrap();
    let mut remote = fixture_database::open();
    initialize(&remote).unwrap();
    let records = export_sync_checkpoint(&mut remote, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    replace_sync_checkpoint(
        &mut live,
        stage_sync_checkpoint(&verified_checkpoint(&records)).unwrap(),
        |_| Ok(()),
    )
    .unwrap();
    let binding: (String, String, String) = live
        .query_row(
            "SELECT installation_id,remote_root_id,remote_root_name FROM sync_state",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        binding,
        (
            "installation".into(),
            "selected-folder".into(),
            "Selected".into()
        )
    );
    assert_eq!(
        live.query_row(
            "SELECT json_extract(remote_handle_json,'$.file_id') FROM sync_upload_sessions",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "reserved-provider-id"
    );
    assert_eq!(
        live.query_row("SELECT count(*) FROM sync_cycle_history", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}
