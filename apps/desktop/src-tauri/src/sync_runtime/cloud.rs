use super::drive::{DurableDrive, DurableError, retain_anomaly};
use crate::{
    cloud_dataset::{DatasetDiscovery, DatasetRoot},
    cloud_error::CloudError,
    google_drive::{GoogleDriveStore, OAuth},
    onedrive,
};
use lexique_sync::{self as wire, RemoteSyncStore};
use std::{path::PathBuf, sync::Arc};

pub(crate) enum NativeOAuth {
    Google(Arc<OAuth>),
    OneDrive(Arc<onedrive::OAuth>),
}
impl NativeOAuth {
    pub(super) async fn authorize(&self) -> Result<(), CloudError> {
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
    pub(super) async fn disconnect(&self) -> Result<(), CloudError> {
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
    pub(crate) fn bind(self, folder: &str) -> Result<Self, CloudError> {
        match self {
            Self::Google(store) => store.bind(folder).map(Self::Google),
            Self::OneDrive(store) => store.bind(folder).map(Self::OneDrive),
        }
    }
    pub(crate) async fn discover_datasets(&self) -> Result<Vec<DatasetRoot>, CloudError> {
        match self {
            Self::Google(store) => store.discover_datasets().await,
            Self::OneDrive(store) => store.discover_datasets().await,
        }
    }
    pub(super) async fn discover_or_create(
        &self,
        metadata: Option<&wire::DatasetMetadata>,
    ) -> Result<DatasetDiscovery, CloudError> {
        match self {
            Self::Google(store) => store.discover_or_create(metadata).await,
            Self::OneDrive(store) => store.discover_or_create(metadata).await,
        }
    }
    pub(crate) async fn create_dataset(
        &self,
        metadata: &wire::DatasetMetadata,
    ) -> Result<DatasetRoot, CloudError> {
        match self {
            Self::Google(store) => store.create_dataset(metadata).await,
            Self::OneDrive(store) => store.create_dataset(metadata).await,
        }
    }
    pub(super) async fn account_email(&self) -> Result<String, CloudError> {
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
            Self::OneDrive(store) => DurableCloud::OneDrive {
                store,
                folder,
                database,
            },
        }
    }
}
impl RemoteSyncStore for NativeCloud {
    type Error = CloudError;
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
    fn supports_delete(&self) -> bool {
        true
    }
    async fn delete(
        &self,
        object: &wire::ManagedDelete,
    ) -> Result<wire::DeleteOutcome, Self::Error> {
        match self {
            Self::Google(store) => store.delete(object).await,
            Self::OneDrive(store) => store.delete(object).await,
        }
    }
}
pub(super) enum DurableCloud {
    Google(DurableDrive),
    OneDrive {
        store: onedrive::OneDriveStore,
        folder: String,
        database: PathBuf,
    },
}
impl DurableCloud {
    fn retain<T>(&self, path: &str, result: Result<T, CloudError>) -> Result<T, DurableError> {
        if let Self::OneDrive { database, .. } = self
            && let Err(error @ (CloudError::Conflict | CloudError::NotFound)) = &result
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
    fn supports_delete(&self) -> bool {
        true
    }
    async fn delete(
        &self,
        object: &wire::ManagedDelete,
    ) -> Result<wire::DeleteOutcome, Self::Error> {
        match self {
            Self::Google(store) => store.delete(object).await,
            Self::OneDrive { store, .. } => store.delete(object).await.map_err(Into::into),
        }
    }
    async fn list(
        &self,
        prefix: &str,
        cursor: Option<&str>,
    ) -> Result<wire::RemotePage, Self::Error> {
        match self {
            Self::Google(store) => store.list(prefix, cursor).await,
            Self::OneDrive {
                store,
                folder,
                database,
            } => super::onedrive::list(store, folder, database, prefix).await,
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
            Self::OneDrive {
                store,
                folder,
                database,
            } => {
                let json = super::connection::read_onedrive_upload_session(database, folder, path)
                    .map_err(DurableError::Storage)?;
                let saved: Option<onedrive::Upload> = json
                    .as_deref()
                    .map(|json| serde_json::from_str(json))
                    .transpose()
                    .map_err(|_| DurableError::Storage("Invalid OneDrive upload state".into()))?;
                let result = store
                    .put_resumable::<DurableError>(path, bytes, saved, |upload| {
                        let json = upload
                            .map(serde_json::to_string)
                            .transpose()
                            .map_err(|_| {
                                DurableError::Storage(
                                    "Could not encode OneDrive upload state".into(),
                                )
                            })?
                            .map(zeroize::Zeroizing::new);
                        super::connection::write_onedrive_upload_session(
                            database,
                            folder,
                            path,
                            json.as_deref().map(String::as_str),
                        )
                        .map_err(DurableError::Storage)
                    })
                    .await;
                match result {
                    Err(DurableError::Drive(error)) => self.retain(path, Err(error)),
                    other => other,
                }
            }
        }
    }
}
