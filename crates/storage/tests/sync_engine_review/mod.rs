use super::*;

#[test]
fn checkpoint_sequential_rating_catchup_has_no_conflict() {
    let mut a = replica();
    let n = card_note(&a, "initial", "Sequential rating");
    let card = n.card.unwrap().id;
    rate(&mut a, card, "first-rating", Rating::Good, 1_800_000_100);
    let mut b = checkpoint_copy(&mut a);
    rate(&mut a, card, "second-rating", Rating::Good, 1_800_086_500);
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    assert!(sync_conflicts(&b).unwrap().is_empty());
    assert_eq!(
        serde_json::to_value(review_progress(&b, card).unwrap().card).unwrap(),
        serde_json::to_value(review_progress(&a, card).unwrap().card).unwrap(),
    );
}

#[test]
fn checkpoint_resume_clears_shared_pause() {
    let mut a = replica();
    let n = card_note(&a, "initial", "Resume through checkpoint");
    set_review_paused(&mut a, n.id, true).unwrap();
    let mut b = checkpoint_copy(&mut a);
    assert!(review_paused(&b, n.id).unwrap());
    set_review_paused(&mut a, n.id, false).unwrap();
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    assert!(!review_paused(&b, n.id).unwrap());
}

#[test]
fn deleted_cardless_note_accepts_concurrent_first_card_batch() {
    let mut a = replica();
    let n = note(&a, "initial", "Deleted before first card");
    assert!(n.card.is_none());
    let b = checkpoint_copy(&mut a);
    delete_grammar(&a, n.id, n.revision).unwrap();
    let old = get_grammar(&b, n.id).unwrap();
    save_grammar_card(
        &b,
        &GrammarCardRequest {
            operation: "concurrent-first-card".into(),
            id: old.id,
            revision: old.revision,
            question: "Question ?".into(),
            answer: "Réponse".into(),
        },
        1_800_000_100,
    )
    .unwrap();
    let incoming = sync_outbox(&b).unwrap();
    assert!(!incoming.is_empty());
    apply_sync_operations(&mut a, &incoming, "concurrent-first-card").unwrap();
    assert!(get_grammar(&a, n.id).is_err());
}

#[test]
fn checkpoint_deletion_preserves_unseen_local_edit_conflict() {
    for paused in [false, true] {
        let mut a = replica();
        let n = card_note(&a, "initial", "Deleted with unseen edit");
        let mut b = checkpoint_copy(&mut a);
        edit(&b, n.id, "unseen-local-edit", "Keep this offline edit");
        if paused {
            set_review_paused(&mut b, n.id, true).unwrap();
        }
        delete_grammar(&a, n.id, n.revision).unwrap();
        reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
        assert!(!sync_conflicts(&b).unwrap().is_empty());
    }
}

#[test]
fn older_checkpoint_keeps_local_rating_descendant() {
    let mut a = replica();
    let n = card_note(&a, "initial", "Local descendant");
    let card = n.card.unwrap().id;
    rate(&mut a, card, "first-rating", Rating::Good, 1_800_000_100);
    let mut b = checkpoint_copy(&mut a);
    rate(&mut b, card, "local-rating", Rating::Easy, 1_800_086_500);
    let before = review_progress(&b, card).unwrap().card;
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    assert!(sync_conflicts(&b).unwrap().is_empty());
    assert_eq!(
        serde_json::to_value(review_progress(&b, card).unwrap().card).unwrap(),
        serde_json::to_value(before).unwrap()
    );
}

#[test]
fn checkpoint_sequential_undo_updates_history_and_quota() {
    let mut a = replica();
    let n = card_note(&a, "initial", "Sequential undo");
    let card = n.card.unwrap().id;
    rate(&mut a, card, "first-rating", Rating::Good, 1_800_000_100);
    let mut b = checkpoint_copy(&mut a);
    undo_rating(&mut a, "undo", "first-rating").unwrap();
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    assert!(sync_conflicts(&b).unwrap().is_empty());
    assert_eq!(
        serde_json::to_value(review_progress(&b, card).unwrap().card).unwrap(),
        serde_json::to_value(review_progress(&a, card).unwrap().card).unwrap()
    );
    let sid = sync_identity(&a, wire::EntityKind::Card, card)
        .unwrap()
        .sync_id;
    assert_eq!(
        sync_card_history(&b, &sid).unwrap(),
        sync_card_history(&a, &sid).unwrap()
    );
    assert_eq!(
        b.query_row(
            "SELECT COUNT(*) FROM review_ratings WHERE undo_operation IS NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn checkpoint_concurrent_ratings_keep_both_branches() {
    let mut a = replica();
    let n = card_note(&a, "initial", "Concurrent ratings");
    let card = n.card.unwrap().id;
    rate(&mut a, card, "first-rating", Rating::Good, 1_800_000_100);
    let mut b = checkpoint_copy(&mut a);
    rate(&mut a, card, "remote-rating", Rating::Good, 1_800_086_500);
    rate(&mut b, card, "local-rating", Rating::Easy, 1_800_086_501);
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    let conflict = sync_conflicts(&b).unwrap().remove(0);
    assert_eq!(conflict.conflict_kind, wire::ConflictKind::CardProgress);
    let sid = sync_identity(&a, wire::EntityKind::Card, card)
        .unwrap()
        .sync_id;
    assert_eq!(sync_card_history(&b, &sid).unwrap().len(), 3);
}

#[test]
fn older_checkpoint_keeps_pending_local_pause() {
    let mut a = replica();
    let n = card_note(&a, "initial", "Local pause");
    let mut b = checkpoint_copy(&mut a);
    set_review_paused(&mut b, n.id, true).unwrap();
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    assert!(review_paused(&b, n.id).unwrap());
}

#[test]
fn checkpoint_deletion_of_shared_note_has_no_edit_conflict() {
    let mut a = replica();
    let n = note(&a, "initial", "Shared deletion");
    let mut b = checkpoint_copy(&mut a);
    delete_grammar(&a, n.id, n.revision).unwrap();
    reconcile_sync_checkpoint(&mut b, checkpoint(&mut a)).unwrap();
    assert!(sync_conflicts(&b).unwrap().is_empty());
    assert!(get_grammar(&b, n.id).is_err());
}

#[test]
fn deleted_owner_retains_late_first_card_ratings_and_undo() {
    for checkpointed in [false, true] {
        for undone in [false, true] {
            let mut a = replica();
            let n = note(&a, "initial", "Late first card rating");
            let mut b = checkpoint_copy(&mut a);
            delete_grammar(&a, n.id, n.revision).unwrap();
            let card = save_grammar_card(
                &b,
                &GrammarCardRequest {
                    operation: "first-card".into(),
                    id: n.id,
                    revision: n.revision,
                    question: "Question ?".into(),
                    answer: "Réponse".into(),
                },
                1_800_000_100,
            )
            .unwrap()
            .record
            .card
            .unwrap()
            .id;
            rate(&mut b, card, "late-rating", Rating::Good, 1_800_000_101);
            if undone {
                undo_rating(&mut b, "late-undo", "late-rating").unwrap();
            }
            let sid = sync_identity(&b, wire::EntityKind::Card, card)
                .unwrap()
                .sync_id;
            if checkpointed {
                reconcile_sync_checkpoint(&mut a, checkpoint(&mut b)).unwrap();
            } else {
                apply_sync_operations(&mut a, &sync_outbox(&b).unwrap(), "late-first-card")
                    .unwrap();
            }
            assert!(get_grammar(&a, n.id).is_err());
            assert!(
                sync_local_id(&a, wire::EntityKind::Card, &sid)
                    .unwrap()
                    .is_none()
            );
            let history = sync_card_history(&a, &sid).unwrap();
            assert_eq!(history.len(), if undone { 2 } else { 1 });
            assert!(history.iter().all(|row| match row {
                wire::SnapshotRecord::Rating(r) => !r.active,
                wire::SnapshotRecord::Undo(r) => !r.active,
                _ => false,
            }));
            let used: i64 = a
                .query_row(
                    "SELECT COALESCE(SUM(new_cards),0) FROM retained_review_usage",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(
                used,
                if undone { 0 } else { 1 },
                "checkpointed={checkpointed}"
            );
        }
    }
}

#[test]
fn first_card_with_unknown_owner_still_rejects_batch() {
    let a = replica();
    let n = card_note(&a, "initial", "Missing owner");
    let mut incoming = sync_outbox(&a)
        .unwrap()
        .into_iter()
        .find(|op| matches!(op.operation, wire::Operation::CardEnsure(_)))
        .unwrap();
    incoming.seq = wire::Counter(1);
    if let wire::Operation::CardEnsure(ref mut card) = incoming.operation {
        card.record_sync_id = "ffffffffffffffffffffffffffffffff".into();
    }
    let mut b = replica();
    bind_sync_dataset(&mut b, &sync_state(&a).unwrap().dataset_id, 1).unwrap();
    assert!(apply_sync_operations(&mut b, &[incoming], "missing-owner").is_err());
    assert!(list_grammar(&b, "", "created-asc").unwrap().is_empty());
    assert!(review_cards(&b, n.id).unwrap().is_empty());
}

#[test]
fn checkpoint_resolved_descendant_keeps_its_selected_history() {
    let mut a = replica();
    let n = card_note(&a, "initial", "Resolved descendant");
    let card = n.card.unwrap().id;
    rate(&mut a, card, "first-rating", Rating::Good, 1_800_000_100);
    let mut idle = checkpoint_copy(&mut a);
    let mut competing = checkpoint_copy(&mut a);
    rate(&mut a, card, "chosen-rating", Rating::Good, 1_800_086_500);
    let chosen = sync_outbox(&a).unwrap().last().unwrap().op_id.clone();
    rate(
        &mut competing,
        card,
        "competing-rating",
        Rating::Easy,
        1_800_086_501,
    );
    apply_sync_operations(
        &mut a,
        &sync_outbox(&competing).unwrap(),
        "competing-rating",
    )
    .unwrap();
    let conflict = sync_conflicts(&a).unwrap().remove(0);
    resolve_sync_conflict_branch(&mut a, &conflict.conflict_id, &chosen).unwrap();
    reconcile_sync_checkpoint(&mut idle, checkpoint(&mut a)).unwrap();
    assert!(sync_conflicts(&idle).unwrap().is_empty());
    assert_eq!(
        serde_json::to_value(review_progress(&idle, card).unwrap().card).unwrap(),
        serde_json::to_value(review_progress(&a, card).unwrap().card).unwrap()
    );
    let sid = sync_identity(&a, wire::EntityKind::Card, card)
        .unwrap()
        .sync_id;
    assert_eq!(
        sync_card_history(&idle, &sid).unwrap(),
        sync_card_history(&a, &sid).unwrap()
    );
}
