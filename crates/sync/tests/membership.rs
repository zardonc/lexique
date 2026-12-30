use lexique_sync::{CommitManifest, ProtocolError};

#[test]
fn upgraded_checkpoint_preserves_the_actual_v1_decoder_upgrade_boundary() {
    let mut manifest: CommitManifest =
        serde_json::from_str(include_str!("fixtures/commit.json")).unwrap();
    manifest.protocol_version = 2;
    manifest.epoch = 2;
    let bytes = lexique_sync::encode_json(&manifest).unwrap();
    assert_eq!(
        lexique_sync::decode_current_json::<CommitManifest>(bytes.as_slice()).unwrap(),
        manifest
    );
    assert!(matches!(
        lexique_sync::decode_json::<CommitManifest>(bytes.as_slice()),
        Err(ProtocolError::UnsupportedVersion(2))
    ));
}

fn transition(id: &str) -> lexique_sync::MembershipTransition {
    let mut checkpoint: CommitManifest =
        serde_json::from_str(include_str!("fixtures/commit.json")).unwrap();
    checkpoint.protocol_version = 2;
    checkpoint.epoch = 2;
    checkpoint.commit_id = id.into();
    checkpoint.commit_type = lexique_sync::CommitType::Checkpoint;
    checkpoint.objects.iter_mut().for_each(|o| {
        o.role = lexique_sync::ObjectRole::Snapshot;
        o.start_seq = None;
        o.end_seq = None;
    });
    checkpoint.covered_frontier.clear();
    lexique_sync::MembershipTransition {
        protocol_version: 2,
        dataset_id: checkpoint.dataset_id.clone(),
        epoch: 2,
        commit_id: id.into(),
        previous_epoch: 1,
        parent_transition_id: None,
        previous_frontier: Default::default(),
        active_replicas: [checkpoint.replica_id.clone()].into(),
        retired_replicas: ["22222222222222222222222222222222".into()].into(),
        checkpoint,
    }
}

#[test]
fn immutable_membership_upgrade_is_rejected_by_the_released_client_before_shape_decoding() {
    let member = transition("dddddddddddddddddddddddddddddddd");
    let bytes = lexique_sync::encode_json(&member).unwrap();
    assert!(matches!(
        lexique_sync::decode_json::<CommitManifest>(bytes.as_slice()),
        Err(ProtocolError::UnsupportedVersion(2))
    ));
    assert_eq!(
        lexique_sync::decode_current_json::<lexique_sync::MembershipTransition>(bytes.as_slice())
            .unwrap(),
        member
    );
}

#[test]
fn concurrent_membership_transitions_have_no_automatic_winner() {
    let a = transition("dddddddddddddddddddddddddddddddd");
    let b = transition("eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
    assert!(matches!(
        lexique_sync::select_membership(&a.dataset_id.clone(), &[a, b]),
        Err(ProtocolError::MembershipFork)
    ));
}
