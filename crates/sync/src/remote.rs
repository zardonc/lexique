use std::future::Future;

use crate::{Counter, ManagedDelete};

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct RemoteObject {
    pub path: String,
    /// Provider identity remains opaque to the protocol and sync engine.
    pub object_id: String,
    pub bytes: Counter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemotePage {
    pub objects: Vec<RemoteObject>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutOutcome {
    Created,
    AlreadyPresent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteOutcome {
    Deleted,
    AlreadyAbsent,
    Unsupported,
}

/// The adapter owns provider IDs, pagination, authentication and transport.
/// Paths are relative to its bound dataset. Deletion requires a validated GC proof.
pub trait RemoteSyncStore: Send + Sync {
    type Error: std::error::Error + Send + Sync + 'static;

    fn list(
        &self,
        prefix: &str,
        cursor: Option<&str>,
    ) -> impl Future<Output = Result<RemotePage, Self::Error>> + Send;

    /// Stop receiving as soon as max_bytes would be exceeded, before allocation.
    fn get(
        &self,
        path: &str,
        max_bytes: usize,
    ) -> impl Future<Output = Result<Vec<u8>, Self::Error>> + Send;

    /// AlreadyPresent requires byte equality; different existing content is an error.
    /// An uncertain result must be recovered by discovery/readback, without replacement.
    fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> impl Future<Output = Result<PutOutcome, Self::Error>> + Send;

    /// Verify dataset ownership and exact managed content; 404 is idempotent success.
    /// Unsupported adapters retain the durable plan instead of simulating deletion.
    fn delete(
        &self,
        _object: &ManagedDelete,
    ) -> impl Future<Output = Result<DeleteOutcome, Self::Error>> + Send {
        async { Ok(DeleteOutcome::Unsupported) }
    }
    fn supports_delete(&self) -> bool {
        false
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncProvider {
    GoogleDrive,
    #[serde(rename = "onedrive")]
    OneDrive,
}

impl SyncProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GoogleDrive => "google_drive",
            Self::OneDrive => "onedrive",
        }
    }
}
