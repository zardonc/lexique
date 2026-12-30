use super::OAuth;
use crate::cloud_dataset::{DatasetDiscovery, DatasetRoot};
use crate::cloud_error::CloudError;
use crate::cloud_http as http;
use lexique_sync::{self as wire, RemoteSyncStore};
use reqwest::{Method, Response, Url};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub(crate) const SMALL_OBJECT_LIMIT: usize = 4 * 1024 * 1024;
const CHUNK_BYTES: usize = 10 * 327_680;
const ITEM_FIELDS: &str =
    "id,name,size,folder,file,parentReference,lastModifiedDateTime,@microsoft.graph.downloadUrl";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
    folder: Option<serde_json::Value>,
    file: Option<serde_json::Value>,
    deleted: Option<serde_json::Value>,
    parent_reference: Option<Parent>,
    last_modified_date_time: Option<String>,
    #[serde(rename = "@microsoft.graph.downloadUrl")]
    download_url: Option<zeroize::Zeroizing<String>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Parent {
    drive_id: Option<String>,
    id: Option<String>,
}
#[derive(Deserialize)]
struct Page {
    value: Vec<Item>,
    #[serde(rename = "@odata.nextLink")]
    next: Option<String>,
    #[serde(rename = "@odata.deltaLink")]
    token: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct DeltaEntry {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    pub size: u64,
    pub folder: bool,
    pub file: bool,
    pub deleted: bool,
}
pub(crate) struct DeltaPage {
    pub entries: Vec<DeltaEntry>,
    pub next: Option<String>,
    pub token: Option<String>,
}
#[derive(Deserialize, Serialize)]
pub(crate) struct Upload {
    #[serde(rename = "uploadUrl")]
    url: zeroize::Zeroizing<String>,
    #[serde(default, rename = "expirationDateTime")]
    expires: Option<String>,
    #[serde(default, rename = "nextExpectedRanges")]
    ranges: Vec<String>,
    #[serde(default)]
    size: usize,
    #[serde(default)]
    sha256: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    next_expected_ranges: Vec<String>,
    expiration_date_time: Option<String>,
}

impl Upload {
    fn expired(&self) -> Result<bool, CloudError> {
        self.expires
            .as_deref()
            .map(|value| {
                let date = chrono::DateTime::parse_from_rfc3339(value)
                    .map_err(|_| CloudError::InvalidResponse)?;
                Ok(date.timestamp()
                    <= chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
                        .timestamp())
            })
            .transpose()
            .map(|value| value.unwrap_or(false))
    }
    fn update(&mut self, progress: Progress) -> Result<(), CloudError> {
        self.ranges = progress.next_expected_ranges;
        if let Some(expires) = progress.expiration_date_time {
            self.expires = Some(expires);
        }
        self.fragment()?;
        self.expired()?;
        Ok(())
    }
    fn fragment(&self) -> Result<(usize, usize), CloudError> {
        let mut ranges = Vec::new();
        for range in &self.ranges {
            let (start, end) = range.split_once('-').ok_or(CloudError::InvalidResponse)?;
            let start = start
                .parse::<usize>()
                .map_err(|_| CloudError::InvalidResponse)?;
            let end = if end.is_empty() {
                self.size
            } else {
                end.parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_add(1))
                    .ok_or(CloudError::InvalidResponse)?
            };
            if start >= end || end > self.size {
                return Err(CloudError::InvalidResponse);
            }
            ranges.push((start, end));
        }
        let (start, limit) = ranges
            .into_iter()
            .min()
            .ok_or(CloudError::InvalidResponse)?;
        let end = if self.size <= SMALL_OBJECT_LIMIT {
            limit
        } else {
            (start + CHUNK_BYTES).min(limit)
        };
        if self.size > SMALL_OBJECT_LIMIT
            && (start % 327_680 != 0 || (end < self.size && (end - start) % 327_680 != 0))
        {
            return Err(CloudError::InvalidResponse);
        }
        Ok((start, end))
    }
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
    pub(crate) fn bind(mut self, folder: &str) -> Result<Self, CloudError> {
        if !valid_id(folder) {
            return Err(CloudError::InvalidInput);
        }
        self.root = Some(folder.into());
        Ok(self)
    }
    fn endpoint(&self, path: &str) -> Result<Url, CloudError> {
        Url::parse(&format!("{}/{path}", self.api)).map_err(|_| CloudError::InvalidInput)
    }
    fn item_path(&self, path: &str) -> Result<String, CloudError> {
        wire::validate_relative_path(path).map_err(|_| CloudError::InvalidInput)?;
        let root = self.root.as_ref().ok_or(CloudError::InvalidInput)?;
        let mut url = Url::parse("https://path.invalid").map_err(|_| CloudError::InvalidInput)?;
        let parts: Vec<_> = path.split('/').collect();
        {
            let mut segments = url
                .path_segments_mut()
                .map_err(|_| CloudError::InvalidInput)?;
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
    ) -> Result<Response, CloudError> {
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
    async fn item(&self, path: &str) -> Result<Item, CloudError> {
        let mut url = self.endpoint(path)?;
        url.query_pairs_mut().append_pair("$select", ITEM_FIELDS);
        let response = self.request(Method::GET, url, None).await?;
        if response.status().as_u16() == 404 {
            return Err(CloudError::NotFound);
        }
        let item: Item = http::json(response).await?;
        if !valid_id(&item.id) || item.name.is_empty() {
            return Err(CloudError::InvalidResponse);
        }
        Ok(item)
    }
    async fn children(&self, id: &str) -> Result<Vec<Item>, CloudError> {
        if !valid_id(id) {
            return Err(CloudError::InvalidResponse);
        }
        let mut first = self.endpoint(&format!("me/drive/items/{id}/children"))?;
        first.query_pairs_mut().append_pair("$select", ITEM_FIELDS);
        let mut next = Some(first);
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        while let Some(url) = next {
            if !seen.insert(url.to_string()) {
                return Err(CloudError::InvalidResponse);
            }
            let page: Page = http::json(self.request(Method::GET, url, None).await?).await?;
            for item in page.value {
                if !valid_id(&item.id) || item.name.is_empty() {
                    return Err(CloudError::InvalidResponse);
                }
                items.push(item);
            }
            next = page
                .next
                .map(|url| {
                    let url = Url::parse(&url).map_err(|_| CloudError::InvalidResponse)?;
                    let base = self.endpoint("me/drive/")?;
                    if url.origin() != base.origin() || !url.path().starts_with(base.path()) {
                        return Err(CloudError::InvalidResponse);
                    }
                    Ok(url)
                })
                .transpose()?;
        }
        Ok(items)
    }
    fn graph_url(&self, raw: &str) -> Result<Url, CloudError> {
        let url = Url::parse(raw).map_err(|_| CloudError::InvalidResponse)?;
        let base = self.endpoint("me/drive/")?;
        if url.origin() != base.origin()
            || !url.path().starts_with(base.path())
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(CloudError::InvalidResponse);
        }
        Ok(url)
    }
    pub(crate) async fn delta(&self, cursor: Option<&str>) -> Result<DeltaPage, CloudError> {
        let root = self.root.as_deref().ok_or(CloudError::InvalidInput)?;
        let url = match cursor {
            Some(cursor) => self.graph_url(cursor)?,
            None => {
                let mut url = self.endpoint(&format!("me/drive/items/{root}/delta"))?;
                url.query_pairs_mut().append_pair(
                    "$select",
                    "id,name,size,folder,file,parentReference,deleted",
                );
                url
            }
        };
        let page: Page = http::json(self.request(Method::GET, url, None).await?).await?;
        if page.next.is_some() == page.token.is_some() {
            return Err(CloudError::InvalidResponse);
        }
        for link in [&page.next, &page.token].into_iter().flatten() {
            self.graph_url(link)?;
        }
        let mut entries = Vec::new();
        for item in page.value {
            if !valid_id(&item.id) {
                return Err(CloudError::InvalidResponse);
            }
            if item.id == root {
                continue;
            }
            let deleted = item.deleted.is_some();
            let parent = item.parent_reference.and_then(|parent| parent.id);
            if !deleted {
                wire::validate_relative_path(&item.name)
                    .map_err(|_| CloudError::InvalidResponse)?;
                if item.name.contains('/')
                    || parent.as_deref().is_none_or(|id| !valid_id(id))
                    || item.folder.is_none() == item.file.is_none()
                {
                    return Err(CloudError::InvalidResponse);
                }
            }
            entries.push(DeltaEntry {
                id: item.id,
                name: item.name,
                parent,
                size: item.size,
                folder: item.folder.is_some(),
                file: item.file.is_some(),
                deleted,
            });
        }
        Ok(DeltaPage {
            entries,
            next: page.next,
            token: page.token,
        })
    }
    pub(crate) async fn scan_entries(&self) -> Result<BTreeMap<String, DeltaEntry>, CloudError> {
        let root = self.root.clone().ok_or(CloudError::InvalidInput)?;
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        let mut entries = BTreeMap::new();
        while let Some(parent) = pending.pop() {
            if !visited.insert(parent.clone()) {
                return Err(CloudError::InvalidResponse);
            }
            for item in self.children(&parent).await? {
                wire::validate_relative_path(&item.name)
                    .map_err(|_| CloudError::InvalidResponse)?;
                if item.name.contains('/') {
                    return Err(CloudError::InvalidResponse);
                }
                if item.folder.is_some() {
                    pending.push(item.id.clone());
                }
                entries.insert(
                    item.id.clone(),
                    DeltaEntry {
                        id: item.id,
                        name: item.name,
                        parent: Some(parent.clone()),
                        size: item.size,
                        folder: item.folder.is_some(),
                        file: item.file.is_some(),
                        deleted: false,
                    },
                );
            }
        }
        Ok(entries)
    }
    pub(crate) fn inventory_objects(
        &self,
        entries: &BTreeMap<String, DeltaEntry>,
    ) -> Result<Vec<wire::RemoteObject>, CloudError> {
        let root = self.root.as_deref().ok_or(CloudError::InvalidInput)?;
        let mut objects = Vec::new();
        for entry in entries.values().filter(|entry| entry.file) {
            let mut names = vec![entry.name.as_str()];
            let mut parent = entry.parent.as_deref();
            let mut seen = BTreeSet::from([entry.id.as_str()]);
            while let Some(id) = parent.filter(|id| *id != root) {
                if !seen.insert(id) {
                    return Err(CloudError::InvalidResponse);
                }
                let Some(folder) = entries.get(id) else {
                    break;
                };
                if !folder.folder {
                    return Err(CloudError::InvalidResponse);
                }
                names.push(folder.name.as_str());
                parent = folder.parent.as_deref();
            }
            if parent != Some(root) {
                continue;
            }
            names.reverse();
            let path = names.join("/");
            wire::validate_relative_path(&path).map_err(|_| CloudError::InvalidResponse)?;
            objects.push(wire::RemoteObject {
                path,
                object_id: entry.id.clone(),
                bytes: wire::Counter(entry.size),
            });
        }
        objects.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(objects)
    }
    pub(crate) async fn account_email(&self) -> Result<String, CloudError> {
        let root = self.item("me/drive/special/approot").await?;
        let id = root
            .parent_reference
            .and_then(|p| p.drive_id)
            .filter(|id| valid_id(id))
            .ok_or(CloudError::InvalidResponse)?;
        // The app-folder drive identity binds accounts without requesting User.Read.
        Ok(format!("OneDrive · {id}"))
    }
    pub(crate) async fn discover_datasets(&self) -> Result<Vec<DatasetRoot>, CloudError> {
        let app = self.item("me/drive/special/approot").await?;
        if app.folder.is_none() {
            return Err(CloudError::InvalidResponse);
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
                Err(CloudError::NotFound) => continue,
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
    ) -> Result<DatasetDiscovery, CloudError> {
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
    async fn folder(&self, parent: &str, name: &str) -> Result<Item, CloudError> {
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
            return Err(CloudError::Conflict);
        }
        Ok(folder)
    }
    pub(crate) async fn create_dataset(
        &self,
        metadata: &wire::DatasetMetadata,
    ) -> Result<DatasetRoot, CloudError> {
        let bytes = wire::encode_json(metadata).map_err(|_| CloudError::InvalidInput)?;
        let app = self.item("me/drive/special/approot").await?;
        if app.folder.is_none() {
            return Err(CloudError::InvalidResponse);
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
    async fn ensure_parents(&self, path: &str) -> Result<(), CloudError> {
        let mut parent = self.root.clone().ok_or(CloudError::InvalidInput)?;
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
    ) -> Result<Option<wire::PutOutcome>, CloudError> {
        match self.get(path, bytes.len()).await {
            Ok(actual)
                if actual.len() == bytes.len() && wire::sha256(&actual) == wire::sha256(bytes) =>
            {
                Ok(Some(wire::PutOutcome::AlreadyPresent))
            }
            Ok(_) => Err(CloudError::Conflict),
            Err(CloudError::LimitExceeded) => Err(CloudError::Conflict),
            Err(CloudError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(crate) async fn put_resumable<E: From<CloudError>>(
        &self,
        path: &str,
        bytes: &[u8],
        mut saved: Option<Upload>,
        mut persist: impl FnMut(Option<&Upload>) -> Result<(), E>,
    ) -> Result<wire::PutOutcome, E> {
        if bytes.is_empty() {
            return Err(CloudError::InvalidInput.into());
        }
        let target = self.item_path(path)?;
        let hash = wire::sha256(bytes);
        if saved
            .as_ref()
            .is_some_and(|upload| upload.size != bytes.len() || upload.sha256 != hash)
        {
            return Err(CloudError::Conflict.into());
        }
        if let Some(outcome) = self.existing(path, bytes).await? {
            persist(None)?;
            return Ok(outcome);
        }
        self.ensure_parents(path).await?;
        let mut creations = 0;
        let mut uncertain = 0;
        let mut query_status = saved.is_some();
        loop {
            if saved
                .as_ref()
                .map(Upload::expired)
                .transpose()?
                .unwrap_or(false)
            {
                saved = None;
                persist(None)?;
            }
            if saved.is_none() {
                if creations >= 2 {
                    return Err(CloudError::InvalidResponse.into());
                }
                creations += 1;
                let response = self.request(Method::POST, self.endpoint(&format!("{target}/createUploadSession"))?,
                    Some(serde_json::json!({"item": {"@microsoft.graph.conflictBehavior": "fail", "name": path.rsplit('/').next().ok_or(CloudError::InvalidInput)?}}))).await?;
                if matches!(response.status().as_u16(), 409 | 412) {
                    let outcome = self
                        .existing(path, bytes)
                        .await?
                        .ok_or(CloudError::Conflict)?;
                    persist(None)?;
                    return Ok(outcome);
                }
                let mut upload: Upload = http::json(response).await?;
                signed_url(&upload.url)?;
                upload.size = bytes.len();
                upload.sha256 = hash.clone();
                upload.ranges = vec!["0-".into()];
                upload.expired()?;
                persist(Some(&upload))?;
                saved = Some(upload);
                query_status = false;
            }
            let upload = saved.as_mut().ok_or(CloudError::InvalidResponse)?;
            if upload.expired()? {
                continue;
            }
            let url = signed_url(&upload.url)?;
            if query_status {
                let response = self
                    .oauth
                    .http
                    .send(self.oauth.http.client.get(url.clone()), true)
                    .await?;
                if matches!(response.status().as_u16(), 404 | 410) {
                    saved = None;
                    persist(None)?;
                    continue;
                }
                upload.update(http::json(response).await?)?;
                persist(Some(upload))?;
                if upload.expired()? {
                    continue;
                }
            }
            let (start, end) = upload.fragment()?;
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
                            format!("bytes {start}-{}/{}", end - 1, bytes.len()),
                        )
                        .body(bytes[start..end].to_vec()),
                    true,
                )
                .await;
            let status = result
                .as_ref()
                .map(|response| response.status().as_u16())
                .ok();
            if status.is_some_and(|status| status == 429 || status >= 500) {
                return Err(CloudError::Http(status.ok_or(CloudError::InvalidResponse)?).into());
            }
            if status == Some(202) {
                upload.update(http::json(result.map_err(E::from)?).await?)?;
                if upload.fragment()?.0 <= start {
                    return Err(CloudError::InvalidResponse.into());
                }
                persist(Some(upload))?;
                query_status = false;
                uncertain = 0;
                continue;
            }
            match self.existing(path, bytes).await? {
                Some(_) => {
                    persist(None)?;
                    return Ok(if matches!(status, Some(200 | 201)) {
                        wire::PutOutcome::Created
                    } else {
                        wire::PutOutcome::AlreadyPresent
                    });
                }
                None => match result {
                    Ok(response) if matches!(response.status().as_u16(), 404 | 410) => {
                        saved = None;
                        persist(None)?;
                    }
                    Ok(response) if response.status().as_u16() == 416 => {
                        uncertain += 1;
                        if uncertain > 3 {
                            return Err(CloudError::InvalidResponse.into());
                        }
                        query_status = true;
                    }
                    Ok(response) if matches!(response.status().as_u16(), 409 | 412) => {
                        return Err(CloudError::Conflict.into());
                    }
                    Ok(response) if response.status().is_success() => {
                        return Err(CloudError::InvalidResponse.into());
                    }
                    Ok(response) => return Err(CloudError::Http(response.status().as_u16()).into()),
                    Err(error) => return Err(error.into()),
                },
            }
        }
    }
}

impl RemoteSyncStore for OneDriveStore {
    type Error = CloudError;
    async fn list(
        &self,
        prefix: &str,
        cursor: Option<&str>,
    ) -> Result<wire::RemotePage, CloudError> {
        if cursor.is_some() {
            return Err(CloudError::InvalidInput);
        }
        let mut pending = vec![(
            self.root.clone().ok_or(CloudError::InvalidInput)?,
            String::new(),
        )];
        let mut visited = BTreeSet::new();
        let mut objects = Vec::new();
        while let Some((id, parent)) = pending.pop() {
            if !visited.insert(id.clone()) {
                return Err(CloudError::InvalidResponse);
            }
            for item in self.children(&id).await? {
                let path = format!("{parent}{}", item.name);
                wire::validate_relative_path(&path).map_err(|_| CloudError::InvalidResponse)?;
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
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, CloudError> {
        let item = self.item(&self.item_path(path)?).await?;
        if item.file.is_none() {
            return Err(CloudError::Conflict);
        }
        if item.size > max as u64 {
            return Err(CloudError::LimitExceeded);
        }
        let url = signed_url(
            item.download_url
                .as_deref()
                .map(String::as_str)
                .ok_or(CloudError::InvalidResponse)?,
        )?;
        // upload/download URLs are preauthenticated and never receive a bearer token.
        let response = self
            .oauth
            .http
            .send(self.oauth.http.client.get(url), true)
            .await?;
        let bytes = http::bytes(response_ok(response)?, max).await?;
        if bytes.len() as u64 != item.size {
            return Err(CloudError::Conflict);
        }
        Ok(bytes)
    }
    async fn put_immutable(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<wire::PutOutcome, CloudError> {
        self.put_resumable(path, bytes, None, |_| Ok(())).await
    }
    fn supports_delete(&self) -> bool {
        true
    }
    async fn delete(
        &self,
        object: &wire::ManagedDelete,
    ) -> Result<wire::DeleteOutcome, CloudError> {
        let metadata: wire::DatasetMetadata = wire::decode_json(
            self.get("dataset.json", wire::MAX_LINE_BYTES + 1)
                .await?
                .as_slice(),
        )
        .map_err(|_| CloudError::Conflict)?;
        if metadata.dataset_id != object.dataset_id() {
            return Err(CloudError::Conflict);
        }
        let item = match self.item(&self.item_path(object.path())?).await {
            Ok(item) => item,
            Err(CloudError::NotFound) => return Ok(wire::DeleteOutcome::AlreadyAbsent),
            Err(error) => return Err(error),
        };
        if item.file.is_none() {
            return Err(CloudError::Conflict);
        }
        object
            .verify(&self.get(object.path(), object.bytes()).await?)
            .map_err(|_| CloudError::Conflict)?;
        let response = self
            .request(
                Method::DELETE,
                self.endpoint(&format!("me/drive/items/{}", item.id))?,
                None,
            )
            .await?;
        match response.status().as_u16() {
            200..=299 => Ok(wire::DeleteOutcome::Deleted),
            404 => Ok(wire::DeleteOutcome::AlreadyAbsent),
            status => Err(CloudError::Http(status)),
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
fn signed_url(raw: &str) -> Result<Url, CloudError> {
    let url = Url::parse(raw).map_err(|_| CloudError::InvalidResponse)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(CloudError::InvalidResponse);
    }
    if url.scheme() == "https" {
        return Ok(url);
    }
    #[cfg(test)]
    if url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "localhost")) {
        return Ok(url);
    }
    Err(CloudError::InvalidResponse)
}
fn response_ok(response: Response) -> Result<Response, CloudError> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        404 => Err(CloudError::NotFound),
        status => Err(CloudError::Http(status)),
    }
}
