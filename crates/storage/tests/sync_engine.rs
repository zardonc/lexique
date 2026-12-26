use lexique_storage::*;
use lexique_sync as wire;

#[path = "sync_engine_merge/mod.rs"]
mod merge_regressions;
#[path = "sync_engine_review/mod.rs"]
mod review_regressions;
use rusqlite::Connection;

#[path = "fixtures/database.rs"]
mod database;

fn replica() -> Connection {
    database::open()
}

#[test]
fn replicas_keep_independent_sync_identity_and_learning_state() {
    let a = replica();
    let b = replica();
    assert_ne!(
        sync_state(&a).unwrap().dataset_id,
        sync_state(&b).unwrap().dataset_id
    );
    assert_ne!(
        sync_state(&a).unwrap().replica_id,
        sync_state(&b).unwrap().replica_id
    );
    let category = create_category(&a, "Only in the first replica").unwrap();
    assert_eq!(learning_categories(&a).unwrap(), vec![category]);
    assert!(learning_categories(&b).unwrap().is_empty());
    assert!(learning_categories(&replica()).unwrap().is_empty());
    assert!(sync_outbox(&b).unwrap().is_empty());
}

fn checkpoint(source: &mut Connection) -> StagedSyncCheckpoint {
    let records = export_sync_checkpoint(source, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    let wire::SnapshotRecord::Header(header) = &records[0] else {
        panic!("header")
    };
    let bytes = wire::encode_jsonl(&records, wire::ObjectRole::Snapshot).unwrap();
    let manifest = wire::CommitManifest {
        protocol_version: 1,
        dataset_id: header.metadata.dataset_id.clone(),
        epoch: header.metadata.epoch,
        commit_id: header.checkpoint_id.clone(),
        commit_type: wire::CommitType::Checkpoint,
        replica_id: header.metadata.created_by_replica.clone(),
        created_at: header.metadata.created_at.clone(),
        parent_commit_ids: vec![],
        covered_frontier: header.covered_frontier.clone(),
        superseded_by: None,
        objects: vec![wire::ObjectDescriptor {
            role: wire::ObjectRole::Snapshot,
            path: format!("snapshots/{}.jsonl", header.checkpoint_id),
            sha256: wire::sha256(&bytes),
            bytes: bytes.len() as u32,
            record_count: records.len() as u32,
            start_seq: None,
            end_seq: None,
        }],
    };
    let verified = wire::verify_checkpoint(&manifest, &[&bytes]).unwrap();
    stage_sync_checkpoint(&verified).unwrap()
}

fn checkpoint_copy(source: &mut Connection) -> Connection {
    let staged = checkpoint(source);
    let mut target = replica();
    activate_sync_checkpoint(&mut target, staged).unwrap();
    target
}

fn backup_copy(source: &mut Connection) -> Connection {
    let snapshot = export_learning_snapshot(source, 1_800_000_200).unwrap();
    let bytes = serde_json::to_vec(&snapshot).unwrap();
    let snapshot = read_learning_snapshot(bytes.as_slice(), 1_800_000_200).unwrap();
    let mut target = replica();
    import_learning_snapshot(&mut target, &snapshot, 1_800_000_200).unwrap();
    target
}

#[test]
fn reconcile_unrenamed_category_keeps_local_rename() {
    for backup in [false, true] {
        let mut a = replica();
        let category = create_category(&a, "Original").unwrap();
        let mut b = checkpoint_copy(&mut a);
        if backup {
            b = backup_copy(&mut b);
        }
        rename_category(&b, category.id, "Local").unwrap();
        let head = sync_identity(&b, wire::EntityKind::Category, category.id).unwrap();
        let mut pending = sync_outbox(&b).unwrap();
        for op in &mut pending {
            op.dataset_id = sync_state(&a).unwrap().dataset_id;
        }
        reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
        assert!(sync_conflicts(&b).unwrap().is_empty(), "backup={backup}");
        assert_eq!(learning_categories(&b).unwrap()[0].name, "Local");
        assert_eq!(
            sync_identity(&b, wire::EntityKind::Category, category.id).unwrap(),
            head
        );
        assert_eq!(sync_outbox(&b).unwrap(), pending);
    }
}

#[test]
fn reconcile_checkpoint_ancestor_keeps_local_descendants() {
    for backup in [false, true] {
        let mut a = replica();
        let category = create_category(&a, "Original").unwrap();
        rename_category(&a, category.id, "Baseline").unwrap();
        let grammar = note(&a, "create", "Grammar");
        let mut b = checkpoint_copy(&mut a);
        if backup {
            b = backup_copy(&mut b);
            rename_category(&b, category.id, "Intermediate").unwrap();
            edit(&b, grammar.id, "intermediate-edit", "Intermediate body");
        }
        rename_category(&b, category.id, "Local").unwrap();
        edit(&b, grammar.id, "local-edit", "Local body");
        reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
        assert!(sync_conflicts(&b).unwrap().is_empty(), "backup={backup}");
        assert_eq!(learning_categories(&b).unwrap()[0].name, "Local");
        assert_eq!(get_grammar(&b, grammar.id).unwrap().body, "Local body");
    }
}

#[test]
fn reconcile_checkpoint_keeps_concurrent_content_branches() {
    let mut a = replica();
    let category = create_category(&a, "Original").unwrap();
    rename_category(&a, category.id, "Baseline").unwrap();
    let grammar = note(&a, "create", "Grammar");
    let mut b = checkpoint_copy(&mut a);
    rename_category(&a, category.id, "Remote").unwrap();
    edit(&a, grammar.id, "remote-edit", "Remote body");
    rename_category(&b, category.id, "Local").unwrap();
    edit(&b, grammar.id, "local-edit", "Local body");
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    let conflicts = sync_conflicts(&b).unwrap();
    assert_eq!(conflicts.len(), 2);
    assert!(
        conflicts
            .iter()
            .any(|c| c.conflict_kind == wire::ConflictKind::CategoryRename)
    );
    assert!(
        conflicts
            .iter()
            .any(|c| c.conflict_kind == wire::ConflictKind::NoteContent)
    );
    assert_eq!(learning_categories(&b).unwrap()[0].name, "Local");
    assert_eq!(get_grammar(&b, grammar.id).unwrap().body, "Local body");
}

#[test]
fn reconcile_checkpoint_ancestor_keeps_local_vocabulary() {
    let mut a = replica();
    let record = vocabulary(&mut a, "create", "bonjour", "Baseline");
    let mut b = checkpoint_copy(&mut a);
    edit_vocabulary(&mut b, record.id, "edit", "Local");
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    assert!(sync_conflicts(&b).unwrap().is_empty());
    assert_eq!(get(&b, record.id).unwrap().notes, "Local");
}

fn edit_vocabulary(db: &mut Connection, id: i64, operation: &str, notes: &str) {
    let old = get(db, id).unwrap();
    save_imported_note(
        db,
        &SaveRequest {
            operation: operation.into(),
            id: Some(old.id),
            revision: Some(old.revision),
            headword: old.headword,
            notes: notes.into(),
            example_fr: old.example_fr,
            example_zh: old.example_zh,
            example_source: old.example_source,
            example_sense: old.example_sense,
            more_examples: old.more_examples,
            category_ids: old.category_ids,
        },
        None,
        ImportSource {
            format: NoteFormat::Csv,
            filename: "fixture.csv".into(),
        },
    )
    .unwrap();
}

#[test]
fn reconcile_legacy_grammar_does_not_save_synthetic_head() {
    let mut source = replica();
    let grammar = note(&source, "create", "Legacy grammar");
    let mut snapshot = export_learning_snapshot(&mut source, 1_800_000_200).unwrap();
    snapshot.snapshot_version = 5;
    snapshot.sync_learning = None;
    let bytes = serde_json::to_vec(&snapshot).unwrap();
    let snapshot = read_learning_snapshot(bytes.as_slice(), 1_800_000_200).unwrap();
    let mut a = replica();
    import_learning_snapshot(&mut a, &snapshot, 1_800_000_200).unwrap();
    let identity = sync_identity(&a, wire::EntityKind::Grammar, grammar.id).unwrap();
    assert_eq!(identity.parent_op_id, None);
    let mut b = replica();
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    let id = sync_local_id(&b, wire::EntityKind::Grammar, &identity.sync_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        sync_identity(&b, wire::EntityKind::Grammar, id)
            .unwrap()
            .parent_op_id,
        None
    );
    let mut c = checkpoint_copy(&mut b);
    let mut d = backup_copy(&mut b);
    reconcile_sync_checkpoint(&mut d, checkpoint(&mut a)).unwrap();
    edit(&a, grammar.id, "later-edit", "Later body");
    let operation = sync_outbox(&a).unwrap().last().unwrap().clone();
    for db in [&mut b, &mut c, &mut d] {
        apply_sync_operations(db, std::slice::from_ref(&operation), "later-edit").unwrap();
        reconcile_sync_checkpoint(db, checkpoint(&mut a)).unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(get_grammar(db, id).unwrap().body, "Later body");
    }
}

#[test]
fn reconcile_legacy_vocabulary_does_not_save_synthetic_head() {
    let mut source = replica();
    let record = vocabulary(&mut source, "create", "bonjour", "Legacy notes");
    let mut snapshot = export_learning_snapshot(&mut source, 1_800_000_200).unwrap();
    snapshot.snapshot_version = 5;
    snapshot.sync_learning = None;
    let bytes = serde_json::to_vec(&snapshot).unwrap();
    let snapshot = read_learning_snapshot(bytes.as_slice(), 1_800_000_200).unwrap();
    let mut a = replica();
    import_learning_snapshot(&mut a, &snapshot, 1_800_000_200).unwrap();
    let identity = sync_identity(&a, wire::EntityKind::Vocabulary, record.id).unwrap();
    assert_eq!(identity.parent_op_id, None);
    let mut b = replica();
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    let id = sync_local_id(&b, wire::EntityKind::Vocabulary, &identity.sync_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        sync_identity(&b, wire::EntityKind::Vocabulary, id)
            .unwrap()
            .parent_op_id,
        None
    );
    let mut c = checkpoint_copy(&mut b);
    let mut d = backup_copy(&mut b);
    for db in [&mut c, &mut d] {
        reconcile_sync_checkpoint(db, checkpoint(&mut a)).unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(
            sync_identity(db, wire::EntityKind::Vocabulary, id)
                .unwrap()
                .parent_op_id,
            None
        );
    }
    edit_vocabulary(&mut a, record.id, "later-edit", "Later notes");
    let operation = sync_outbox(&a).unwrap().last().unwrap().clone();
    for db in [&mut b, &mut c, &mut d] {
        apply_sync_operations(db, std::slice::from_ref(&operation), "later-edit").unwrap();
        reconcile_sync_checkpoint(db, checkpoint(&mut a)).unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(get(db, id).unwrap().notes, "Later notes");
    }
}

#[test]
fn untouched_checkpoint_head_keeps_concurrent_note_branches() {
    let a = replica();
    let mut b = replica();
    let n = note(&a, "seed", "Initial");
    let identity = sync_identity(&a, wire::EntityKind::Grammar, n.id).unwrap();
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "seed").unwrap();
    let bid = sync_local_id(&b, wire::EntityKind::Grammar, &identity.sync_id)
        .unwrap()
        .unwrap();
    edit(&a, n.id, "a-edit", "A branch");
    edit(&b, bid, "b-edit", "B branch");
    let a_op = sync_outbox(&a).unwrap().last().unwrap().clone();
    let b_op = sync_outbox(&b).unwrap().last().unwrap().op_id.clone();
    let mut c = checkpoint_copy(&mut b);
    apply_sync_operations(&mut c, std::slice::from_ref(&a_op), "a-edit").unwrap();
    let conflict = sync_conflicts(&c).unwrap().remove(0);
    assert!(
        conflict.branch_a.op_ids.contains(&a_op.op_id)
            || conflict.branch_b.op_ids.contains(&a_op.op_id)
    );
    assert!(conflict.branch_a.op_ids.contains(&b_op) || conflict.branch_b.op_ids.contains(&b_op));
    resolve_sync_conflict_branch(&mut c, &conflict.conflict_id, &a_op.op_id).unwrap();
    let cid = sync_local_id(&c, wire::EntityKind::Grammar, &identity.sync_id)
        .unwrap()
        .unwrap();
    assert_eq!(get_grammar(&c, cid).unwrap().body, "A branch");
}

#[test]
fn checkpoint_branches_survive_pause_delete_and_multi_operation_resolution() {
    for variant in ["pause", "delete", "multi"] {
        let mut a = replica();
        let mut b = replica();
        let n = card_note(&a, "seed", "Checkpoint branches");
        let sid = sync_identity(&a, wire::EntityKind::Grammar, n.id)
            .unwrap()
            .sync_id;
        bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
        apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "seed").unwrap();
        let bid = sync_local_id(&b, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .unwrap();
        if variant != "delete" {
            edit(&a, n.id, "a-edit", "A branch");
        }
        edit(&b, bid, "b-edit", "B branch");
        if variant == "multi" {
            edit(&b, bid, "b-edit-2", "B branch 2");
        }
        let mut c = checkpoint_copy(&mut b);
        if variant == "pause" {
            let cid = sync_local_id(&c, wire::EntityKind::Grammar, &sid)
                .unwrap()
                .unwrap();
            set_review_paused(&mut c, cid, true).unwrap();
        }
        if variant == "delete" {
            let record = get_grammar(&a, n.id).unwrap();
            delete_grammar(&a, n.id, record.revision).unwrap();
        }
        let incoming = sync_outbox(&a).unwrap().last().unwrap().clone();
        apply_sync_operations(&mut c, std::slice::from_ref(&incoming), "incoming").unwrap();
        let conflicts = sync_conflicts(&c).unwrap();
        assert_eq!(conflicts.len(), 1, "{variant}");
        if variant == "multi" {
            apply_sync_operations(&mut a, &sync_outbox(&b).unwrap(), "b-branch").unwrap();
            let conflict = sync_conflicts(&a).unwrap().remove(0);
            assert_eq!(conflict.conflict_id, conflicts[0].conflict_id);
            resolve_sync_conflict_branch(
                &mut a,
                &conflict.conflict_id,
                &conflict.branch_b.op_ids[0],
            )
            .unwrap();
            let resolution = sync_outbox(&a).unwrap().last().unwrap().clone();
            apply_sync_operations(&mut c, &[resolution], "resolution").unwrap();
            assert!(sync_conflicts(&c).unwrap().is_empty());
        }
    }
}

#[test]
fn untouched_checkpoint_grammar_answer_keeps_concurrent_branches() {
    let a = replica();
    let mut b = replica();
    let n = card_note(&a, "seed", "Checkpoint answers");
    let sid = sync_identity(&a, wire::EntityKind::Grammar, n.id)
        .unwrap()
        .sync_id;
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "seed").unwrap();
    for (db, answer) in [(&a, "A"), (&b, "B")] {
        let id = sync_local_id(db, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .unwrap();
        save_grammar_card(
            db,
            &GrammarCardRequest {
                operation: format!("answer-{answer}"),
                id,
                revision: get_grammar(db, id).unwrap().revision,
                question: "Question ?".into(),
                answer: answer.into(),
            },
            200,
        )
        .unwrap();
    }
    let mut c = checkpoint_copy(&mut b);
    // Card edits publish both the note timestamp and the answer in one group.
    let incoming = sync_outbox(&a).unwrap();
    apply_sync_operations(&mut c, &incoming, "incoming").unwrap();
    assert_eq!(sync_conflicts(&c).unwrap().len(), 1);
}

#[test]
fn concurrent_checkpoint_answers_keep_the_matching_baseline() {
    let mut source = replica();
    let n = card_note(&source, "seed", "Checkpoint answers");
    let sid = sync_identity(&source, wire::EntityKind::Grammar, n.id)
        .unwrap()
        .sync_id;
    let mut a = checkpoint_copy(&mut source);
    let b = checkpoint_copy(&mut source);
    for (db, answer) in [(&a, "A"), (&b, "B")] {
        let id = sync_local_id(db, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .unwrap();
        save_grammar_card(
            db,
            &GrammarCardRequest {
                operation: format!("answer-{answer}"),
                id,
                revision: get_grammar(db, id).unwrap().revision,
                question: "Question ?".into(),
                answer: answer.into(),
            },
            200,
        )
        .unwrap();
    }
    apply_sync_operations(&mut a, &sync_outbox(&b).unwrap(), "incoming").unwrap();
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    assert!(matches!(
        conflict.base,
        Some(wire::ConflictValue::GrammarCard(_))
    ));
    let c = checkpoint_copy(&mut a);
    assert_eq!(sync_conflicts(&c).unwrap().len(), 1);
}

#[test]
fn untouched_checkpoint_card_keeps_concurrent_rating_and_selected_history() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "seed", "Concurrent checkpoint ratings");
    let ac = n.card.unwrap().id;
    let sid = sync_identity(&a, wire::EntityKind::Card, ac)
        .unwrap()
        .sync_id;
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "seed").unwrap();
    let bc = sync_local_id(&b, wire::EntityKind::Card, &sid)
        .unwrap()
        .unwrap();
    rate(&mut a, ac, "a-rate", Rating::Good, 1_800_000_100);
    rate(&mut b, bc, "b-rate", Rating::Easy, 1_800_000_101);
    let a_op = sync_outbox(&a).unwrap().last().unwrap().clone();
    let b_op = sync_outbox(&b).unwrap().last().unwrap().op_id.clone();
    let mut c = checkpoint_copy(&mut b);
    apply_sync_operations(&mut c, std::slice::from_ref(&a_op), "a-rate").unwrap();
    let conflict = sync_conflicts(&c).unwrap().remove(0);
    assert_eq!(conflict.conflict_kind, wire::ConflictKind::CardProgress);
    resolve_sync_conflict_branch(&mut c, &conflict.conflict_id, &b_op).unwrap();
    let history = sync_card_history(&c, &sid).unwrap();
    assert!(
        history
            .iter()
            .any(|r| matches!(r, wire::SnapshotRecord::Rating(r) if r.op_id == b_op && r.active))
    );
    assert!(history.iter().any(
        |r| matches!(r, wire::SnapshotRecord::Rating(r) if r.op_id == a_op.op_id && !r.active)
    ));
}
fn note(db: &Connection, operation: &str, title: &str) -> GrammarRecord {
    save_grammar(
        db,
        &GrammarSaveRequest {
            operation: operation.into(),
            id: None,
            revision: None,
            title: title.into(),
            body: "Initial body".into(),
            category_ids: vec![],
        },
        100,
    )
    .unwrap()
    .record
}
#[test]
fn remote_learning_is_atomic_idempotent_and_never_enters_local_outbox() {
    let a = replica();
    let mut b = replica();
    let saved = note(&a, "new-note", "Passé composé");
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    let ops = sync_outbox(&a).unwrap();
    apply_sync_operations(&mut b, &ops, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    apply_sync_operations(&mut b, &ops, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    let id = sync_local_id(
        &b,
        wire::EntityKind::Grammar,
        &sync_identity(&a, wire::EntityKind::Grammar, saved.id)
            .unwrap()
            .sync_id,
    )
    .unwrap()
    .unwrap();
    assert_eq!(get_grammar(&b, id).unwrap().body, "Initial body");
    assert!(sync_outbox(&b).unwrap().is_empty());
    assert_eq!(
        sync_frontier(&b).unwrap()[&sync_state(&a).unwrap().replica_id].0,
        1
    );
}
fn edit(db: &Connection, id: i64, operation: &str, body: &str) {
    let old = get_grammar(db, id).unwrap();
    save_grammar(
        db,
        &GrammarSaveRequest {
            operation: operation.into(),
            id: Some(id),
            revision: Some(old.revision),
            title: old.title,
            body: body.into(),
            category_ids: old.category_ids,
        },
        200,
    )
    .unwrap();
}
#[test]
fn concurrent_notes_lock_only_the_affected_record_and_resolution_syncs() {
    let mut a = replica();
    let mut b = replica();
    let original = note(&a, "initial", "Title");
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    let initial = sync_outbox(&a).unwrap();
    apply_sync_operations(&mut b, &initial, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    let sync_id = sync_identity(&a, wire::EntityKind::Grammar, original.id)
        .unwrap()
        .sync_id;
    let bid = sync_local_id(&b, wire::EntityKind::Grammar, &sync_id)
        .unwrap()
        .unwrap();
    edit(&a, original.id, "a-edit", "Branch A");
    edit(&b, bid, "b-edit", "Branch B");
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    let conflicts = sync_conflicts(&a).unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(
        conflicts[0].conflict_id,
        sync_conflicts(&b).unwrap()[0].conflict_id
    );
    let old = get_grammar(&a, original.id).unwrap();
    assert!(
        save_grammar(
            &a,
            &GrammarSaveRequest {
                operation: "locked".into(),
                id: Some(old.id),
                revision: Some(old.revision),
                title: old.title,
                body: "Blocked".into(),
                category_ids: vec![]
            },
            300
        )
        .is_err()
    );
    note(&a, "independent", "Other note");
    resolve_sync_conflict_branch(
        &mut a,
        &conflicts[0].conflict_id,
        &conflicts[0].branch_a.op_ids[0],
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "dddddddddddddddddddddddddddddddd",
    )
    .unwrap();
    assert!(sync_conflicts(&a).unwrap().is_empty());
    assert!(sync_conflicts(&b).unwrap().is_empty());
    assert_eq!(
        get_grammar(&a, original.id).unwrap().body,
        get_grammar(&b, bid).unwrap().body
    );
    edit(&b, bid, "unlocked", "Continued");
}
fn card_note(db: &Connection, op: &str, title: &str) -> GrammarRecord {
    let n = note(db, op, title);
    save_grammar_card(
        db,
        &GrammarCardRequest {
            operation: format!("{op}-card"),
            id: n.id,
            revision: n.revision,
            question: "Question ?".into(),
            answer: "Réponse".into(),
        },
        101,
    )
    .unwrap()
    .record
}
fn rate(db: &mut Connection, id: i64, op: &str, rating: Rating, now: i64) {
    let revision = review_progress(db, id).unwrap().revision;
    rate_card(
        db,
        &RatingRequest {
            operation: op.into(),
            card_id: id,
            expected_revision: revision,
            rating,
            now,
            timezone: "Europe/Paris".into(),
        },
    )
    .unwrap();
}
#[test]
fn concurrent_card_branches_keep_both_histories_and_select_saved_schedule() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "initial", "Card title");
    let ac = n.card.unwrap().id;
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let sid = sync_identity(&a, wire::EntityKind::Card, ac)
        .unwrap()
        .sync_id;
    let bc = sync_local_id(&b, wire::EntityKind::Card, &sid)
        .unwrap()
        .unwrap();
    rate(&mut a, ac, "rating-a", Rating::Good, 1_800_000_100);
    rate(&mut b, bc, "rating-b", Rating::Easy, 1_800_000_101);
    let expected = review_progress(&b, bc).unwrap().card;
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    assert_eq!(
        review_availability(&a, ac, 1_800_100_000, "Europe/Paris")
            .unwrap()
            .reason
            .as_deref(),
        Some("sync_conflict")
    );
    let c = sync_conflicts(&a).unwrap().remove(0);
    let b_op = sync_outbox(&b).unwrap().last().unwrap().op_id.clone();
    let chosen = if c.branch_a.op_ids.contains(&b_op) {
        c.branch_a.value
    } else {
        c.branch_b.value
    };
    resolve_sync_conflict(&mut a, &c.conflict_id, chosen).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "dddddddddddddddddddddddddddddddd",
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(review_progress(&a, ac).unwrap().card).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
    assert_eq!(sync_card_history(&a, &sid).unwrap().len(), 2);
    assert_eq!(sync_card_history(&b, &sid).unwrap().len(), 2);
    assert!(sync_conflicts(&b).unwrap().is_empty());
}

#[test]
fn checkpoint_restores_selected_history_ancestry_through_later_card_conflicts() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "seed", "Checkpoint ancestry");
    let ac = n.card.unwrap().id;
    let sid = sync_identity(&a, wire::EntityKind::Card, ac)
        .unwrap()
        .sync_id;
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "seed").unwrap();
    let bc = sync_local_id(&b, wire::EntityKind::Card, &sid)
        .unwrap()
        .unwrap();
    rate(&mut a, ac, "a", Rating::Good, 1_800_000_100);
    rate(&mut b, bc, "b", Rating::Easy, 1_800_000_101);
    let selected = sync_outbox(&b).unwrap().last().unwrap().op_id.clone();
    apply_sync_operations(&mut a, &sync_outbox(&b).unwrap(), "b").unwrap();
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    resolve_sync_conflict_branch(&mut a, &conflict.conflict_id, &selected).unwrap();
    let records = export_sync_checkpoint(&mut a, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    let wire::SnapshotRecord::Header(header) = &records[0] else {
        panic!("header")
    };
    let covered = header.covered_frontier.clone();
    let bytes = wire::encode_jsonl(&records, wire::ObjectRole::Snapshot).unwrap();
    let manifest = wire::CommitManifest {
        protocol_version: 1,
        dataset_id: header.metadata.dataset_id.clone(),
        epoch: 1,
        commit_id: header.checkpoint_id.clone(),
        commit_type: wire::CommitType::Checkpoint,
        replica_id: header.metadata.created_by_replica.clone(),
        created_at: header.metadata.created_at.clone(),
        parent_commit_ids: vec![],
        covered_frontier: header.covered_frontier.clone(),
        superseded_by: None,
        objects: vec![wire::ObjectDescriptor {
            role: wire::ObjectRole::Snapshot,
            path: format!("snapshots/{}.jsonl", header.checkpoint_id),
            sha256: wire::sha256(&bytes),
            bytes: bytes.len() as u32,
            record_count: records.len() as u32,
            start_seq: None,
            end_seq: None,
        }],
    };
    let mut c = replica();
    let verified = wire::verify_checkpoint(&manifest, &[&bytes]).unwrap();
    assert!(matches!(
        activate_sync_checkpoint(&mut c, stage_sync_checkpoint(&verified).unwrap()).unwrap(),
        CheckpointActivation::Installed
    ));
    let cc = sync_local_id(&c, wire::EntityKind::Card, &sid)
        .unwrap()
        .unwrap();
    let due = review_progress(&a, ac).unwrap().card.due_at.unwrap() + 1;
    rate(&mut a, ac, "a-later", Rating::Good, due);
    rate(&mut c, cc, "c-later", Rating::Hard, due + 1);
    let later = |db: &Connection| {
        sync_outbox(db)
            .unwrap()
            .into_iter()
            .filter(|op| op.seq > covered.get(&op.replica_id).copied().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    let aa = later(&a);
    let chosen = aa.last().unwrap().op_id.clone();
    apply_sync_operations(&mut a, &sync_outbox(&c).unwrap(), "c-later").unwrap();
    apply_sync_operations(&mut c, &aa, "a-later").unwrap();
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    resolve_sync_conflict_branch(&mut a, &conflict.conflict_id, &chosen).unwrap();
    apply_sync_operations(&mut c, &later(&a), "resolved").unwrap();
    for db in [&a, &c] {
        let history = sync_card_history(db, &sid).unwrap();
        let mut active = history
            .iter()
            .filter_map(|r| match r {
                wire::SnapshotRecord::Rating(r) if r.active => Some(r.op_id.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        active.sort();
        let mut expected = vec![selected.clone(), chosen.clone()];
        expected.sort();
        assert_eq!(active, expected);
        assert_eq!(history.len(), 4);
        assert!(sync_conflicts(db).unwrap().is_empty());
    }
}
#[test]
fn concurrent_category_rename_and_create_merge_on_both_replicas() {
    let mut a = replica();
    let initial = create_category(&a, "Original").unwrap();
    let first = note(&a, "category-first", "First");
    bulk_classify(
        &a,
        &CategoryBulkRequest {
            record_kind: "grammar".into(),
            ids: vec![first.id],
            category_id: initial.id,
            action: "add".into(),
        },
    )
    .unwrap();
    set_review_scope(
        &a,
        &ReviewScope::Vocabulary {
            category_ids: vec![initial.id],
            include_uncategorized: false,
        },
    )
    .unwrap();
    let mut b = checkpoint_copy(&mut a);
    rename_category(&a, initial.id, "X").unwrap();
    let second_category = create_category(&b, "X").unwrap();
    let second = note(&b, "category-second", "Second");
    bulk_classify(
        &b,
        &CategoryBulkRequest {
            record_kind: "grammar".into(),
            ids: vec![second.id],
            category_id: second_category.id,
            action: "add".into(),
        },
    )
    .unwrap();
    set_review_scope(
        &b,
        &ReviewScope::Vocabulary {
            category_ids: vec![second_category.id],
            include_uncategorized: false,
        },
    )
    .unwrap();
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &bb, "create").unwrap();
    apply_sync_operations(&mut b, &aa, "rename").unwrap();
    let mut canonical = None;
    for db in [&a, &b] {
        let categories = learning_categories(db).unwrap();
        assert_eq!(categories.len(), 1);
        assert_eq!(categories[0].name, "X");
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM record_categories WHERE category_id=?1",
                [categories[0].id],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            2
        );
        assert_eq!(
            review_scope(db).unwrap(),
            ReviewScope::Vocabulary {
                category_ids: vec![categories[0].id],
                include_uncategorized: false
            }
        );
        let id = sync_identity(db, wire::EntityKind::Category, categories[0].id)
            .unwrap()
            .sync_id;
        assert_eq!(canonical.get_or_insert_with(|| id.clone()), &id);
        assert!(sync_conflicts(db).unwrap().is_empty());
    }
    let mut restored = checkpoint_copy(&mut a);
    let a_id = learning_categories(&a).unwrap()[0].id;
    rename_category(&a, a_id, "Y").unwrap();
    apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "rename-after-merge").unwrap();
    apply_sync_operations(
        &mut restored,
        &sync_outbox(&a).unwrap(),
        "rename-after-checkpoint",
    )
    .unwrap();
    for db in [&a, &b, &restored] {
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(learning_categories(db).unwrap()[0].name, "Y");
    }
    let b_id = learning_categories(&b).unwrap()[0].id;
    rename_category(&b, b_id, "Z").unwrap();
    apply_sync_operations(&mut a, &sync_outbox(&b).unwrap(), "rename-back").unwrap();
    for db in [&a, &b] {
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(learning_categories(db).unwrap()[0].name, "Z");
    }
}

#[test]
fn checkpointed_concurrent_category_creates_accept_later_renames() {
    let mut a = replica();
    let mut b = replica();
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    let ca = create_category(&a, "X").unwrap();
    let cb = create_category(&b, "X").unwrap();
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &bb, "create-b").unwrap();
    apply_sync_operations(&mut b, &aa, "create-a").unwrap();
    let mut c = checkpoint_copy(&mut b);
    let mut d = checkpoint_copy(&mut a);

    rename_category(&a, ca.id, "Y").unwrap();
    let rename = sync_outbox(&a).unwrap().last().unwrap().clone();
    for db in [&mut c, &mut d] {
        apply_sync_operations(db, std::slice::from_ref(&rename), "rename-a").unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(learning_categories(db).unwrap()[0].name, "Y");
    }
    apply_sync_operations(&mut b, std::slice::from_ref(&rename), "rename-a").unwrap();

    rename_category(&b, cb.id, "Z").unwrap();
    let rename = sync_outbox(&b).unwrap().last().unwrap().clone();
    apply_sync_operations(&mut a, std::slice::from_ref(&rename), "rename-b").unwrap();
    apply_sync_operations(&mut c, std::slice::from_ref(&rename), "rename-b").unwrap();
    apply_sync_operations(&mut d, std::slice::from_ref(&rename), "rename-b").unwrap();
    for db in [&a, &b, &c, &d] {
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(learning_categories(db).unwrap()[0].name, "Z");
    }
}

#[test]
fn checkpoint_before_category_create_merge_accepts_later_renames() {
    let mut a = replica();
    let mut b = replica();
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    create_category(&a, "X").unwrap();
    create_category(&b, "X").unwrap();
    if sync_outbox(&a).unwrap()[0].op_id < sync_outbox(&b).unwrap()[0].op_id {
        std::mem::swap(&mut a, &mut b);
    }
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    let mut c = checkpoint_copy(&mut a);
    apply_sync_operations(&mut a, &bb, "create-b").unwrap();
    apply_sync_operations(&mut b, &aa, "create-a").unwrap();
    apply_sync_operations(&mut c, &bb, "create-b").unwrap();

    let a_id = learning_categories(&a).unwrap()[0].id;
    rename_category(&a, a_id, "Y").unwrap();
    let rename = sync_outbox(&a).unwrap().last().unwrap().clone();
    apply_sync_operations(&mut b, std::slice::from_ref(&rename), "rename-a").unwrap();
    apply_sync_operations(&mut c, std::slice::from_ref(&rename), "rename-a").unwrap();
    for db in [&a, &b, &c] {
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(learning_categories(db).unwrap()[0].name, "Y");
    }
    let mut d = checkpoint_copy(&mut c);
    let b_id = learning_categories(&b).unwrap()[0].id;
    rename_category(&b, b_id, "Z").unwrap();
    let rename = sync_outbox(&b).unwrap().last().unwrap().clone();
    for db in [&mut a, &mut c, &mut d] {
        apply_sync_operations(db, std::slice::from_ref(&rename), "rename-b").unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(learning_categories(db).unwrap()[0].name, "Z");
    }
}

#[test]
fn first_connect_categories_keep_ancestry_through_checkpoint_and_backup() {
    for renamed in [false, true] {
        let mut a = replica();
        let category = create_category(&a, if renamed { "Original" } else { "X" }).unwrap();
        if renamed {
            rename_category(&a, category.id, "X").unwrap();
        }
        let identity = sync_identity(&a, wire::EntityKind::Category, category.id).unwrap();
        let mut b = replica();
        let local = create_category(&b, "Local original").unwrap();
        rename_category(&b, local.id, "Local").unwrap();
        let local_head = sync_identity(&b, wire::EntityKind::Category, local.id).unwrap();
        let local_ops = sync_outbox(&b).unwrap();
        reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
        assert_eq!(
            sync_identity(&b, wire::EntityKind::Category, local.id).unwrap(),
            local_head
        );
        assert_eq!(
            sync_outbox(&b)
                .unwrap()
                .iter()
                .map(|op| &op.op_id)
                .collect::<Vec<_>>(),
            local_ops.iter().map(|op| &op.op_id).collect::<Vec<_>>()
        );

        let mut c = checkpoint_copy(&mut b);
        let mut d = backup_copy(&mut b);
        reconcile_sync_checkpoint(&mut d, checkpoint(&mut a)).unwrap();
        rename_category(&a, category.id, "Y").unwrap();
        let rename = sync_outbox(&a).unwrap().last().unwrap().clone();
        for (name, db) in [
            ("merged", &mut b),
            ("checkpoint", &mut c),
            ("backup", &mut d),
        ] {
            apply_sync_operations(db, std::slice::from_ref(&rename), "rename-a").unwrap();
            assert!(
                sync_conflicts(db).unwrap().is_empty(),
                "{name}, renamed={renamed}"
            );
            let id = sync_local_id(db, wire::EntityKind::Category, &identity.sync_id).unwrap();
            assert!(
                learning_categories(db)
                    .unwrap()
                    .iter()
                    .any(|row| Some(row.id) == id && row.name == "Y")
            );
            assert_eq!(learning_categories(db).unwrap().len(), 2);
        }
    }
}

#[test]
fn first_connect_categories_preserve_local_and_checkpoint_rename_heads() {
    for same_name in [false, true] {
        let mut a = replica();
        let remote = create_category(&a, if same_name { "X" } else { "Original" }).unwrap();
        if !same_name {
            rename_category(&a, remote.id, "X").unwrap();
        }
        let remote_identity = sync_identity(&a, wire::EntityKind::Category, remote.id).unwrap();
        let mut b = replica();
        let local = create_category(&b, "Local original").unwrap();
        rename_category(&b, local.id, if same_name { "X" } else { "Local" }).unwrap();
        let local_identity = sync_identity(&b, wire::EntityKind::Category, local.id).unwrap();
        reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
        assert!(sync_conflicts(&b).unwrap().is_empty());
        let id = sync_local_id(&b, wire::EntityKind::Category, &remote_identity.sync_id)
            .unwrap()
            .unwrap();
        let expected_head = if same_name {
            &local_identity.parent_op_id
        } else {
            &remote_identity.parent_op_id
        };
        assert_eq!(
            &sync_identity(&b, wire::EntityKind::Category, id)
                .unwrap()
                .parent_op_id,
            expected_head
        );
        if same_name {
            assert_eq!(
                sync_local_id(&b, wire::EntityKind::Category, &local_identity.sync_id).unwrap(),
                Some(id)
            );
            assert_eq!(learning_categories(&b).unwrap().len(), 1);
        }
        let mut c = checkpoint_copy(&mut b);
        if same_name {
            rename_category(&a, remote.id, "Y").unwrap();
        } else {
            let c_id = sync_local_id(&c, wire::EntityKind::Category, &remote_identity.sync_id)
                .unwrap()
                .unwrap();
            rename_category(&c, c_id, "Z").unwrap();
            rename_category(&a, remote.id, "Y").unwrap();
        }
        let rename = sync_outbox(&a).unwrap().last().unwrap().clone();
        apply_sync_operations(&mut c, std::slice::from_ref(&rename), "rename-a").unwrap();
        let conflicts = sync_conflicts(&c).unwrap();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(
            conflicts[0].conflict_kind,
            wire::ConflictKind::CategoryRename
        );
    }
}

#[test]
fn category_memberships_preserve_checkpoint_rename_ancestry() {
    for renamed in [false, true] {
        let mut a = replica();
        let category = create_category(&a, if renamed { "W" } else { "X" }).unwrap();
        if renamed {
            rename_category(&a, category.id, "X").unwrap();
        }
        let n = note(&a, "membership-note", "A record");
        let mut b = checkpoint_copy(&mut a);
        let b_id = learning_categories(&b).unwrap()[0].id;
        let a_head = sync_identity(&a, wire::EntityKind::Category, category.id)
            .unwrap()
            .parent_op_id;
        let b_head = sync_identity(&b, wire::EntityKind::Category, b_id)
            .unwrap()
            .parent_op_id;
        bulk_classify(
            &a,
            &CategoryBulkRequest {
                record_kind: "grammar".into(),
                ids: vec![n.id],
                category_id: category.id,
                action: "add".into(),
            },
        )
        .unwrap();
        apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "membership").unwrap();
        let mut c = checkpoint_copy(&mut a);
        rename_category(&b, b_id, "Y").unwrap();
        let rename = sync_outbox(&b).unwrap().last().unwrap().clone();
        apply_sync_operations(&mut c, std::slice::from_ref(&rename), "rename-b").unwrap();
        assert!(sync_conflicts(&c).unwrap().is_empty());
        assert_eq!(learning_categories(&c).unwrap()[0].name, "Y");
        assert_eq!(
            sync_identity(&a, wire::EntityKind::Category, category.id)
                .unwrap()
                .parent_op_id,
            a_head
        );
        assert_eq!(rename.entity.as_ref().unwrap().parent_op_id, b_head);
        apply_sync_operations(&mut a, std::slice::from_ref(&rename), "rename-b").unwrap();
        let head = sync_identity(&a, wire::EntityKind::Category, category.id)
            .unwrap()
            .parent_op_id;
        bulk_classify(
            &a,
            &CategoryBulkRequest {
                record_kind: "grammar".into(),
                ids: vec![n.id],
                category_id: category.id,
                action: "remove".into(),
            },
        )
        .unwrap();
        assert_eq!(
            sync_identity(&a, wire::EntityKind::Category, category.id)
                .unwrap()
                .parent_op_id,
            head
        );
        for db in [&mut b, &mut c] {
            apply_sync_operations(db, &sync_outbox(&a).unwrap(), "remove-membership").unwrap();
            let edges: i64 = db
                .query_row("SELECT count(*) FROM record_categories", [], |r| r.get(0))
                .unwrap();
            assert_eq!(edges, 0);
            assert!(sync_conflicts(db).unwrap().is_empty());
        }
    }
}

#[test]
fn category_snapshots_follow_name_ancestry_through_saved_memberships() {
    for renamed in [false, true] {
        let mut a = replica();
        let category = create_category(&a, if renamed { "W" } else { "X" }).unwrap();
        if renamed {
            rename_category(&a, category.id, "X").unwrap();
        }
        let n = note(&a, "saved-membership", "A record");
        let b = checkpoint_copy(&mut a);
        bulk_classify(
            &a,
            &CategoryBulkRequest {
                record_kind: "grammar".into(),
                ids: vec![n.id],
                category_id: category.id,
                action: "add".into(),
            },
        )
        .unwrap();
        let membership = sync_outbox(&a).unwrap().last().unwrap().op_id.clone();
        a.execute(
            "UPDATE sync_entity_identities SET parent_op_id=?1 WHERE entity_kind='category' AND local_id=?2",
            rusqlite::params![membership, category.id],
        )
        .unwrap();
        let mut c = checkpoint_copy(&mut a);
        let snapshot = export_learning_snapshot(&mut a, 1_800_000_200).unwrap();
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let snapshot = read_learning_snapshot(bytes.as_slice(), 1_800_000_200).unwrap();
        let mut d = replica();
        import_learning_snapshot(&mut d, &snapshot, 1_800_000_200).unwrap();
        bind_sync_dataset(&mut d, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
        let b_id = learning_categories(&b).unwrap()[0].id;
        rename_category(&b, b_id, "Y").unwrap();
        let rename = sync_outbox(&b).unwrap().last().unwrap().clone();
        for db in [&mut c, &mut d] {
            apply_sync_operations(db, std::slice::from_ref(&rename), "rename-b").unwrap();
            assert!(sync_conflicts(db).unwrap().is_empty());
            assert_eq!(learning_categories(db).unwrap()[0].name, "Y");
            assert_eq!(get_grammar(db, n.id).unwrap().category_ids.len(), 1);
        }
        assert_eq!(
            sync_identity(&a, wire::EntityKind::Category, category.id)
                .unwrap()
                .parent_op_id,
            Some(membership)
        );
    }
}

#[test]
fn checkpointed_category_rename_preserves_concurrent_names() {
    let mut a = replica();
    let mut b = replica();
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    let ca = create_category(&a, "X").unwrap();
    let cb = create_category(&b, "X").unwrap();
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &bb, "create-b").unwrap();
    apply_sync_operations(&mut b, &aa, "create-a").unwrap();

    rename_category(&a, ca.id, "Y").unwrap();
    rename_category(&b, cb.id, "Z").unwrap();
    let rename = sync_outbox(&a).unwrap().last().unwrap().clone();
    let mut c = checkpoint_copy(&mut b);
    apply_sync_operations(&mut c, std::slice::from_ref(&rename), "rename-a").unwrap();
    let conflicts = sync_conflicts(&c).unwrap();
    assert_eq!(conflicts.len(), 1);
    let conflict = &conflicts[0];
    assert_eq!(conflict.conflict_kind, wire::ConflictKind::CategoryRename);
    let mut names = [&conflict.branch_a.value, &conflict.branch_b.value].map(|value| match value {
        wire::ConflictValue::Category(content) => content.name.as_str(),
        _ => panic!("category"),
    });
    names.sort();
    assert_eq!(names, ["Y", "Z"]);
    resolve_sync_conflict_branch(&mut c, &conflict.conflict_id, &rename.op_id).unwrap();
    assert!(sync_conflicts(&c).unwrap().is_empty());
    assert_eq!(learning_categories(&c).unwrap()[0].name, "Y");
}

#[test]
fn category_aliases_edges_deletion_and_field_clocks_merge() {
    let mut a = replica();
    let mut b = replica();
    let n = note(&a, "initial", "A record");
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let ca = create_category(&a, "Temps").unwrap();
    let cb = create_category(&b, "temps").unwrap();
    bulk_classify(
        &a,
        &CategoryBulkRequest {
            record_kind: "grammar".into(),
            ids: vec![n.id],
            category_id: ca.id,
            action: "add".into(),
        },
    )
    .unwrap();
    set_review_settings(
        &a,
        &ReviewSettings {
            retention_percent: 91,
            new_limit: 5,
            review_limit: 200,
            new_cards_ignore_review_limit: false,
        },
    )
    .unwrap();
    set_auto_enroll(&b, true).unwrap();
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    assert_eq!(learning_categories(&a).unwrap().len(), 1);
    assert_eq!(learning_categories(&b).unwrap().len(), 1);
    assert_eq!(
        sync_identity(&a, wire::EntityKind::Category, ca.id)
            .unwrap()
            .sync_id,
        sync_identity(&b, wire::EntityKind::Category, cb.id)
            .unwrap()
            .sync_id
    );
    assert_eq!(review_settings(&b).unwrap().new_limit, 5);
    assert!(auto_enroll(&a).unwrap());
    rename_category(&a, ca.id, "Renamed A").unwrap();
    rename_category(&b, cb.id, "Renamed B").unwrap();
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "dddddddddddddddddddddddddddddddd",
    )
    .unwrap();
    assert!(
        sync_conflicts(&a)
            .unwrap()
            .iter()
            .any(|c| c.conflict_kind == wire::ConflictKind::CategoryRename)
    );
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    let mut outside = conflict.branch_a.value.clone();
    let wire::ConflictValue::Category(ref mut name) = outside else {
        panic!("category")
    };
    name.name = "Outside branch".into();
    name.name_key = "outside branch".into();
    assert!(resolve_sync_conflict(&mut a, &conflict.conflict_id, outside).is_err());
    resolve_sync_conflict_branch(&mut a, &conflict.conflict_id, &conflict.branch_a.op_ids[0])
        .unwrap();
    assert!(sync_conflicts(&a).unwrap().is_empty());
    delete_category(&b, cb.id).unwrap();
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
    )
    .unwrap();
    assert!(learning_categories(&a).unwrap().is_empty());
    assert!(get_grammar(&a, n.id).unwrap().category_ids.is_empty());
    assert!(sync_conflicts(&a).unwrap().is_empty());
}
#[test]
fn grammar_delete_preserves_quota_and_blocks_late_edits_and_ratings() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "initial", "To delete");
    let ac = n.card.as_ref().unwrap().id;
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let sid = sync_identity(&a, wire::EntityKind::Grammar, n.id)
        .unwrap()
        .sync_id;
    let bid = sync_local_id(&b, wire::EntityKind::Grammar, &sid)
        .unwrap()
        .unwrap();
    rate(&mut a, ac, "rating", Rating::Good, 1_800_000_100);
    edit(&b, bid, "late-edit", "Unseen newer edit");
    delete_grammar(&a, n.id, n.revision).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    assert!(get_grammar(&b, bid).is_err());
    assert!(
        sync_local_id(&a, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .is_none()
    );
    let checkpoint = export_sync_checkpoint(&mut b, "dddddddddddddddddddddddddddddddd").unwrap();
    assert!(
        checkpoint
            .iter()
            .any(|r| matches!(r,wire::SnapshotRecord::RetainedReviewUsage(u) if u.new_cards.0==1))
    );
    assert!(checkpoint.iter().any(|r|matches!(r,wire::SnapshotRecord::SyncTombstone(t) if t.entity_kind==wire::EntityKind::Grammar)));
}
#[test]
fn offline_rating_after_grammar_deletion_retains_equal_quota_in_both_orders() {
    let mut a = replica();
    let mut b = replica();
    let mut c = replica();
    let n = card_note(&a, "initial", "Offline deletion");
    let initial = sync_outbox(&a).unwrap();
    let dataset = sync_state(&a).unwrap().dataset_id;
    for db in [&mut b, &mut c] {
        bind_sync_dataset(db, &dataset, 1).unwrap();
        apply_sync_operations(db, &initial, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    }
    let card = n.card.as_ref().unwrap().id;
    delete_grammar(&a, n.id, n.revision).unwrap();
    rate(&mut b, card, "offline-rating", Rating::Good, 1_800_000_100);
    let delete = sync_outbox(&a).unwrap();
    let rating = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &rating, "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap();
    apply_sync_operations(&mut b, &delete, "cccccccccccccccccccccccccccccccc").unwrap();
    apply_sync_operations(&mut c, &delete, "dddddddddddddddddddddddddddddddd").unwrap();
    apply_sync_operations(&mut c, &rating, "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee").unwrap();
    apply_sync_operations(&mut a, &rating, "ffffffffffffffffffffffffffffffff").unwrap();
    for db in [&mut a, &mut b, &mut c] {
        assert!(get_grammar(db, n.id).is_err());
        let rows = export_sync_checkpoint(db, "11111111111111111111111111111111").unwrap();
        let usage: Vec<_> = rows
            .iter()
            .filter_map(|r| match r {
                wire::SnapshotRecord::RetainedReviewUsage(u) => Some(u),
                _ => None,
            })
            .collect();
        assert_eq!(usage.len(), 1);
        assert_eq!(usage[0].new_cards.0, 1);
        assert_eq!(usage[0].review_cards.0, 0);
        assert!(
            rows.iter()
                .any(|r| matches!(r, wire::SnapshotRecord::Rating(r) if !r.active))
        );
    }
    assert_eq!(sync_outbox(&a).unwrap(), delete);
    assert_eq!(sync_outbox(&b).unwrap(), rating);
    assert!(sync_outbox(&c).unwrap().is_empty());
    assert_eq!(sync_conflicts(&a).unwrap(), sync_conflicts(&b).unwrap());
    assert_eq!(sync_conflicts(&a).unwrap(), sync_conflicts(&c).unwrap());
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    resolve_sync_conflict(
        &mut a,
        &conflict.conflict_id,
        wire::ConflictValue::Deleted(wire::EntityKind::Card),
    )
    .unwrap();
    for db in [&mut b, &mut c] {
        apply_sync_operations(db, &sync_outbox(&a).unwrap(), "confirm-deletion").unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(
            db.query_row(
                "SELECT sum(new_cards) FROM retained_review_usage",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
    }
    let snapshot = export_learning_snapshot(&mut a, 1_800_000_200).unwrap();
    let mut restored = replica();
    import_learning_snapshot(&mut restored, &snapshot, 1_800_000_200).unwrap();
    assert!(sync_conflicts(&restored).unwrap().is_empty());
    assert_eq!(
        restored
            .query_row(
                "SELECT sum(new_cards) FROM retained_review_usage",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        1
    );
}
fn vocabulary(db: &mut Connection, op: &str, headword: &str, notes: &str) -> VocabularyRecord {
    let request = SaveRequest {
        operation: op.into(),
        id: None,
        revision: None,
        headword: headword.into(),
        notes: notes.into(),
        example_fr: "Exemple.".into(),
        example_zh: "".into(),
        example_source: None,
        example_sense: None,
        more_examples: vec![],
        category_ids: vec![],
    };
    save_imported_note(
        db,
        &request,
        None,
        ImportSource {
            format: NoteFormat::Csv,
            filename: "fixture.csv".into(),
        },
    )
    .unwrap()
    .record
}
#[test]
fn remote_memberships_protect_saved_drafts_and_merge_independent_edges() {
    for kind in ["grammar", "vocabulary"] {
        let mut a = replica();
        let mut b = replica();
        let id = if kind == "grammar" {
            note(&a, "initial", "Draft").id
        } else {
            vocabulary(&mut a, "initial", "école", "Initial body").id
        };
        let ca = create_category(&a, "Remote category").unwrap();
        let cb = create_category(&a, "Independent category").unwrap();
        bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
        apply_sync_operations(
            &mut b,
            &sync_outbox(&a).unwrap(),
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        )
        .unwrap();
        let mut request = CategoryBulkRequest {
            record_kind: kind.into(),
            ids: vec![id],
            category_id: ca.id,
            action: "add".into(),
        };
        for action in ["add", "remove"] {
            let (revision, categories) = if kind == "grammar" {
                let r = get_grammar(&a, id).unwrap();
                (r.revision, r.category_ids)
            } else {
                let r = get(&a, id).unwrap();
                (r.revision, r.category_ids)
            };
            request.action = action.into();
            bulk_classify(&b, &request).unwrap();
            let incoming = sync_outbox(&b).unwrap();
            apply_sync_operations(&mut a, &incoming, "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap();
            let changed_revision = if kind == "grammar" {
                get_grammar(&a, id).unwrap().revision
            } else {
                get(&a, id).unwrap().revision
            };
            assert_eq!(changed_revision, revision + 1);
            apply_sync_operations(&mut a, &incoming, "cccccccccccccccccccccccccccccccc").unwrap();
            if kind == "grammar" {
                let result = save_grammar(
                    &a,
                    &GrammarSaveRequest {
                        operation: format!("draft-{action}"),
                        id: Some(id),
                        revision: Some(revision),
                        title: "Draft".into(),
                        body: "Unsaved edit".into(),
                        category_ids: categories,
                    },
                    300,
                )
                .unwrap();
                assert_eq!(result.outcome, "conflict");
                assert_eq!(result.record.body, "Initial body");
            } else {
                let result = save_imported_note(
                    &mut a,
                    &SaveRequest {
                        operation: format!("draft-{action}"),
                        id: Some(id),
                        revision: Some(revision),
                        headword: "école".into(),
                        notes: "Unsaved edit".into(),
                        example_fr: "Exemple.".into(),
                        example_zh: "".into(),
                        example_source: None,
                        example_sense: None,
                        more_examples: vec![],
                        category_ids: categories,
                    },
                    None,
                    ImportSource {
                        format: NoteFormat::Csv,
                        filename: "fixture.csv".into(),
                    },
                )
                .unwrap();
                assert_eq!(result.outcome, "conflict");
                assert_eq!(result.record.notes, "Initial body");
            }
        }
        request.action = "add".into();
        request.category_id = cb.id;
        bulk_classify(&a, &request).unwrap();
        request.category_id = ca.id;
        bulk_classify(&b, &request).unwrap();
        request.category_id = cb.id;
        bulk_classify(&b, &request).unwrap();
        let revision = if kind == "grammar" {
            get_grammar(&a, id).unwrap().revision
        } else {
            get(&a, id).unwrap().revision
        };
        apply_sync_operations(
            &mut a,
            &sync_outbox(&b).unwrap(),
            "dddddddddddddddddddddddddddddddd",
        )
        .unwrap();
        let after = if kind == "grammar" {
            get_grammar(&a, id).unwrap().revision
        } else {
            get(&a, id).unwrap().revision
        };
        assert_eq!(
            after,
            revision + 1,
            "Only the independent new edge changes revision; the concurrent duplicate edge does not"
        );
        apply_sync_operations(
            &mut b,
            &sync_outbox(&a).unwrap(),
            "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        )
        .unwrap();
        for db in [&a, &b] {
            let categories = if kind == "grammar" {
                get_grammar(db, id).unwrap().category_ids
            } else {
                get(db, id).unwrap().category_ids
            };
            assert_eq!(categories, vec![ca.id, cb.id]);
            assert!(sync_conflicts(db).unwrap().is_empty());
        }
        request.category_id = cb.id;
        bulk_classify(&b, &request).unwrap();
        let revision = if kind == "grammar" {
            get_grammar(&a, id).unwrap().revision
        } else {
            get(&a, id).unwrap().revision
        };
        apply_sync_operations(
            &mut a,
            &sync_outbox(&b).unwrap(),
            "ffffffffffffffffffffffffffffffff",
        )
        .unwrap();
        let after = if kind == "grammar" {
            get_grammar(&a, id).unwrap().revision
        } else {
            get(&a, id).unwrap().revision
        };
        assert_eq!(
            after, revision,
            "A distinct incoming add to an already present edge is a no-op"
        );
    }
}

#[test]
fn offline_undo_after_grammar_deletion_does_not_retain_the_undone_quota() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "initial", "Deleted undone rating");
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(&mut b, &sync_outbox(&a).unwrap(), "seed").unwrap();
    delete_grammar(&a, n.id, n.revision).unwrap();
    rate(
        &mut b,
        n.card.unwrap().id,
        "rating",
        Rating::Good,
        1_800_000_100,
    );
    undo_rating(&mut b, "undo", "rating").unwrap();
    let deleted = sync_outbox(&a).unwrap();
    apply_sync_operations(&mut a, &sync_outbox(&b).unwrap(), "rating-and-undo").unwrap();
    apply_sync_operations(&mut b, &deleted, "deletion").unwrap();
    for db in [&mut a, &mut b] {
        let rows = export_sync_checkpoint(db, "11111111111111111111111111111111").unwrap();
        assert!(!rows.iter().any(|r|matches!(r,wire::SnapshotRecord::RetainedReviewUsage(u) if u.new_cards.0+u.review_cards.0>0)));
    }
}

#[test]
fn shared_rating_undo_and_grammar_deletion_release_quota_in_both_orders() {
    let mut a = replica();
    let mut b = replica();
    let mut c = replica();
    let mut d = replica();
    let n = card_note(&a, "initial", "Shared rating deletion");
    let dataset = sync_state(&a).unwrap().dataset_id;
    for db in [&mut b, &mut c, &mut d] {
        bind_sync_dataset(db, &dataset, 1).unwrap();
        apply_sync_operations(db, &sync_outbox(&a).unwrap(), "initial").unwrap();
    }
    rate(
        &mut b,
        n.card.unwrap().id,
        "rating",
        Rating::Good,
        1_800_000_100,
    );
    let rating = sync_outbox(&b).unwrap();
    for db in [&mut a, &mut c, &mut d] {
        apply_sync_operations(db, &rating, "shared-rating").unwrap();
    }
    delete_grammar(&a, n.id, n.revision).unwrap();
    undo_rating(&mut b, "undo", "rating").unwrap();
    let deletion = sync_outbox(&a).unwrap();
    let undo = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &undo, "undo").unwrap();
    apply_sync_operations(&mut b, &deletion, "deletion").unwrap();
    apply_sync_operations(&mut c, &deletion, "deletion-first").unwrap();
    apply_sync_operations(&mut c, &undo, "undo-second").unwrap();
    apply_sync_operations(&mut d, &undo, "undo-first").unwrap();
    apply_sync_operations(&mut d, &deletion, "deletion-second").unwrap();
    for db in [&mut a, &mut b, &mut c, &mut d] {
        apply_sync_operations(db, &deletion, "deletion-replay").unwrap();
        apply_sync_operations(db, &undo, "undo-replay").unwrap();
        assert!(get_grammar(db, n.id).is_err());
        let rows = export_sync_checkpoint(db, "11111111111111111111111111111111").unwrap();
        assert!(
            !rows.iter().any(|row| matches!(row,
                wire::SnapshotRecord::RetainedReviewUsage(usage)
                    if usage.new_cards.0 + usage.review_cards.0 > 0
            )),
            "An undone shared rating must not consume deleted-card quota"
        );
    }
    assert!(sync_outbox(&c).unwrap().is_empty());
    assert!(sync_outbox(&d).unwrap().is_empty());
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    let selected = [&conflict.branch_a, &conflict.branch_b]
        .into_iter()
        .find(|branch| matches!(branch.value, wire::ConflictValue::Deleted(_)))
        .unwrap();
    let resolution =
        resolve_sync_conflict_branch(&mut a, &conflict.conflict_id, &selected.op_ids[0]).unwrap();
    let mut invalid = resolution.clone();
    let wire::Operation::ConflictResolve(ref mut decision) = invalid.operation else {
        panic!("resolution")
    };
    decision.branch_a_op_ids[0] = "outside-branch".into();
    assert!(apply_sync_operations(&mut b, &[invalid], "invalid-resolution").is_err());
    assert!(sync_conflicts(&b).unwrap().is_empty());
    for db in [&mut b, &mut c, &mut d] {
        apply_sync_operations(db, std::slice::from_ref(&resolution), "confirmed-deletion").unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert!(get_grammar(db, n.id).is_err());
        assert_eq!(
            sync_card_history(db, &conflict.entity.sync_id).unwrap(),
            sync_card_history(&a, &conflict.entity.sync_id).unwrap()
        );
    }
}

#[test]
fn complete_snapshot_preserves_committed_conflict_text_history_and_selected_schedule() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "initial", "Backup branches");
    let card = n.card.as_ref().unwrap().id;
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    rate(&mut a, card, "rating-a", Rating::Good, 1_800_000_100);
    rate(&mut b, card, "rating-b", Rating::Easy, 1_800_000_101);
    edit(&a, n.id, "edit-a", "Exact branch A\nÉcole\u{301}");
    edit(&b, n.id, "edit-b", "Exact branch B\n  preserved spaces  ");
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    let conflicts = sync_conflicts(&a).unwrap();
    let progress = conflicts
        .iter()
        .find(|c| c.entity.entity_kind == wire::EntityKind::Card)
        .unwrap();
    resolve_sync_conflict_branch(&mut a, &progress.conflict_id, &progress.branch_b.op_ids[0])
        .unwrap();
    let expected_history = sync_card_history(
        &a,
        &sync_identity(&a, wire::EntityKind::Card, card)
            .unwrap()
            .sync_id,
    )
    .unwrap();
    let expected_conflicts = sync_conflicts(&a).unwrap();
    let expected_schedule = serde_json::to_value(review_progress(&a, card).unwrap()).unwrap();
    let snapshot = export_learning_snapshot(&mut a, 1_800_000_200).unwrap();
    let expected_learning = serde_json::to_value(&snapshot.sync_learning).unwrap();
    assert_eq!(
        snapshot.sync_learning.as_ref().unwrap().conflicts.len(),
        2,
        "Both unresolved content and resolved schedule alternatives are committed learning"
    );
    let bytes = serde_json::to_vec(&snapshot).unwrap();
    let mut missing_resolution = serde_json::to_value(&snapshot).unwrap();
    for conflict in missing_resolution["sync_learning"]["conflicts"]
        .as_array_mut()
        .unwrap()
    {
        conflict.as_object_mut().unwrap().remove("resolved_by_op");
    }
    assert!(
        read_learning_snapshot(
            serde_json::to_vec(&missing_resolution).unwrap().as_slice(),
            1_800_000_200
        )
        .is_err(),
        "A missing resolution marker must not reopen a committed alternative"
    );
    let snapshot = read_learning_snapshot(bytes.as_slice(), 1_800_000_200).unwrap();
    let mut restored = replica();
    import_learning_snapshot(&mut restored, &snapshot, 1_800_000_200).unwrap();
    assert_eq!(
        serde_json::to_value(
            export_learning_snapshot(&mut restored, 1_800_000_200)
                .unwrap()
                .sync_learning
        )
        .unwrap(),
        expected_learning
    );
    assert_eq!(sync_conflicts(&restored).unwrap(), expected_conflicts);
    assert_eq!(
        sync_card_history(
            &restored,
            &sync_identity(&restored, wire::EntityKind::Card, card)
                .unwrap()
                .sync_id
        )
        .unwrap(),
        expected_history
    );
    assert_eq!(
        serde_json::to_value(review_progress(&restored, card).unwrap()).unwrap(),
        expected_schedule
    );
    assert_eq!(
        get_grammar(&restored, n.id).unwrap().body,
        get_grammar(&a, n.id).unwrap().body
    );
    assert_eq!(
        review_availability(&restored, card, 1_800_100_000, "Europe/Paris")
            .unwrap()
            .reason
            .as_deref(),
        Some("sync_conflict")
    );
    let conflict = sync_conflicts(&restored).unwrap().remove(0);
    resolve_sync_conflict(
        &mut restored,
        &conflict.conflict_id,
        conflict.branch_b.value.clone(),
    )
    .unwrap();
    assert!(sync_conflicts(&restored).unwrap().is_empty());
    assert_eq!(
        serde_json::to_value(review_progress(&restored, card).unwrap()).unwrap(),
        expected_schedule
    );
}
#[test]
fn nfc_duplicate_headwords_merge_identities_and_cards_without_losing_branches() {
    let mut a = replica();
    let mut b = replica();
    let va = vocabulary(&mut a, "a-word", "école", "A notes");
    let vb = vocabulary(&mut b, "b-word", "e\u{301}cole", "B notes");
    add_review(&mut a, va.id).unwrap();
    add_review(&mut b, vb.id).unwrap();
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    let ca = sync_conflicts(&a).unwrap();
    let cb = sync_conflicts(&b).unwrap();
    assert_eq!(ca.len(), 1);
    assert_eq!(ca[0].conflict_id, cb[0].conflict_id);
    assert_eq!(
        sync_identity(&a, wire::EntityKind::Vocabulary, va.id)
            .unwrap()
            .sync_id,
        sync_identity(&b, wire::EntityKind::Vocabulary, vb.id)
            .unwrap()
            .sync_id
    );
    assert_eq!(review_cards(&a, va.id).unwrap().len(), 2);
    assert_eq!(review_cards(&b, vb.id).unwrap().len(), 2);
    resolve_sync_conflict_branch(&mut a, &ca[0].conflict_id, &ca[0].branch_b.op_ids[0]).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    assert_eq!(get(&a, va.id).unwrap().notes, get(&b, vb.id).unwrap().notes);
}
#[test]
fn op_id_collision_and_sequence_gap_roll_back_the_entire_remote_transaction() {
    let a = replica();
    let mut b = replica();
    note(&a, "first", "First");
    note(&a, "second", "Second");
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    let ops = sync_outbox(&a).unwrap();
    assert!(apply_sync_operations(&mut b, &ops[1..], "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_err());
    assert!(list_grammar(&b, "", "created-asc").unwrap().is_empty());
    apply_sync_operations(&mut b, &ops[..1], "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap();
    let mut changed = ops[0].clone();
    if let wire::Operation::GrammarUpsert(ref mut c) = changed.operation {
        c.body = "Changed digest".into();
    }
    assert!(
        apply_sync_operations(
            &mut b,
            &[ops[1].clone(), changed],
            "cccccccccccccccccccccccccccccccc"
        )
        .is_err()
    );
    assert_eq!(list_grammar(&b, "", "created-asc").unwrap().len(), 1);
    assert!(sync_outbox(&b).unwrap().is_empty());
}
#[test]
fn choosing_rating_over_concurrent_undo_restores_ancestor_history_and_quota() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "initial", "Undo race");
    let ac = n.card.unwrap().id;
    rate(&mut a, ac, "original", Rating::Good, 1_800_000_100);
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let sid = sync_identity(&a, wire::EntityKind::Card, ac)
        .unwrap()
        .sync_id;
    let bc = sync_local_id(&b, wire::EntityKind::Card, &sid)
        .unwrap()
        .unwrap();
    undo_rating(&mut a, "undo", "original").unwrap();
    rate(&mut b, bc, "new-rating", Rating::Good, 1_800_086_500);
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    let c = sync_conflicts(&a).unwrap().remove(0);
    let b_op = sync_outbox(&b).unwrap().last().unwrap().op_id.clone();
    let chosen = if c.branch_a.op_ids.contains(&b_op) {
        c.branch_a.value
    } else {
        c.branch_b.value
    };
    resolve_sync_conflict(&mut a, &c.conflict_id, chosen).unwrap();
    let history = sync_card_history(&a, &sid).unwrap();
    assert_eq!(
        history
            .iter()
            .filter(|r| matches!(r,wire::SnapshotRecord::Rating(r) if r.active))
            .count(),
        2
    );
    assert_eq!(
        history
            .iter()
            .filter(|r| matches!(r,wire::SnapshotRecord::Undo(r) if r.active))
            .count(),
        0
    );
}
#[test]
fn deletion_retains_unseen_edit_conflict_until_explicit_confirmation() {
    let mut a = replica();
    let mut b = replica();
    let n = note(&a, "initial", "Deleted note");
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let sid = sync_identity(&a, wire::EntityKind::Grammar, n.id)
        .unwrap()
        .sync_id;
    let bid = sync_local_id(&b, wire::EntityKind::Grammar, &sid)
        .unwrap()
        .unwrap();
    edit(&b, bid, "unseen-edit", "Keep this history");
    delete_grammar(&a, n.id, n.revision).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    let ca = sync_conflicts(&a).unwrap();
    let cb = sync_conflicts(&b).unwrap();
    assert_eq!(ca.len(), 1);
    assert_eq!(ca[0].conflict_id, cb[0].conflict_id);
    resolve_sync_conflict(
        &mut a,
        &ca[0].conflict_id,
        wire::ConflictValue::Deleted(wire::EntityKind::Grammar),
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "dddddddddddddddddddddddddddddddd",
    )
    .unwrap();
    assert!(sync_conflicts(&b).unwrap().is_empty());
    assert!(
        sync_local_id(&b, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .is_none()
    );
}
#[test]
fn equal_card_schedules_still_allow_explicit_selection_of_either_history_branch() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "initial", "Equal branches");
    let ac = n.card.unwrap().id;
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let sid = sync_identity(&a, wire::EntityKind::Card, ac)
        .unwrap()
        .sync_id;
    let bc = sync_local_id(&b, wire::EntityKind::Card, &sid)
        .unwrap()
        .unwrap();
    rate(&mut a, ac, "a-rating", Rating::Good, 1_800_000_100);
    rate(&mut b, bc, "b-rating", Rating::Good, 1_800_000_100);
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    let c = sync_conflicts(&a).unwrap().remove(0);
    assert_eq!(c.branch_a.value, c.branch_b.value);
    let selected = c.branch_b.op_ids[0].clone();
    assert!(resolve_sync_conflict_branch(&mut a, &c.conflict_id, "unrelated-operation").is_err());
    let mut observer = replica();
    bind_sync_dataset(&mut observer, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut observer,
        &sync_outbox(&a).unwrap(),
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
    )
    .unwrap();
    apply_sync_operations(
        &mut observer,
        &sync_outbox(&b).unwrap(),
        "ffffffffffffffffffffffffffffffff",
    )
    .unwrap();
    assert_eq!(
        sync_conflicts(&observer).unwrap()[0].conflict_id,
        c.conflict_id
    );
    let resolution = resolve_sync_conflict_branch(&mut a, &c.conflict_id, &selected).unwrap();
    let mut invalid = resolution.clone();
    if let wire::Operation::ConflictResolve(ref mut r) = invalid.operation {
        r.selected_branch = Some("outside-target".into());
    }
    assert!(wire::encode_json(&invalid).is_err());
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "dddddddddddddddddddddddddddddddd",
    )
    .unwrap();
    apply_sync_operations(
        &mut observer,
        &sync_outbox(&a).unwrap(),
        "dddddddddddddddddddddddddddddddd",
    )
    .unwrap();
    for db in [&a, &b, &observer] {
        let history = sync_card_history(db, &sid).unwrap();
        assert_eq!(history.len(), 2);
        let active = history
            .into_iter()
            .filter_map(|r| match r {
                wire::SnapshotRecord::Rating(r) if r.active => Some(r.op_id),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(active, vec![selected.clone()]);
        assert!(sync_conflicts(db).unwrap().is_empty());
    }
}

#[test]
fn three_concurrent_note_branches_have_identical_conflict_pairs_in_any_delivery_order() {
    let mut a = replica();
    let mut b = replica();
    let mut c = replica();
    let n = note(&a, "seed", "Three branches");
    let seed = sync_outbox(&a).unwrap();
    let dataset = sync_state(&a).unwrap().dataset_id;
    for db in [&mut b, &mut c] {
        bind_sync_dataset(db, &dataset, 1).unwrap();
        apply_sync_operations(db, &seed, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    }
    let sid = sync_identity(&a, wire::EntityKind::Grammar, n.id)
        .unwrap()
        .sync_id;
    for (db, label) in [(&a, "a"), (&b, "b"), (&c, "c")] {
        edit(
            db,
            sync_local_id(db, wire::EntityKind::Grammar, &sid)
                .unwrap()
                .unwrap(),
            label,
            label,
        );
    }
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    let cc = sync_outbox(&c).unwrap();
    for (db, first, second) in [(&mut a, &bb, &cc), (&mut b, &cc, &aa), (&mut c, &aa, &bb)] {
        apply_sync_operations(db, first, "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap();
        apply_sync_operations(db, second, "cccccccccccccccccccccccccccccccc").unwrap();
    }
    let ids = |db: &Connection| {
        sync_conflicts(db)
            .unwrap()
            .into_iter()
            .map(|c| c.conflict_id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&a).len(), 3);
    assert_eq!(ids(&a), ids(&b));
    assert_eq!(ids(&a), ids(&c));
    for conflict in sync_conflicts(&a).unwrap() {
        let chosen = conflict.branch_a.value.clone();
        resolve_sync_conflict(&mut a, &conflict.conflict_id, chosen).unwrap();
    }
    for db in [&mut b, &mut c] {
        apply_sync_operations(
            db,
            &sync_outbox(&a).unwrap(),
            "dddddddddddddddddddddddddddddddd",
        )
        .unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
    }
    for db in [&b, &c] {
        assert_eq!(
            get_grammar(
                db,
                sync_local_id(db, wire::EntityKind::Grammar, &sid)
                    .unwrap()
                    .unwrap()
            )
            .unwrap()
            .body,
            get_grammar(&a, n.id).unwrap().body
        );
    }
}

#[test]
fn independent_offline_ratings_merge_original_days_and_clamp_exhausted_quota() {
    let mut a = replica();
    let mut b = replica();
    let first = card_note(&a, "first", "First");
    let second = card_note(&a, "second", "Second");
    let third = card_note(&a, "third", "Third");
    set_review_settings(
        &a,
        &ReviewSettings {
            retention_percent: 90,
            new_limit: 1,
            review_limit: 200,
            new_cards_ignore_review_limit: false,
        },
    )
    .unwrap();
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let first_card = first.card.unwrap().id;
    let second_sid = sync_identity(&a, wire::EntityKind::Card, second.card.unwrap().id)
        .unwrap()
        .sync_id;
    let second_card = sync_local_id(&b, wire::EntityKind::Card, &second_sid)
        .unwrap()
        .unwrap();
    rate(&mut a, first_card, "offline-a", Rating::Good, 1_800_000_100);
    rate(
        &mut b,
        second_card,
        "offline-b",
        Rating::Good,
        1_800_000_100,
    );
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    for db in [&a, &b] {
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(db.query_row("SELECT count(DISTINCT learning_day) FROM review_ratings WHERE undo_operation IS NULL",[],|r|r.get::<_,i64>(0)).unwrap(),1);
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM review_ratings WHERE undo_operation IS NULL",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            2
        );
    }
    assert_eq!(
        review_availability(&a, third.card.unwrap().id, 1_800_000_101, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        Some("quota")
    );
}

#[test]
fn independent_resolutions_of_same_conflict_converge_to_new_explicit_conflict() {
    let mut a = replica();
    let mut b = replica();
    let mut c = replica();
    let n = note(&a, "seed", "Resolution branches");
    let sid = sync_identity(&a, wire::EntityKind::Grammar, n.id)
        .unwrap()
        .sync_id;
    for db in [&mut b, &mut c] {
        bind_sync_dataset(db, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
        apply_sync_operations(db, &sync_outbox(&a).unwrap(), "seed").unwrap();
    }
    edit(&a, n.id, "a-edit", "A");
    edit(
        &b,
        sync_local_id(&b, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .unwrap(),
        "b-edit",
        "B",
    );
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &bb, "b").unwrap();
    apply_sync_operations(&mut b, &aa, "a").unwrap();
    apply_sync_operations(&mut c, &bb, "b").unwrap();
    apply_sync_operations(&mut c, &aa, "a").unwrap();
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    resolve_sync_conflict(
        &mut a,
        &conflict.conflict_id,
        conflict.branch_a.value.clone(),
    )
    .unwrap();
    resolve_sync_conflict(
        &mut b,
        &conflict.conflict_id,
        conflict.branch_b.value.clone(),
    )
    .unwrap();
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &bb, "b-resolution").unwrap();
    apply_sync_operations(&mut b, &aa, "a-resolution").unwrap();
    apply_sync_operations(&mut c, &bb, "b-resolution").unwrap();
    apply_sync_operations(&mut c, &aa, "a-resolution").unwrap();
    let new = sync_conflicts(&a).unwrap();
    assert_eq!(new.len(), 1);
    for db in [&b, &c] {
        let other = sync_conflicts(db).unwrap();
        assert_eq!(other[0].conflict_id, new[0].conflict_id);
        assert_eq!(other[0].branch_a, new[0].branch_a);
        assert_eq!(other[0].branch_b, new[0].branch_b);
    }
    resolve_sync_conflict(&mut a, &new[0].conflict_id, new[0].branch_a.value.clone()).unwrap();
    for db in [&mut b, &mut c] {
        apply_sync_operations(db, &sync_outbox(&a).unwrap(), "final").unwrap();
        assert!(sync_conflicts(db).unwrap().is_empty());
        assert_eq!(
            get_grammar(
                db,
                sync_local_id(db, wire::EntityKind::Grammar, &sid)
                    .unwrap()
                    .unwrap()
            )
            .unwrap()
            .body,
            get_grammar(&a, n.id).unwrap().body
        );
    }
}

#[test]
fn concurrent_grammar_answers_lock_actual_card_and_resolution_keeps_saved_answer() {
    let mut a = replica();
    let mut b = replica();
    let n = card_note(&a, "seed", "Question branches");
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let sid = sync_identity(&a, wire::EntityKind::Grammar, n.id)
        .unwrap()
        .sync_id;
    for (db, label) in [(&a, "a"), (&b, "b")] {
        let id = sync_local_id(db, wire::EntityKind::Grammar, &sid)
            .unwrap()
            .unwrap();
        let record = get_grammar(db, id).unwrap();
        save_grammar_card(
            db,
            &GrammarCardRequest {
                operation: label.into(),
                id,
                revision: record.revision,
                question: "Question".into(),
                answer: label.into(),
            },
            200,
        )
        .unwrap();
    }
    apply_sync_operations(
        &mut a,
        &sync_outbox(&b).unwrap(),
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "cccccccccccccccccccccccccccccccc",
    )
    .unwrap();
    assert_eq!(
        review_availability(&a, n.card.unwrap().id, 1_800_000_100, "UTC")
            .unwrap()
            .reason
            .as_deref(),
        Some("sync_conflict")
    );
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    resolve_sync_conflict(
        &mut a,
        &conflict.conflict_id,
        conflict.branch_b.value.clone(),
    )
    .unwrap();
    apply_sync_operations(
        &mut b,
        &sync_outbox(&a).unwrap(),
        "dddddddddddddddddddddddddddddddd",
    )
    .unwrap();
    let bid = sync_local_id(&b, wire::EntityKind::Grammar, &sid)
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(get_grammar(&a, n.id).unwrap().card).unwrap(),
        serde_json::to_value(get_grammar(&b, bid).unwrap().card).unwrap()
    );
}

#[test]
fn merged_card_alias_history_survives_backup_restore() {
    let mut a = replica();
    let n = note(&a, "shared-note", "Independent cards");
    let mut b = checkpoint_copy(&mut a);
    for (db, op) in [(&mut a, "a"), (&mut b, "b")] {
        let old = get_grammar(db, n.id).unwrap();
        let saved = save_grammar_card(
            db,
            &GrammarCardRequest {
                operation: format!("{op}-card"),
                id: old.id,
                revision: old.revision,
                question: "Question ?".into(),
                answer: "Réponse".into(),
            },
            1_800_000_000,
        )
        .unwrap();
        rate(
            db,
            saved.record.card.unwrap().id,
            &format!("{op}-rating"),
            Rating::Good,
            1_800_000_100,
        );
    }
    let aa = sync_outbox(&a).unwrap();
    let bb = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &bb, "b-cards").unwrap();
    apply_sync_operations(&mut b, &aa, "a-cards").unwrap();
    let mut retained_alias_history = false;
    for db in [&mut a, &mut b] {
        let card = get_grammar(db, n.id).unwrap().card.unwrap().id;
        let sid = sync_identity(db, wire::EntityKind::Card, card)
            .unwrap()
            .sync_id;
        let history = sync_card_history(db, &sid).unwrap();
        assert_eq!(history.len(), 2);
        retained_alias_history |= history
            .iter()
            .any(|r| matches!(r, wire::SnapshotRecord::Rating(r) if r.card_sync_id != sid));
        let mut restored = backup_copy(db);
        assert_eq!(sync_card_history(&restored, &sid).unwrap(), history);
        let conflicts = sync_conflicts(&restored).unwrap();
        if let Some(conflict) = conflicts.first() {
            let selected = history
                .iter()
                .find_map(|r| match r {
                    wire::SnapshotRecord::Rating(r) if r.active => Some(r.op_id.clone()),
                    _ => None,
                })
                .unwrap();
            resolve_sync_conflict_branch(&mut restored, &conflict.conflict_id, &selected).unwrap();
        }
        rate(
            &mut restored,
            card,
            "after-restore",
            Rating::Good,
            1_800_086_500,
        );
        assert_eq!(sync_card_history(&restored, &sid).unwrap().len(), 3);
    }
    assert!(retained_alias_history);
}

#[test]
fn rating_before_identity_merge_and_undo_after_merge_survive_backup_restore() {
    let mut a = replica();
    let n = note(&a, "shared-note", "Undo across card identity merge");
    let mut b = checkpoint_copy(&mut a);
    let mut cards = Vec::new();
    for (db, operation) in [(&mut a, "a-card"), (&mut b, "b-card")] {
        let old = get_grammar(db, n.id).unwrap();
        let saved = save_grammar_card(
            db,
            &GrammarCardRequest {
                operation: operation.into(),
                id: old.id,
                revision: old.revision,
                question: "Question ?".into(),
                answer: "Réponse".into(),
            },
            1_800_000_000,
        )
        .unwrap();
        let card = saved.record.card.unwrap().id;
        let sid = sync_identity(db, wire::EntityKind::Card, card)
            .unwrap()
            .sync_id;
        cards.push((card, sid));
    }
    assert_ne!(cards[0].1, cards[1].1);
    let (rated, other, card, old_sid) = if cards[0].1 > cards[1].1 {
        (&mut a, &b, cards[0].0, &cards[0].1)
    } else {
        (&mut b, &a, cards[1].0, &cards[1].1)
    };
    rate(
        rated,
        card,
        "before-merge-rating",
        Rating::Good,
        1_800_000_100,
    );
    apply_sync_operations(rated, &sync_outbox(other).unwrap(), "merge-card-identities").unwrap();
    let canonical = sync_identity(rated, wire::EntityKind::Card, card)
        .unwrap()
        .sync_id;
    assert_ne!(&canonical, old_sid);
    assert!(sync_conflicts(rated).unwrap().is_empty());
    undo_rating(rated, "after-merge-undo", "before-merge-rating").unwrap();
    let history = sync_card_history(rated, &canonical).unwrap();
    assert_eq!(history.len(), 2);
    let rating = history
        .iter()
        .find_map(|r| match r {
            wire::SnapshotRecord::Rating(r) => Some(r),
            _ => None,
        })
        .unwrap();
    let undo = history
        .iter()
        .find_map(|r| match r {
            wire::SnapshotRecord::Undo(u) => Some(u),
            _ => None,
        })
        .unwrap();
    assert_eq!(&rating.card_sync_id, old_sid);
    assert_eq!(undo.card_sync_id, canonical);
    assert_eq!(undo.undo.rating_op_id, rating.op_id);
    assert!(!rating.active);
    let expected = serde_json::to_value(review_progress(rated, card).unwrap().card).unwrap();
    let mut restored = backup_copy(rated);
    assert_eq!(sync_card_history(&restored, &canonical).unwrap(), history);
    assert_eq!(
        serde_json::to_value(review_progress(&restored, card).unwrap().card).unwrap(),
        expected
    );
    undo_rating(&mut restored, "after-merge-undo", "before-merge-rating").unwrap();
    assert_eq!(sync_card_history(&restored, &canonical).unwrap(), history);
    rate(
        &mut restored,
        card,
        "after-restored-undo",
        Rating::Good,
        1_800_000_200,
    );
    assert_eq!(sync_card_history(&restored, &canonical).unwrap().len(), 3);
}

#[test]
fn backup_undo_rejects_different_cards_and_missing_ratings() {
    let mut db = replica();
    let n = card_note(&db, "rated-note", "Rated card");
    let card = n.card.unwrap().id;
    rate(&mut db, card, "rating", Rating::Good, 1_800_000_100);
    undo_rating(&mut db, "undo", "rating").unwrap();
    let other = card_note(&db, "other-note", "Different card");
    let other_sid = sync_identity(&db, wire::EntityKind::Card, other.card.unwrap().id)
        .unwrap()
        .sync_id;
    for different_card in [true, false] {
        let mut snapshot = export_learning_snapshot(&mut db, 1_800_000_200).unwrap();
        let undo = snapshot
            .sync_learning
            .as_mut()
            .unwrap()
            .history
            .iter_mut()
            .find_map(|h| match &mut h.record {
                wire::SnapshotRecord::Undo(u) => Some(u),
                _ => None,
            })
            .unwrap();
        if different_card {
            undo.card_sync_id = other_sid.clone();
        } else {
            undo.undo.rating_op_id = "ffffffffffffffffffffffffffffffff".into();
        }
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let error = read_learning_snapshot(bytes.as_slice(), 1_800_000_200)
            .err()
            .expect("invalid undo must fail");
        assert!(
            error
                .to_string()
                .contains("Committed undo references a missing or different card rating"),
            "{error}"
        );
    }
}
