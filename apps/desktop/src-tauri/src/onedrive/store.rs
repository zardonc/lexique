use super::OAuth;
use crate::google_drive::{DatasetDiscovery, DatasetRoot, DriveError, http};
use lexique_sync::{self as wire, RemoteSyncStore};
use reqwest::{Method, Response, Url};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::Arc};

pub(crate) const SMALL_OBJECT_LIMIT: usize = 4 * 1024 * 1024;
const ITEM_FIELDS: &str =
    "id,name,size,folder,file,parentReference,lastModifiedDateTime,@microsoft.graph.downloadUrl";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    name: String,
    #[serde(default)]
    size: u64,
    folder: Option<serde_json::Value>,
    file: Option<serde_json::Value>,
    parent_reference: Option<Parent>,
    last_modified_date_time: Option<String>,
    #[serde(rename = "@microsoft.graph.downloadUrl")]
    download_url: Option<zeroize::Zeroizing<String>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Parent {
    drive_id: Option<String>,
}
#[derive(Deserialize)]
struct Page {
    value: Vec<Item>,
    #[serde(rename = "@odata.nextLink")]
    next: Option<String>,
}
#[derive(Deserialize)]
struct Upload {
    #[serde(rename = "uploadUrl")]
    url: zeroize::Zeroizing<String>,
}

pub(crate) struct OneDriveStore {
    oauth: Arc<OAuth>,
    root: Option<String>,
    api: String,
}

impl OneDriveStore {
    pub(crate) fn new(oauth: Arc<OAuth>) -> Self {
        Self {
            oauth,
            root: None,
            api: "https://graph.microsoft.com/v1.0".into(),
        }
    }
    #[cfg(test)]
    pub(super) fn with_endpoints(mut self, base: &str) -> Self {
        self.api = format!("{base}/v1.0");
        self
    }
    pub(crate) fn bind(mut self, folder: &str) -> Result<Self, DriveError> {
        if !valid_id(folder) {
            return Err(DriveError::InvalidInput);
        }
        self.root = Some(folder.into());
        Ok(self)
    }
    fn endpoint(&self, path: &str) -> Result<Url, DriveError> {
        Url::parse(&format!("{}/{path}", self.api)).map_err(|_| DriveError::InvalidInput)
    }
    fn item_path(&self, path: &str) -> Result<String, DriveError> {
        wire::validate_relative_path(path).map_err(|_| DriveError::InvalidInput)?;
        let root = self.root.as_ref().ok_or(DriveError::InvalidInput)?;
        let mut url = Url::parse("https://path.invalid").map_err(|_| DriveError::InvalidInput)?;
        let parts: Vec<_> = path.split('/').collect();
        {
            let mut segments = url
                .path_segments_mut()
                .map_err(|_| DriveError::InvalidInput)?;
            segments.extend(["me", "drive", "items", &format!("{root}:")]);
            for (i, part) in parts.iter().enumerate() {
                if i + 1 == parts.len() {
                    segments.push(&format!("{part}:"));
                } else {
                    segments.push(part);
                }
            }
        }
        Ok(url.path().trim_start_matches('/').to_owned())
    }
    async fn request(
        &self,
        method: Method,
        url: Url,
        body: Option<serde_json::Value>,
    ) -> Result<Response, DriveError> {
        let token = self.oauth.access_token().await?;
        let mut request = self
            .oauth
            .http
            .client
            .request(method, url)
            .bearer_auth(token.as_str());
        if let Some(body) = body {
            request = request.json(&body);
        }
        self.oauth.http.send(request, true).await
    }
    async fn item(&self, path: &str) -> Result<Item, DriveError> {
        let mut url = self.endpoint(path)?;
        url.query_pairs_mut().append_pair("$select", ITEM_FIELDS);
        let response = self.request(Method::GET, url, None).await?;
        if response.status().as_u16() == 404 {
            return Err(DriveError::NotFound);
        }
        let item: Item = http::json(response).await?;
        if !valid_id(&item.id) || item.name.is_empty() {
            return Err(DriveError::InvalidResponse);
        }
        Ok(item)
    }
    async fn children(&self, id: &str) -> Result<Vec<Item>, DriveError> {
        if !valid_id(id) {
            return Err(DriveError::InvalidResponse);
        }
        let mut first = self.endpoint(&format!("me/drive/items/{id}/children"))?;
        first.query_pairs_mut().append_pair("$select", ITEM_FIELDS);
        let mut next = Some(first);
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        while let Some(url) = next {
            if !seen.insert(url.to_string()) {
                return Err(DriveError::InvalidResponse);
            }
            let page: Page = http::json(self.request(Method::GET, url, None).await?).await?;
            for item in page.value {
                if !valid_id(&item.id) || item.name.is_empty() {
                    return Err(DriveError::InvalidResponse);
                }
                items.push(item);
            }
            next = page
                .next
                .map(|url| {
                    let url = Url::parse(&url).map_err(|_| DriveError::InvalidResponse)?;
                    let base = self.endpoint("me/drive/")?;
                    if url.origin() != base.origin() || !url.path().starts_with(base.path()) {
                        return Err(DriveError::InvalidResponse);
                    }
                    Ok(url)
                })
                .transpose()?;
        }
        Ok(items)
    }
    pub(crate) async fn account_email(&self) -> Result<String, DriveError> {
        let root = self.item("me/drive/special/approot").await?;
        let id = root
            .parent_reference
            .and_then(|p| p.drive_id)
            .filter(|id| valid_id(id))
            .ok_or(DriveError::InvalidResponse)?;
        // The app-folder drive identity binds accounts without requesting User.Read.
        Ok(format!("OneDrive · {id}"))
    }
    pub(crate) async fn discover_datasets(&self) -> Result<Vec<DatasetRoot>, DriveError> {
        let app = self.item("me/drive/special/approot").await?;
        if app.folder.is_none() {
            return Err(DriveError::InvalidResponse);
        }
        let mut roots = Vec::new();
        for folder in self.children(&app.id).await? {
            if folder.folder.is_none() {
                continue;
            }
            let remote = Self {
                oauth: self.oauth.clone(),
                root: Some(folder.id.clone()),
                api: self.api.clone(),
            };
            let bytes = match remote.get("dataset.json", wire::MAX_LINE_BYTES + 1).await {
                Ok(bytes) => bytes,
                Err(DriveError::NotFound) => continue,
                Err(error) => return Err(error),
            };
            let metadata: wire::DatasetMetadata = match wire::decode_json(bytes.as_slice()) {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            roots.push(DatasetRoot {
                folder_id: folder.id,
                name: folder.name,
                dataset_id: metadata.dataset_id,
                modified_time: folder.last_modified_date_time,
            });
        }
        roots.sort_by(|a, b| a.folder_id.cmp(&b.folder_id));
        Ok(roots)
    }
    pub(crate) async fn discover_or_create(
        &self,
        metadata: Option<&wire::DatasetMetadata>,
    ) -> Result<DatasetDiscovery, DriveError> {
        let mut roots = self.discover_datasets().await?;
        match (roots.len(), metadata) {
            (0, Some(metadata)) => Ok(DatasetDiscovery::Selected {
                root: self.create_dataset(metadata).await?,
                created: true,
            }),
            (1, _) => Ok(DatasetDiscovery::Selected {
                root: roots.remove(0),
                created: false,
            }),
            _ => Ok(DatasetDiscovery::Choose(roots)),
        }
    }
    async fn folder(&self, parent: &str, name: &str) -> Result<Item, DriveError> {
        let response = self.request(Method::POST, self.endpoint(&format!("me/drive/items/{parent}/children"))?,
            Some(serde_json::json!({"name": name, "folder": {}, "@microsoft.graph.conflictBehavior": "fail"}))).await?;
        let folder: Item = if matches!(response.status().as_u16(), 409 | 412) {
            let remote = Self {
                oauth: self.oauth.clone(),
                root: Some(parent.into()),
                api: self.api.clone(),
            };
            remote.item(&remote.item_path(name)?).await?
        } else {
            http::json(response).await?
        };
        if !valid_id(&folder.id) || folder.name != name || folder.folder.is_none() {
            return Err(DriveError::Conflict);
        }
        Ok(folder)
    }
    pub(crate) async fn create_dataset(
        &self,
        metadata: &wire::DatasetMetadata,
    ) -> Result<DatasetRoot, DriveError> {
        let bytes = wire::encode_json(metadata).map_err(|_| DriveError::InvalidInput)?;
        let app = self.item("me/drive/special/approot").await?;
        if app.folder.is_none() {
            return Err(DriveError::InvalidResponse);
        }
        let name = format!("Lexique-{}", metadata.dataset_id);
        let folder = self.folder(&app.id, &name).await?;
        let remote = Self {
            oauth: self.oauth.clone(),
            root: Some(folder.id.clone()),
            api: self.api.clone(),
        };
        remote.put_immutable("dataset.json", &bytes).await?;
        Ok(DatasetRoot {
            folder_id: folder.id,
            name,
            dataset_id: metadata.dataset_id.clone(),
            modified_time: folder.last_modified_date_time,
        })
    }
    async fn ensure_parents(&self, path: &str) -> Result<(), DriveError> {
        let mut parent = self.root.clone().ok_or(DriveError::InvalidInput)?;
        let parts: Vec<_> = path.split('/').collect();
        for name in &parts[..parts.len() - 1] {
            parent = self.folder(&parent, name).await?.id;
        }
        Ok(())
    }
    async fn existing(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<Option<wire::PutOutcome>, DriveError> {
        match self.get(path, SMALL_OBJECT_LIMIT).await {
            Ok(actual)
                if actual.len() == bytes.len() && wire::sha256(&actual) == wire::sha256(bytes) =>
            {
                Ok(Some(wire::PutOutcome::AlreadyPresent))
            }
            Ok(_) => Err(DriveError::Conflict),
            Err(DriveError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

impl RemoteSyncStore for OneDriveStore {
    type Error = DriveError;
    async fn list(
        &self,
        prefix: &str,
        cursor: Option<&str>,
    ) -> Result<wire::RemotePage, DriveError> {
        if cursor.is_some() {
            return Err(DriveError::InvalidInput);
        }
        let mut pending = vec![(
            self.root.clone().ok_or(DriveError::InvalidInput)?,
            String::new(),
        )];
        let mut visited = BTreeSet::new();
        let mut objects = Vec::new();
        while let Some((id, parent)) = pending.pop() {
            if !visited.insert(id.clone()) {
                return Err(DriveError::InvalidResponse);
            }
            for item in self.children(&id).await? {
                let path = format!("{parent}{}", item.name);
                wire::validate_relative_path(&path).map_err(|_| DriveError::InvalidResponse)?;
                if item.folder.is_some() {
                    pending.push((item.id, format!("{path}/")));
                } else if item.file.is_some() && path.starts_with(prefix) {
                    objects.push(wire::RemoteObject {
                        path,
                        object_id: item.id,
                        bytes: wire::Counter(item.size),
                    });
                }
            }
        }
        objects.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(wire::RemotePage {
            objects,
            next_cursor: None,
        })
    }
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, DriveError> {
        let item = self.item(&self.item_path(path)?).await?;
        if item.file.is_none() {
            return Err(DriveError::Conflict);
        }
        if item.size > SMALL_OBJECT_LIMIT as u64 {
            return Err(DriveError::LargeObjectUnsupported);
        }
        if item.size > max as u64 {
            return Err(DriveError::LimitExceeded);
        }
        let url = signed_url(
            item.download_url
                .as_deref()
                .map(String::as_str)
                .ok_or(DriveError::InvalidResponse)?,
        )?;
        // upload/download URLs are preauthenticated and never receive a bearer token.
        let response = self
            .oauth
            .http
            .send(self.oauth.http.client.get(url), true)
            .await?;
        let bytes = http::bytes(response_ok(response)?, max.min(SMALL_OBJECT_LIMIT)).await?;
        if bytes.len() as u64 != item.size {
            return Err(DriveError::Conflict);
        }
        Ok(bytes)
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, DriveError> {
        if bytes.len() > SMALL_OBJECT_LIMIT {
            return Err(DriveError::LargeObjectUnsupported);
        }
        if bytes.is_empty() {
            return Err(DriveError::InvalidInput);
        }
        let target = self.item_path(path)?;
        if let Some(outcome) = self.existing(path, bytes).await? {
            return Ok(outcome);
        }
        self.ensure_parents(path).await?;
        let response = self.request(Method::POST, self.endpoint(&format!("{target}/createUploadSession"))?,
            Some(serde_json::json!({"item": {"@microsoft.graph.conflictBehavior": "fail", "name": path.rsplit('/').next().ok_or(DriveError::InvalidInput)?}}))).await?;
        if matches!(response.status().as_u16(), 409 | 412) {
            return self
                .existing(path, bytes)
                .await?
                .ok_or(DriveError::Conflict);
        }
        let upload: Upload = http::json(response).await?;
        let url = signed_url(&upload.url)?;
        let result = self
            .oauth
            .http
            .send(
                self.oauth
                    .http
                    .client
                    .put(url)
                    .header("Content-Type", "application/octet-stream")
                    .header(
                        "Content-Range",
                        format!("bytes 0-{}/{}", bytes.len() - 1, bytes.len()),
                    )
                    .body(bytes.to_vec()),
                true,
            )
            .await;
        let status = result.as_ref().map(|r| r.status().as_u16()).ok();
        match self.existing(path, bytes).await {
            Ok(Some(_)) => Ok(if matches!(status, Some(200 | 201)) {
                wire::PutOutcome::Created
            } else {
                wire::PutOutcome::AlreadyPresent
            }),
            Ok(None) => match result {
                Err(error) => Err(error),
                Ok(response) if matches!(response.status().as_u16(), 409 | 412) => {
                    Err(DriveError::Conflict)
                }
                Ok(response) if response.status().is_success() => Err(DriveError::InvalidResponse),
                Ok(response) => Err(DriveError::Http(response.status().as_u16())),
            },
            Err(error) => Err(error),
        }
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_!.".contains(&b))
}
fn signed_url(raw: &str) -> Result<Url, DriveError> {
    let url = Url::parse(raw).map_err(|_| DriveError::InvalidResponse)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(DriveError::InvalidResponse);
    }
    if url.scheme() == "https" {
        return Ok(url);
    }
    #[cfg(test)]
    if url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "localhost")) {
        return Ok(url);
    }
    Err(DriveError::InvalidResponse)
}
fn response_ok(response: Response) -> Result<Response, DriveError> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        404 => Err(DriveError::NotFound),
        status => Err(DriveError::Http(status)),
    }
}
