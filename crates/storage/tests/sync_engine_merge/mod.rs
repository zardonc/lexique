use super::*;

#[test]
fn vocabulary_card_kinds_merge_independent_ratings_and_replay_once() {
    let mut a = replica();
    let word = vocabulary(&mut a, "word", "école", "Shared note");
    add_review(&mut a, word.id).unwrap();
    let mut b = checkpoint_copy(&mut a);
    let recognition = review_cards(&a, word.id)
        .unwrap()
        .into_iter()
        .find(|c| c.kind == "recognition")
        .unwrap()
        .id;
    let listening = review_cards(&b, word.id)
        .unwrap()
        .into_iter()
        .find(|c| c.kind == "listening")
        .unwrap()
        .id;
    let version = prepare_audio_version(
        &b,
        word.id,
        None,
        AudioPublicationContent {
            hash: &content_hash(b"OggS1"),
            bytes: 5,
            generated_at: Some(1_800_000_000),
        },
        0,
        1_800_000_000,
    )
    .unwrap();
    complete_audio_version(&b, &version.locator, 1_800_000_000).unwrap();
    rate(
        &mut a,
        recognition,
        "recognition-rating",
        Rating::Good,
        1_800_000_100,
    );
    rate(
        &mut b,
        listening,
        "listening-rating",
        Rating::Easy,
        1_800_000_101,
    );
    let recognition_state =
        serde_json::to_value(review_progress(&a, recognition).unwrap().card).unwrap();
    let listening_state =
        serde_json::to_value(review_progress(&b, listening).unwrap().card).unwrap();
    let a_ops = sync_outbox(&a).unwrap();
    let b_ops = sync_outbox(&b).unwrap();
    apply_sync_operations(&mut a, &b_ops, "listening").unwrap();
    apply_sync_operations(&mut b, &a_ops, "recognition").unwrap();
    for db in [&mut a, &mut b] {
        assert!(sync_conflicts(db).unwrap().is_empty());
        let restored = backup_copy(db);
        for (kind, expected) in [
            ("recognition", &recognition_state),
            ("listening", &listening_state),
        ] {
            let card = review_cards(db, word.id)
                .unwrap()
                .into_iter()
                .find(|c| c.kind == kind)
                .unwrap()
                .id;
            let sid = sync_identity(db, wire::EntityKind::Card, card)
                .unwrap()
                .sync_id;
            assert_eq!(
                serde_json::to_value(review_progress(db, card).unwrap().card).unwrap(),
                *expected
            );
            assert_eq!(sync_card_history(db, &sid).unwrap().len(), 1);
            assert_eq!(
                sync_card_history(&restored, &sid).unwrap(),
                sync_card_history(db, &sid).unwrap()
            );
        }
    }
    assert_eq!(apply_sync_operations(&mut a, &b_ops, "replay").unwrap(), 0);
    assert_eq!(apply_sync_operations(&mut b, &a_ops, "replay").unwrap(), 0);
}

#[test]
fn all_scheduling_fields_converge_on_clock_counter_and_replica_ties() {
    use wire::SchedulingSetting as S;
    let source = replica();
    set_auto_enroll(&source, true).unwrap();
    let template = sync_outbox(&source).unwrap().remove(0);
    let settings = [
        S::RetentionPercent(93),
        S::NewLimit(7),
        S::ReviewLimit(31),
        S::NewCardsIgnoreReviewLimit(true),
        S::ReviewAutoEnroll(true),
    ];
    let winner = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
    let loser = "dddddddddddddddddddddddddddddddd";
    let operations = |replica: &str, offset: u64, counter: u64, winning: bool| {
        settings
            .iter()
            .enumerate()
            .map(|(i, setting)| {
                let setting = if winning {
                    setting.clone()
                } else {
                    match setting {
                        S::RetentionPercent(_) => S::RetentionPercent(71),
                        S::NewLimit(_) => S::NewLimit(0),
                        S::ReviewLimit(_) => S::ReviewLimit(0),
                        S::NewCardsIgnoreReviewLimit(_) => S::NewCardsIgnoreReviewLimit(false),
                        S::ReviewAutoEnroll(_) => S::ReviewAutoEnroll(false),
                    }
                };
                wire::OplogRecord {
                    replica_id: replica.into(),
                    seq: wire::Counter(offset + i as u64 + 1),
                    op_id: format!(
                        "{offset:015x}{counter:x}{i:015x}{}",
                        if winning { "e" } else { "d" }
                    ),
                    operation: wire::Operation::SettingsSetScheduling(wire::SetScheduling {
                        setting,
                        clock: wire::SettingsClock {
                            hlc_ms: wire::Counter(4_000_000_000_000),
                            hlc_counter: wire::Counter(counter),
                            replica_id: replica.into(),
                        },
                    }),
                    ..template.clone()
                }
            })
            .collect::<Vec<_>>()
    };
    let high = operations(winner, 0, 2, true);
    let low = operations(loser, 0, 2, false);
    for reverse in [false, true] {
        let mut target = replica();
        bind_sync_dataset(&mut target, &template.dataset_id, 1).unwrap();
        for batch in if reverse {
            [&high, &low]
        } else {
            [&low, &high]
        } {
            apply_sync_operations(&mut target, batch, "clock-ties").unwrap();
        }
        // Equal clocks and a lower logical counter cannot overwrite the saved values.
        apply_sync_operations(&mut target, &operations(winner, 5, 2, false), "equal-clock")
            .unwrap();
        apply_sync_operations(
            &mut target,
            &operations(winner, 10, 1, false),
            "older-counter",
        )
        .unwrap();
        assert_eq!(
            review_settings(&target).unwrap(),
            ReviewSettings {
                retention_percent: 93,
                new_limit: 7,
                review_limit: 31,
                new_cards_ignore_review_limit: true,
            }
        );
        assert!(auto_enroll(&target).unwrap());
        assert!(sync_outbox(&target).unwrap().is_empty());
        assert_eq!(
            apply_sync_operations(&mut target, &high, "repeat").unwrap(),
            0
        );
    }
}
