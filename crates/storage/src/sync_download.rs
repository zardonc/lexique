use crate::SyncError;
use lexique_sync as wire;

pub(crate) enum ReadResult<T> {
    Complete(T),
    Incomplete(String),
    Invalid(String),
}

pub(crate) async fn read_manifest<R: wire::RemoteSyncStore>(
    remote: &R,
    path: &str,
    metadata: &wire::DatasetMetadata,
    verified: bool,
) -> Result<ReadResult<wire::CommitManifest>, SyncError<R::Error>> {
    let bytes = remote
        .get(path, wire::MAX_LINE_BYTES + 1)
        .await
        .map_err(SyncError::Remote)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let decoded = if value.get("checkpoint").is_some() {
        wire::decode_current_json::<wire::MembershipTransition>(bytes.as_slice())
            .map(|m| m.checkpoint)
    } else {
        wire::decode_current_json(bytes.as_slice())
    };
    let manifest: wire::CommitManifest = match decoded {
        Ok(manifest) => manifest,
        Err(wire::ProtocolError::Json(error)) if error.is_eof() => {
            return Ok(if verified {
                ReadResult::Invalid(format!("Verified manifest {path} was truncated"))
            } else {
                ReadResult::Incomplete(format!("Waiting for complete {path}"))
            });
        }
        Err(error) => return Err(error.into()),
    };
    if path != format!("commits/{}.json", manifest.commit_id)
        || manifest.dataset_id != metadata.dataset_id
    {
        return Ok(ReadResult::Invalid(format!("Invalid remote commit {path}")));
    }
    Ok(ReadResult::Complete(manifest))
}

pub(crate) async fn read_objects<R: wire::RemoteSyncStore>(
    remote: &R,
    manifest: &wire::CommitManifest,
    inventory: &[wire::RemoteObject],
    verified: bool,
) -> Result<ReadResult<Vec<Vec<u8>>>, SyncError<R::Error>> {
    let mut objects = Vec::new();
    for descriptor in &manifest.objects {
        if !inventory
            .iter()
            .any(|object| object.path == descriptor.path)
        {
            return Ok(if verified {
                ReadResult::Invalid(format!("Remote object {} was deleted", descriptor.path))
            } else {
                ReadResult::Incomplete(format!("Waiting for {}", descriptor.path))
            });
        }
        let bytes = remote
            .get(&descriptor.path, wire::object_limit(descriptor.role))
            .await
            .map_err(SyncError::Remote)?;
        if bytes.len() < descriptor.bytes as usize && !verified {
            return Ok(ReadResult::Incomplete(format!(
                "Waiting for complete {}",
                descriptor.path
            )));
        }
        if let Err(error) = wire::verify_object(descriptor, &bytes) {
            return Ok(ReadResult::Invalid(format!("{}: {error}", descriptor.path)));
        }
        objects.push(bytes);
    }
    Ok(ReadResult::Complete(objects))
}
