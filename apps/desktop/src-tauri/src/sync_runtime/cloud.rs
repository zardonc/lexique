use super::drive::{DurableDrive, DurableError, retain_anomaly};
use crate::{
    google_drive::{DatasetDiscovery, DatasetRoot, DriveError, GoogleDriveStore, OAuth},
    onedrive,
};
use lexique_sync::{self as wire, RemoteSyncStore};
use std::{path::PathBuf, sync::Arc};

pub(crate) enum NativeOAuth {
    Google(Arc<OAuth>),
    OneDrive(Arc<onedrive::OAuth>),
}
impl NativeOAuth {
    pub(super) async fn authorize(&self) -> Result<(), DriveError> {
        match self {
            Self::Google(oauth) => {
                let pending = oauth.begin().await?;
                pending.open_browser().await?;
                oauth.finish(pending).await
            }
            Self::OneDrive(oauth) => {
                let pending = oauth.begin().await?;
                pending.open_browser().await?;
                oauth.finish(pending).await
            }
        }
    }
    pub(super) async fn disconnect(&self) -> Result<(), DriveError> {
        match self {
            Self::Google(oauth) => oauth.disconnect().await,
            Self::OneDrive(oauth) => oauth.disconnect().await,
        }
    }
    pub(super) fn store(&self) -> NativeCloud {
        match self {
            Self::Google(oauth) => NativeCloud::Google(GoogleDriveStore::new(oauth.clone())),
            Self::OneDrive(oauth) => {
                NativeCloud::OneDrive(onedrive::OneDriveStore::new(oauth.clone()))
            }
        }
    }
}
pub(crate) enum NativeCloud {
    Google(GoogleDriveStore),
    OneDrive(onedrive::OneDriveStore),
}
impl NativeCloud {
    pub(crate) fn bind(self, folder: &str) -> Result<Self, DriveError> {
        match self {
            Self::Google(store) => store.bind(folder).map(Self::Google),
            Self::OneDrive(store) => store.bind(folder).map(Self::OneDrive),
        }
    }
    pub(crate) async fn discover_datasets(&self) -> Result<Vec<DatasetRoot>, DriveError> {
        match self {
            Self::Google(store) => store.discover_datasets().await,
            Self::OneDrive(store) => store.discover_datasets().await,
        }
    }
    pub(super) async fn discover_or_create(
        &self,
        metadata: Option<&wire::DatasetMetadata>,
    ) -> Result<DatasetDiscovery, DriveError> {
        match self {
            Self::Google(store) => store.discover_or_create(metadata).await,
            Self::OneDrive(store) => store.discover_or_create(metadata).await,
        }
    }
    pub(crate) async fn create_dataset(
        &self,
        metadata: &wire::DatasetMetadata,
    ) -> Result<DatasetRoot, DriveError> {
        match self {
            Self::Google(store) => store.create_dataset(metadata).await,
            Self::OneDrive(store) => store.create_dataset(metadata).await,
        }
    }
    pub(super) async fn account_email(&self) -> Result<String, DriveError> {
        match self {
            Self::Google(store) => store.account_email().await,
            Self::OneDrive(store) => store.account_email().await,
        }
    }
    pub(super) fn durable(self, folder: String, database: PathBuf) -> DurableCloud {
        match self {
            Self::Google(store) => DurableCloud::Google(DurableDrive {
                store,
                folder,
                database,
            }),
            Self::OneDrive(store) => DurableCloud::OneDrive { store, database },
        }
    }
}
impl RemoteSyncStore for NativeCloud {
    type Error = DriveError;
    async fn list(
        &self,
        prefix: &str,
        cursor: Option<&str>,
    ) -> Result<wire::RemotePage, Self::Error> {
        match self {
            Self::Google(store) => store.list(prefix, cursor).await,
            Self::OneDrive(store) => store.list(prefix, cursor).await,
        }
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, Self::Error> {
        match self {
            Self::Google(store) => store.get(path, max).await,
            Self::OneDrive(store) => store.get(path, max).await,
        }
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, Self::Error> {
        match self {
            Self::Google(store) => store.put_immutable(path, bytes).await,
            Self::OneDrive(store) => store.put_immutable(path, bytes).await,
        }
    }
}
pub(super) enum DurableCloud {
    Google(DurableDrive),
    OneDrive {
        store: onedrive::OneDriveStore,
        database: PathBuf,
    },
}
impl DurableCloud {
    fn retain<T>(&self, path: &str, result: Result<T, DriveError>) -> Result<T, DurableError> {
        if let Self::OneDrive { database, .. } = self
            && let Err(error @ (DriveError::Conflict | DriveError::NotFound)) = &result
        {
            retain_anomaly(
                database,
                path,
                "OneDrive immutable object differs or is missing",
            )
            .map_err(|detail| DurableError::Retention {
                cause: error.clone(),
                detail,
            })?;
        }
        result.map_err(Into::into)
    }
}
impl RemoteSyncStore for DurableCloud {
    type Error = DurableError;
    async fn list(
        &self,
        prefix: &str,
        cursor: Option<&str>,
    ) -> Result<wire::RemotePage, Self::Error> {
        match self {
            Self::Google(store) => store.list(prefix, cursor).await,
            Self::OneDrive { store, .. } => store.list(prefix, cursor).await.map_err(Into::into),
        }
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, Self::Error> {
        match self {
            Self::Google(store) => store.get(path, max).await,
            Self::OneDrive { store, .. } => self.retain(path, store.get(path, max).await),
        }
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, Self::Error> {
        match self {
            Self::Google(store) => store.put_immutable(path, bytes).await,
            Self::OneDrive { store, .. } => {
                self.retain(path, store.put_immutable(path, bytes).await)
            }
        }
    }
}
