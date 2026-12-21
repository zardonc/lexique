use super::*;

pub(super) async fn download_sync_checkpoint<R: wire::RemoteSyncStore>(
    remote: &R,
) -> Result<Option<StagedSyncCheckpoint>, crate::SyncError<R::Error>> {
    let mut metadata: wire::DatasetMetadata = wire::decode_json(
        remote
            .get("dataset.json", wire::MAX_LINE_BYTES + 1)
            .await
            .map_err(crate::SyncError::Remote)?
            .as_slice(),
    )?;
    let mut checkpoints = Vec::new();
    let discovered = crate::sync_remote::list_all(remote, "").await?;
    let proofs = crate::sync_gc::replacements(remote, &discovered, &metadata.dataset_id).await?;
    let transitions = crate::sync_membership::transitions(remote, &discovered).await?;
    if let Some(member) = wire::select_membership(&metadata.dataset_id, &transitions)? {
        metadata.epoch = member.epoch;
    }
    for object in discovered.iter().filter(|o| o.path.starts_with("commits/")) {
        if proofs.iter().any(|p| p.path() == object.path) {
            continue;
        }
        let manifest =
            match crate::sync_download::read_manifest(remote, &object.path, &metadata, false)
                .await?
            {
                crate::sync_download::ReadResult::Complete(manifest) => manifest,
                crate::sync_download::ReadResult::Incomplete(_) => continue,
                crate::sync_download::ReadResult::Invalid(detail) => {
                    return Err(invalid(&detail).into());
                }
            };
        if manifest.epoch != metadata.epoch || manifest.commit_type != wire::CommitType::Checkpoint
        {
            continue;
        }
        let objects = match crate::sync_download::read_objects(
            remote,
            &manifest,
            &discovered,
            false,
        )
        .await?
        {
            crate::sync_download::ReadResult::Complete(objects) => objects,
            crate::sync_download::ReadResult::Incomplete(_) => continue,
            crate::sync_download::ReadResult::Invalid(detail) => {
                if proofs.iter().any(|p| p.latest == manifest) {
                    continue;
                }
                return Err(invalid(&detail).into());
            }
        };
        checkpoints.push(wire::verify_checkpoint(
            &manifest,
            &objects.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        )?);
    }
    let Some(selected) = wire::select_checkpoint(&checkpoints.iter().collect::<Vec<_>>())? else {
        return Ok(None);
    };
    Ok(Some(crate::stage_sync_checkpoint(selected)?))
}

pub struct PreparedSyncReplacement {
    pub checkpoint: Option<StagedSyncCheckpoint>,
    pub report: crate::SyncReport,
    pub(crate) manifests: Vec<wire::CommitManifest>,
}

pub async fn prepare_sync_replacement<R: wire::RemoteSyncStore>(
    remote: &R,
) -> Result<PreparedSyncReplacement, crate::SyncError<R::Error>> {
    if let Some(staged) = download_sync_checkpoint(remote).await? {
        return prepare_replacement(staged, remote).await;
    }
    let cloud = Connection::open_in_memory()?;
    crate::initialize(&cloud)?;
    Ok(PreparedSyncReplacement {
        checkpoint: None,
        manifests: Vec::new(),
        report: crate::sync_remote::report(
            &cloud,
            crate::SyncStatus::WaitingForCompleteBatch,
            0,
            0,
            Some("Waiting for initial checkpoint".into()),
        )?,
    })
}

pub(super) async fn prepare_replacement<R: wire::RemoteSyncStore>(
    staged: StagedSyncCheckpoint,
    remote: &R,
) -> Result<PreparedSyncReplacement, crate::SyncError<R::Error>> {
    let mut cloud = staged.into_connection();
    let report = crate::synchronize_with_upload(&mut cloud, remote, false).await?;
    let checkpoint = if report.status == crate::SyncStatus::UpToDate {
        let id: String = cloud.query_row(
            "SELECT last_checkpoint_id FROM sync_state WHERE id=1",
            [],
            |r| r.get(0),
        )?;
        let records = crate::export_sync_checkpoint(&mut cloud, &id)?;
        Some(crate::sync_checkpoint::stage_sync_records(
            &records,
            crate::SnapshotIdentities::default(),
        )?)
    } else {
        None
    };
    let manifests = cloud
        .prepare("SELECT manifest_json FROM sync_verified_commits ORDER BY commit_id")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|json| wire::decode_current_json(json.as_bytes()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PreparedSyncReplacement {
        checkpoint,
        report,
        manifests,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncDatasetSummary {
    pub vocabulary: i64,
    pub grammar: i64,
    pub categories: i64,
    pub recent_update: Option<String>,
}

pub fn sync_dataset_summary(db: &Connection) -> Result<SyncDatasetSummary, StorageError> {
    Ok(db.query_row("SELECT
        (SELECT count(*) FROM vocabulary WHERE record_kind='vocabulary'),
        (SELECT count(*) FROM vocabulary WHERE record_kind='grammar'),
        (SELECT count(*) FROM learning_categories),
        (SELECT MAX(at) FROM (
            SELECT strftime('%Y-%m-%dT%H:%M:%fZ', updated_at/1000.0,'unixepoch') AS at FROM vocabulary
            UNION ALL SELECT strftime('%Y-%m-%dT%H:%M:%fZ', reviewed_at,'unixepoch') FROM review_ratings
            UNION ALL SELECT created_at FROM sync_outbox
            UNION ALL SELECT json_extract(record_json,?1) FROM sync_operation_records
            UNION ALL SELECT json_extract(manifest_json,?1) FROM sync_verified_commits
        ))", [sync::JSON_CREATED_AT], |r| Ok(SyncDatasetSummary { vocabulary:r.get(0)?,grammar:r.get(1)?,categories:r.get(2)?,recent_update:r.get(3)? }))?)
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncDatasetPreview {
    pub summary: SyncDatasetSummary,
    pub ready: bool,
    pub report: crate::SyncReport,
}

/// Applies verified remote data only to an isolated temporary SQLite replica; never uploads.
pub async fn preview_sync_dataset<R: wire::RemoteSyncStore>(
    remote: &R,
) -> Result<SyncDatasetPreview, crate::SyncError<R::Error>> {
    let mut staged = Connection::open_in_memory()?;
    crate::initialize(&staged)?;
    let mut report = crate::synchronize_with_upload(&mut staged, remote, false).await?;
    let checkpoint: bool = staged.query_row(
        "SELECT last_checkpoint_id IS NOT NULL FROM sync_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    let ready = checkpoint && report.status == crate::SyncStatus::UpToDate;
    if !checkpoint && report.status == crate::SyncStatus::UpToDate {
        report.status = crate::SyncStatus::WaitingForCompleteBatch;
        report.detail = Some("Waiting for initial checkpoint".into());
    }
    Ok(SyncDatasetPreview {
        summary: sync_dataset_summary(&staged)?,
        ready,
        report,
    })
}
