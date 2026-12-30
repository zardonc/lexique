use lexique_sync::{Counter, SettingsClock, merge};

fn note(id: &str, parent: Option<&str>, body: &str) -> lexique_sync::OplogRecord {
    use lexique_sync::*;
    OplogRecord {
        protocol_version: 1,
        dataset_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        epoch: 1,
        replica_id: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
        seq: Counter(1),
        op_id: id.into(),
        tx_group_id: id.into(),
        entity: Some(EntityIdentity {
            entity_kind: EntityKind::Grammar,
            sync_id: "cccccccccccccccccccccccccccccccc".into(),
            generation: Counter(1),
            parent_op_id: parent.map(str::to_owned),
        }),
        created_at: "2026-12-19T00:00:00Z".into(),
        operation: Operation::GrammarUpsert(GrammarContent {
            title: "Temps".into(),
            body: body.into(),
            created_at: Timestamp(1_800_000_000),
            updated_at: Timestamp(1_800_000_100),
        }),
    }
}

#[test]
fn field_clock_uses_time_then_counter_then_replica_without_equal_overwrite() {
    let clock = |ms, counter, replica: &str| SettingsClock {
        hlc_ms: Counter(ms),
        hlc_counter: Counter(counter),
        replica_id: replica.into(),
    };
    let saved = clock(100, 2, "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
    assert!(merge::scheduling_wins(
        &clock(101, 0, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
        &saved
    ));
    assert!(merge::scheduling_wins(
        &clock(100, 3, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
        &saved
    ));
    assert!(merge::scheduling_wins(
        &clock(100, 2, "ffffffffffffffffffffffffffffffff"),
        &saved
    ));
    assert!(!merge::scheduling_wins(&saved, &saved));
    assert!(!merge::scheduling_wins(
        &clock(99, 99, "ffffffffffffffffffffffffffffffff"),
        &saved
    ));
}

#[test]
fn concurrent_notes_retain_the_common_base_and_ignore_ancestor_replay() {
    let base = note("base", None, "Base text");
    let local = note("left", Some("base"), "Left text");
    let remote = note("right", Some("base"), "Right text");
    let mut context = merge::MergeContext::default();
    for op in [&base, &local] {
        context.operations.insert(op.op_id.clone(), op.clone());
    }
    let mut identity = local.entity.clone().unwrap();
    identity.parent_op_id = Some("left".into());
    let decision = merge::detect_conflict(
        &context,
        &remote,
        Some(&identity),
        std::slice::from_ref(&local),
    )
    .unwrap();
    assert!(decision.blocked);
    assert_eq!(decision.conflicts.len(), 1);
    let conflict = &decision.conflicts[0];
    assert_eq!(
        conflict.conflict_kind,
        lexique_sync::ConflictKind::NoteContent
    );
    assert_eq!(conflict.base, merge::value(&base.operation));
    assert_eq!(conflict.branch_a.op_ids, ["left"]);
    assert_eq!(conflict.branch_b.op_ids, ["right"]);
    assert_eq!(
        conflict.branch_b.value,
        merge::value(&remote.operation).unwrap()
    );
    let replay = merge::detect_conflict(&context, &base, Some(&identity), &[local]).unwrap();
    assert!(replay.blocked);
    assert!(replay.conflicts.is_empty());
}

#[test]
fn deletion_preserves_a_late_edit_but_not_a_known_ancestor() {
    use lexique_sync::*;
    let base = note("base", None, "Base text");
    let late = note("late", Some("base"), "Keep offline text");
    let mut deletion = note("delete", Some("base"), "");
    deletion.operation = Operation::GrammarDelete(DeleteRecord {
        deleted_at: Timestamp(1_800_000_200),
        retained_review_usage: vec![],
        deleted_grammar_operations: vec![],
    });
    let mut context = merge::MergeContext::default();
    for op in [&base, &deletion] {
        context.operations.insert(op.op_id.clone(), op.clone());
    }
    let e = late.entity.as_ref().unwrap();
    let conflict = merge::deleted_conflict(
        &context,
        e,
        &late.op_id,
        merge::value(&late.operation).unwrap(),
        "delete",
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        conflict.branch_a.value,
        ConflictValue::Deleted(EntityKind::Grammar)
    );
    assert_eq!(
        conflict.branch_b.value,
        merge::value(&late.operation).unwrap()
    );
    assert!(
        merge::deleted_conflict(
            &context,
            e,
            &base.op_id,
            merge::value(&base.operation).unwrap(),
            "delete"
        )
        .unwrap()
        .is_none()
    );
    assert!(merge::deletion_blocks(Counter(1), Some(Counter(1))));
    assert!(merge::deletion_blocks(Counter(1), Some(Counter(2))));
    assert!(!merge::deletion_blocks(Counter(2), Some(Counter(1))));
}

#[test]
fn equal_saved_schedules_require_an_explicit_history_branch() {
    use lexique_sync::*;
    let state = CardState {
        phase: Phase::New,
        memory: None,
        last_review_at: None,
        due_at: None,
    };
    let mut e = note("card", None, "").entity.unwrap();
    e.entity_kind = EntityKind::Card;
    let c = merge::make_conflict(
        &e,
        ConflictKind::CardProgress,
        None,
        ConflictBranch {
            op_ids: vec!["left-rating".into(), "common-rating".into()],
            value: ConflictValue::CardProgress(state.clone()),
        },
        ConflictBranch {
            op_ids: vec!["right-rating".into(), "common-rating".into()],
            value: ConflictValue::CardProgress(state.clone()),
        },
    )
    .unwrap();
    let mut r = ResolveConflict {
        conflict_id: c.conflict_id.clone(),
        branch_a_op_ids: c.branch_a.op_ids.clone(),
        branch_b_op_ids: c.branch_b.op_ids.clone(),
        result: ConflictValue::CardProgress(state.clone()),
        selected_branch: None,
    };
    assert!(merge::resolution(&c, &r, false).is_err());
    r.selected_branch = Some("right-rating".into());
    let merge::Resolution::CardProgress {
        state: saved,
        branch,
    } = merge::resolution(&c, &r, false).unwrap()
    else {
        panic!("card resolution");
    };
    assert_eq!(saved, state);
    assert_eq!(branch.op_ids, ["right-rating", "common-rating"]);
    r.selected_branch = Some("common-rating".into());
    assert!(merge::resolution(&c, &r, false).is_err());
}

#[test]
fn undo_requires_a_saved_rating_on_the_target_card() {
    use lexique_sync::*;
    let operation = Operation::CardUndo(UndoCard {
        rating_op_id: "rating".into(),
        restored_state: CardState {
            phase: Phase::New,
            memory: None,
            last_review_at: None,
            due_at: None,
        },
        undone_at: Timestamp(1_800_000_200),
    });
    let mut facts = merge::ApplyFacts {
        local: Some(42),
        ..Default::default()
    };
    assert_eq!(
        merge::plan_operation(&operation, &facts).unwrap_err(),
        "Undo references a missing rating"
    );
    facts.rating_ids.push("rating".into());
    assert_eq!(
        merge::plan_operation(&operation, &facts).unwrap(),
        merge::ApplyPlan::Undo(42)
    );
}

#[test]
fn selected_checkpoint_history_survives_without_operation_bodies() {
    let mut context = merge::MergeContext::default();
    context.baseline_history.insert(
        "checkpoint-head".into(),
        vec!["first-rating".into(), "second-rating".into()],
    );
    assert_eq!(
        merge::active_history(&context, "checkpoint-head").unwrap(),
        ["checkpoint-head", "first-rating", "second-rating"]
    );
}

#[test]
fn history_projection_orders_inactive_ratings_deterministically() {
    use lexique_sync::*;
    let rows = ["rating-z", "rating-a"].map(|id| {
        SnapshotRecord::Undo(SnapshotUndo {
            op_id: format!("undo-{id}"),
            replica_id: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            seq: Counter(1),
            card_sync_id: "cccccccccccccccccccccccccccccccc".into(),
            parent_op_id: Some(id.into()),
            active: true,
            undo: UndoCard {
                rating_op_id: id.into(),
                restored_state: CardState {
                    phase: Phase::New,
                    memory: None,
                    last_review_at: None,
                    due_at: None,
                },
                undone_at: Timestamp(1_800_000_200),
            },
        })
    });
    assert_eq!(
        merge::project_history(&rows).inactive_ratings,
        ["rating-a", "rating-z"]
    );
}
