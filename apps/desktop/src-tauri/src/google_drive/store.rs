use super::http;
use super::{DriveError, OAuth};
use lexique_sync::{
    Counter, MAX_CHECKPOINT_CHUNK_BYTES, PutOutcome, RemoteObject, RemotePage, RemoteSyncStore,
    sha256, validate_relative_path,
};
use reqwest::{Method, Response};
use serde::{Deserialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::sync::Arc;

const FOLDER: &str = "application/vnd.google-apps.folder";
const FILE_FIELDS: &str =
    "id,name,description,mimeType,size,sha256Checksum,appProperties,parents,trashed,modifiedTime";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    id: String,
    name: String,
    description: Option<String>,
    mime_type: String,
    size: Option<String>,
    sha256_checksum: Option<String>,
    #[serde(default)]
    app_properties: BTreeMap<String, String>,
    #[serde(default)]
    parents: Vec<String>,
    #[serde(default)]
    trashed: bool,
    modified_time: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Files {
    files: Vec<File>,
    next_page_token: Option<String>,
    #[serde(default)]
    incomplete_search: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct DatasetRoot {
    pub folder_id: String,
    pub name: String,
    pub dataset_id: String,
    pub modified_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DatasetDiscovery {
    Selected { root: DatasetRoot, created: bool },
    Choose(Vec<DatasetRoot>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChangePage {
    pub objects: Vec<RemoteObject>,
    /// Provider removals must be intersected with known object IDs by the caller.
    pub removed_ids: Vec<String>,
    pub next_page_token: Option<String>,
    pub new_start_page_token: Option<String>,
    pub rescanned: bool,
}

pub(crate) struct GoogleDriveStore {
    oauth: Arc<OAuth>,
    root: Option<String>,
    api: String,
    upload: String,
}

impl GoogleDriveStore {
    pub(crate) fn new(oauth: Arc<OAuth>) -> Self {
        Self {
            oauth,
            root: None,
            api: "https://www.googleapis.com/drive/v3".into(),
            upload: "https://www.googleapis.com/upload/drive/v3".into(),
        }
    }

    #[cfg(test)]
    pub(super) fn with_endpoints(mut self, base: &str) -> Self {
        self.api = format!("{base}/drive/v3");
        self.upload = format!("{base}/upload/drive/v3");
        self
    }

    pub(crate) fn bind(mut self, folder_id: &str) -> Result<Self, DriveError> {
        if !valid_drive_file_id(folder_id) {
            return Err(DriveError::InvalidInput);
        }
        self.root = Some(folder_id.into());
        Ok(self)
    }

    pub(crate) async fn discover_datasets(&self) -> Result<Vec<DatasetRoot>, DriveError> {
        let mut roots = Vec::new();
        let mut cursor = None;
        loop {
            let page = self.files("trashed = false and mimeType = 'application/vnd.google-apps.folder' and appProperties has { key='lexique_role' and value='dataset_root' }", cursor.as_deref()).await?;
            for file in page.files {
                let dataset_id = file
                    .app_properties
                    .get("lexique_dataset_id")
                    .ok_or(DriveError::InvalidResponse)?;
                if !valid_drive_file_id(&file.id)
                    || file.mime_type != FOLDER
                    || file.trashed
                    || file.app_properties.get("lexique_role").map(String::as_str)
                        != Some("dataset_root")
                    || lexique_sync::validate_identity(dataset_id).is_err()
                {
                    return Err(DriveError::InvalidResponse);
                }
                roots.push(DatasetRoot {
                    folder_id: file.id,
                    name: file.name,
                    dataset_id: dataset_id.clone(),
                    modified_time: file.modified_time,
                });
            }
            if page.next_page_token == cursor && cursor.is_some() {
                return Err(DriveError::InvalidResponse);
            }
            cursor = page.next_page_token;
            if cursor.is_none() {
                break;
            }
        }
        roots.sort_by(|left, right| left.folder_id.cmp(&right.folder_id));
        Ok(roots)
    }

    pub(crate) async fn discover_or_create(
        &self,
        metadata: Option<&lexique_sync::DatasetMetadata>,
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

    pub(crate) async fn create_dataset(
        &self,
        metadata: &lexique_sync::DatasetMetadata,
    ) -> Result<DatasetRoot, DriveError> {
        let bytes = lexique_sync::encode_json(metadata).map_err(|_| DriveError::InvalidInput)?;
        let id = self.generate_id().await?;
        let file = self.create_folder(&serde_json::json!({"id": id, "name": "Lexique Sync", "mimeType": FOLDER,
            "appProperties": {"lexique_role": "dataset_root", "lexique_dataset_id": metadata.dataset_id}})).await?;
        if file.id != id
            || file.mime_type != FOLDER
            || file.trashed
            || file.app_properties.get("lexique_role").map(String::as_str) != Some("dataset_root")
            || file.app_properties.get("lexique_dataset_id") != Some(&metadata.dataset_id)
        {
            return Err(DriveError::Conflict);
        }
        let bound = Self {
            oauth: self.oauth.clone(),
            root: Some(id.clone()),
            api: self.api.clone(),
            upload: self.upload.clone(),
        };
        bound.put_immutable("dataset.json", &bytes).await?;
        Ok(DatasetRoot {
            folder_id: id,
            name: file.name,
            dataset_id: metadata.dataset_id.clone(),
            modified_time: file.modified_time,
        })
    }

    async fn request(
        &self,
        method: Method,
        suffix: &str,
        query: &[(&str, &str)],
    ) -> Result<Response, DriveError> {
        let token = self.oauth.access_token().await?;
        let mut url = reqwest::Url::parse(&format!("{}{suffix}", self.api))
            .map_err(|_| DriveError::InvalidInput)?;
        url.query_pairs_mut().extend_pairs(query);
        self.oauth
            .http
            .send(
                self.oauth
                    .http
                    .client
                    .request(method, url)
                    .bearer_auth(&*token),
                true,
            )
            .await
    }

    async fn read_json<T: DeserializeOwned>(
        &self,
        suffix: &str,
        query: &[(&str, &str)],
    ) -> Result<T, DriveError> {
        http::json(self.request(Method::GET, suffix, query).await?).await
    }

    async fn files(&self, query: &str, cursor: Option<&str>) -> Result<Files, DriveError> {
        let fields = format!("nextPageToken,incompleteSearch,files({FILE_FIELDS})");
        let mut parameters = vec![
            ("q", query),
            ("spaces", "drive"),
            ("pageSize", "1000"),
            ("fields", fields.as_str()),
        ];
        if let Some(cursor) = cursor {
            parameters.push(("pageToken", cursor));
        }
        let page: Files = self.read_json("/files", &parameters).await?;
        if page.incomplete_search {
            return Err(DriveError::InvalidResponse);
        }
        Ok(page)
    }

    pub(crate) async fn account_email(&self) -> Result<String, DriveError> {
        #[derive(Deserialize)]
        struct About {
            user: User,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct User {
            email_address: String,
        }
        let about: About = self
            .read_json("/about", &[("fields", "user(emailAddress)")])
            .await?;
        if about.user.email_address.is_empty()
            || about.user.email_address.len() > 320
            || about.user.email_address.chars().any(char::is_control)
        {
            return Err(DriveError::InvalidResponse);
        }
        Ok(about.user.email_address)
    }

    pub(crate) async fn generate_id(&self) -> Result<String, DriveError> {
        #[derive(Deserialize)]
        struct Ids {
            ids: Vec<String>,
        }
        let ids: Ids = self
            .read_json(
                "/files/generateIds",
                &[("count", "1"), ("space", "drive"), ("type", "files")],
            )
            .await?;
        if ids.ids.len() != 1 || !valid_drive_file_id(&ids.ids[0]) {
            return Err(DriveError::InvalidResponse);
        }
        Ok(ids.ids[0].clone())
    }

    pub(crate) async fn changes(&self, cursor: Option<&str>) -> Result<ChangePage, DriveError> {
        let Some(cursor) = cursor else {
            return self.rescan().await;
        };
        self.root()?;
        let fields =
            format!("nextPageToken,newStartPageToken,changes(fileId,removed,file({FILE_FIELDS}))");
        let response = self
            .request(
                Method::GET,
                "/changes",
                &[
                    ("pageToken", cursor),
                    ("spaces", "drive"),
                    ("includeRemoved", "true"),
                    ("pageSize", "1000"),
                    ("fields", &fields),
                ],
            )
            .await?;
        if response.status().as_u16() == 410 {
            return self.rescan().await;
        }
        if response.status().as_u16() == 400 {
            let body = http::secret_bytes(response, 65536).await?;
            if let Ok(error) = serde_json::from_slice::<serde_json::Value>(&body) {
                let error = &error["error"];
                let invalid_cursor = error["errors"].as_array().is_some_and(|errors| {
                    errors.iter().any(|detail| {
                        detail["location"].as_str() == Some("pageToken")
                            || (detail["location"].is_null()
                                && detail["reason"].as_str() == Some("invalid")
                                && error["message"].as_str() == Some("Invalid Value"))
                    })
                });
                if invalid_cursor {
                    return self.rescan().await;
                }
            }
            return Err(DriveError::Http(400));
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Changes {
            changes: Vec<Change>,
            next_page_token: Option<String>,
            new_start_page_token: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Change {
            file_id: String,
            removed: bool,
            file: Option<File>,
        }
        let page: Changes = http::json(response).await?;
        if page.next_page_token.is_some() == page.new_start_page_token.is_some()
            || page.next_page_token.as_deref() == Some(cursor)
            || page
                .next_page_token
                .as_ref()
                .or(page.new_start_page_token.as_ref())
                .is_some_and(|token| token.is_empty())
        {
            return Err(DriveError::InvalidResponse);
        }
        let mut objects = Vec::new();
        let mut removed_ids = Vec::new();
        for change in page.changes {
            if !valid_drive_file_id(&change.file_id) {
                return Err(DriveError::InvalidResponse);
            }
            if change.removed {
                removed_ids.push(change.file_id);
                continue;
            }
            let file = change.file.ok_or(DriveError::InvalidResponse)?;
            if file.id != change.file_id {
                return Err(DriveError::InvalidResponse);
            }
            if file.app_properties.get("lexique_root").map(String::as_str) != Some(self.root()?) {
                removed_ids.push(file.id);
                continue;
            }
            if file.trashed {
                removed_ids.push(file.id);
                continue;
            }
            if file.mime_type != FOLDER {
                objects.push(RemoteObject {
                    path: self.file_path(&file)?.into(),
                    object_id: file.id.clone(),
                    bytes: Counter(file_size(&file)?),
                });
            }
        }
        Ok(ChangePage {
            objects,
            removed_ids,
            next_page_token: page.next_page_token,
            new_start_page_token: page.new_start_page_token,
            rescanned: false,
        })
    }

    pub(crate) async fn rescan(&self) -> Result<ChangePage, DriveError> {
        self.root()?;
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Start {
            start_page_token: String,
        }
        // Capture before scanning: concurrent publications remain visible in changes.
        let start: Start = self
            .read_json("/changes/startPageToken", &[("fields", "startPageToken")])
            .await?;
        if start.start_page_token.is_empty() {
            return Err(DriveError::InvalidResponse);
        }
        let mut objects = Vec::new();
        let mut cursor = None;
        loop {
            let page = self.list("", cursor.as_deref()).await?;
            objects.extend(page.objects);
            if page.next_cursor == cursor && cursor.is_some() {
                return Err(DriveError::InvalidResponse);
            }
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        Ok(ChangePage {
            objects,
            removed_ids: Vec::new(),
            next_page_token: None,
            new_start_page_token: Some(start.start_page_token),
            rescanned: true,
        })
    }

    /// Persist file_id in the batch before calling; retries keep that same identity.
    pub(crate) async fn put_reserved(
        &self,
        path: &str,
        bytes: &[u8],
        file_id: &str,
    ) -> Result<PutOutcome, DriveError> {
        check_path(path)?;
        self.root()?;
        if !valid_drive_file_id(file_id) {
            return Err(DriveError::InvalidInput);
        }
        if bytes.len() > MAX_CHECKPOINT_CHUNK_BYTES {
            return Err(DriveError::LimitExceeded);
        }
        match self.metadata(file_id).await {
            Ok(file) => {
                self.verify_file(file, path, bytes).await?;
                return Ok(PutOutcome::AlreadyPresent);
            }
            Err(DriveError::NotFound) => (),
            Err(error) => return Err(error),
        }
        if self.existing(path, bytes).await? {
            return Ok(PutOutcome::AlreadyPresent);
        }
        let parent = self.ensure_parent(path).await?;
        let metadata = self.object_metadata(file_id, path, &parent, "application/octet-stream")?;
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|_| DriveError::Transport)?;
        let boundary = format!(
            "lexique-{}",
            random
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let mut body = format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        for attempt in 0..4 {
            let token = self.oauth.access_token().await?;
            let request = self
                .oauth
                .http
                .client
                .post(format!("{}/files?uploadType=multipart", self.upload))
                .bearer_auth(&*token)
                .header(
                    "Content-Type",
                    format!("multipart/related; boundary={boundary}"),
                )
                .body(body.clone());
            let result = self.oauth.http.send(request, false).await;
            let (error, retry_after) = match result {
                Ok(response)
                    if response.status().is_success() || response.status().as_u16() == 409 =>
                {
                    let outcome = if response.status().as_u16() == 409 {
                        PutOutcome::AlreadyPresent
                    } else {
                        PutOutcome::Created
                    };
                    self.verify_file(self.metadata(file_id).await?, path, bytes)
                        .await?;
                    return Ok(outcome);
                }
                Ok(response)
                    if response.status().as_u16() == 429 || response.status().is_server_error() =>
                {
                    let retry_after = response
                        .headers()
                        .get("retry-after")
                        .and_then(|value| value.to_str().ok())
                        .map(str::to_owned);
                    (DriveError::Http(response.status().as_u16()), retry_after)
                }
                Ok(response) => return Err(DriveError::Http(response.status().as_u16())),
                Err(error @ (DriveError::Transport | DriveError::Timeout)) => (error, None),
                Err(error) => return Err(error),
            };
            match self.metadata(file_id).await {
                Ok(file) => {
                    self.verify_file(file, path, bytes).await?;
                    return Ok(PutOutcome::AlreadyPresent);
                }
                Err(DriveError::NotFound) if attempt < 3 => {
                    tokio::time::sleep(http::backoff(attempt, retry_after.as_deref())?).await
                }
                Err(DriveError::NotFound) => return Err(error),
                Err(error) => return Err(error),
            }
        }
        Err(DriveError::Transport)
    }

    fn root(&self) -> Result<&str, DriveError> {
        self.root.as_deref().ok_or(DriveError::InvalidInput)
    }

    async fn existing(&self, path: &str, bytes: &[u8]) -> Result<bool, DriveError> {
        let files = self.find_path(path).await?;
        let found = !files.is_empty();
        for file in files {
            self.verify_file(file, path, bytes).await?;
        }
        Ok(found)
    }

    fn object_query(&self) -> Result<String, DriveError> {
        Ok(format!(
            "trashed = false and appProperties has {{ key='lexique_root' and value='{}' }}",
            self.root()?
        ))
    }

    async fn find_path(&self, path: &str) -> Result<Vec<File>, DriveError> {
        check_path(path)?;
        let query = format!(
            "{} and name='{}'",
            self.object_query()?,
            quote(path.rsplit('/').next().ok_or(DriveError::InvalidInput)?)
        );
        let mut files = Vec::new();
        let mut cursor = None;
        loop {
            let page = self.files(&query, cursor.as_deref()).await?;
            for file in page.files {
                if self.file_path(&file)? == path {
                    files.push(file);
                }
            }
            if page.next_page_token == cursor && cursor.is_some() {
                return Err(DriveError::InvalidResponse);
            }
            cursor = page.next_page_token;
            if cursor.is_none() {
                break;
            }
        }
        files.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(files)
    }

    fn file_path<'a>(&self, file: &'a File) -> Result<&'a str, DriveError> {
        if !valid_drive_file_id(&file.id)
            || file.trashed
            || file.app_properties.get("lexique_root").map(String::as_str) != Some(self.root()?)
        {
            return Err(DriveError::InvalidResponse);
        }
        let path = file
            .description
            .as_ref()
            .ok_or(DriveError::InvalidResponse)?;
        validate_relative_path(path).map_err(|_| DriveError::InvalidResponse)?;
        if path.rsplit('/').next() != Some(file.name.as_str()) {
            return Err(DriveError::InvalidResponse);
        }
        Ok(path)
    }

    async fn prove_parent(&self, file: &File, path: &str) -> Result<(), DriveError> {
        let mut parents = file.parents.clone();
        let mut parent_path = path.rsplit_once('/').map(|(p, _)| p);
        while let Some(path) = parent_path {
            if parents.len() != 1 {
                return Err(DriveError::Conflict);
            }
            let folder = self.metadata(&parents[0]).await?;
            if folder.mime_type != FOLDER || self.file_path(&folder)? != path {
                return Err(DriveError::Conflict);
            }
            parents = folder.parents;
            parent_path = path.rsplit_once('/').map(|(p, _)| p);
        }
        if parents != [self.root()?.to_owned()] {
            return Err(DriveError::Conflict);
        }
        Ok(())
    }

    async fn metadata(&self, id: &str) -> Result<File, DriveError> {
        if !valid_drive_file_id(id) {
            return Err(DriveError::InvalidInput);
        }
        let response = self
            .request(
                Method::GET,
                &format!("/files/{id}"),
                &[("fields", FILE_FIELDS)],
            )
            .await?;
        if response.status().as_u16() == 404 {
            return Err(DriveError::NotFound);
        }
        let file: File = http::json(response).await?;
        if file.id != id {
            return Err(DriveError::InvalidResponse);
        }
        if file.trashed {
            return Err(DriveError::NotFound);
        }
        Ok(file)
    }

    async fn get_id(&self, id: &str, max_bytes: usize) -> Result<Vec<u8>, DriveError> {
        let response = self
            .request(Method::GET, &format!("/files/{id}"), &[("alt", "media")])
            .await?;
        if response.status().as_u16() == 404 {
            return Err(DriveError::NotFound);
        }
        if !response.status().is_success() {
            return Err(DriveError::Http(response.status().as_u16()));
        }
        http::bytes(response, max_bytes).await
    }

    async fn verify_file(&self, file: File, path: &str, bytes: &[u8]) -> Result<(), DriveError> {
        if self.file_path(&file)? != path
            || file.mime_type == FOLDER
            || file_size(&file)? != bytes.len() as u64
        {
            return Err(DriveError::Conflict);
        }
        let hash = sha256(bytes);
        if file
            .sha256_checksum
            .as_ref()
            .is_some_and(|remote| remote != &hash)
        {
            return Err(DriveError::Conflict);
        }
        let remote = self.get_id(&file.id, bytes.len()).await?;
        if remote.len() != bytes.len() || sha256(&remote) != hash {
            return Err(DriveError::Conflict);
        }
        Ok(())
    }

    fn object_metadata(
        &self,
        id: &str,
        path: &str,
        parent: &str,
        mime_type: &str,
    ) -> Result<serde_json::Value, DriveError> {
        Ok(
            serde_json::json!({"id": id, "name": path.rsplit('/').next().ok_or(DriveError::InvalidInput)?,
            "description": path, "mimeType": mime_type, "parents": [parent],
            "appProperties": {"lexique_root": self.root()?}}),
        )
    }

    async fn create_folder(&self, metadata: &serde_json::Value) -> Result<File, DriveError> {
        let token = self.oauth.access_token().await?;
        let response = self
            .oauth
            .http
            .send(
                self.oauth
                    .http
                    .client
                    .post(format!("{}/files?fields={FILE_FIELDS}", self.api))
                    .bearer_auth(&*token)
                    .json(metadata),
                true,
            )
            .await?;
        if response.status().as_u16() == 409 {
            return self
                .metadata(metadata["id"].as_str().ok_or(DriveError::InvalidInput)?)
                .await;
        }
        http::json(response).await
    }

    async fn ensure_parent(&self, path: &str) -> Result<String, DriveError> {
        let mut parent = self.root()?.to_owned();
        let mut folder_path = String::new();
        let components: Vec<_> = path.split('/').collect();
        for component in &components[..components.len() - 1] {
            if !folder_path.is_empty() {
                folder_path.push('/');
            }
            folder_path.push_str(component);
            let files = self.find_path(&folder_path).await?;
            if files.iter().any(|file| file.mime_type != FOLDER) {
                return Err(DriveError::Conflict);
            }
            let file = if let Some(file) = files.into_iter().next() {
                file
            } else {
                let id = self.generate_id().await?;
                let metadata = self.object_metadata(&id, &folder_path, &parent, FOLDER)?;
                let file = self.create_folder(&metadata).await?;
                if file.id != id {
                    return Err(DriveError::InvalidResponse);
                }
                file
            };
            if file.mime_type != FOLDER
                || self.file_path(&file)? != folder_path
                || !file.parents.contains(&parent)
            {
                return Err(DriveError::Conflict);
            }
            parent = file.id;
        }
        Ok(parent)
    }
}

impl RemoteSyncStore for GoogleDriveStore {
    type Error = DriveError;
    async fn list(&self, prefix: &str, cursor: Option<&str>) -> Result<RemotePage, DriveError> {
        if !prefix.is_empty() {
            check_path(prefix.trim_end_matches('/'))?;
        }
        let page = self.files(&self.object_query()?, cursor).await?;
        let mut objects = Vec::new();
        for file in page.files {
            let path = self.file_path(&file)?;
            if file.mime_type != FOLDER && path.starts_with(prefix) {
                objects.push(RemoteObject {
                    path: path.into(),
                    object_id: file.id.clone(),
                    bytes: Counter(file_size(&file)?),
                });
            }
        }
        Ok(RemotePage {
            objects,
            next_cursor: page.next_page_token,
        })
    }
    async fn get(&self, path: &str, max_bytes: usize) -> Result<Vec<u8>, DriveError> {
        let mut result = None;
        for file in self.find_path(path).await? {
            if file.mime_type == FOLDER {
                return Err(DriveError::Conflict);
            }
            let size = file_size(&file)?;
            if size > max_bytes as u64 {
                return Err(DriveError::LimitExceeded);
            }
            let bytes = self.get_id(&file.id, max_bytes).await?;
            if bytes.len() as u64 != size
                || file
                    .sha256_checksum
                    .as_ref()
                    .is_some_and(|hash| hash != &sha256(&bytes))
                || result.as_ref().is_some_and(|previous| previous != &bytes)
            {
                return Err(DriveError::Conflict);
            }
            result = Some(bytes);
        }
        result.ok_or(DriveError::NotFound)
    }
    async fn put_immutable(&self, path: &str, bytes: &[u8]) -> Result<PutOutcome, DriveError> {
        check_path(path)?;
        if bytes.len() > MAX_CHECKPOINT_CHUNK_BYTES {
            return Err(DriveError::LimitExceeded);
        }
        if self.existing(path, bytes).await? {
            return Ok(PutOutcome::AlreadyPresent);
        }
        self.put_reserved(path, bytes, &self.generate_id().await?)
            .await
    }
    fn supports_delete(&self) -> bool {
        true
    }
    async fn delete(
        &self,
        object: &lexique_sync::ManagedDelete,
    ) -> Result<lexique_sync::DeleteOutcome, DriveError> {
        let metadata: lexique_sync::DatasetMetadata = lexique_sync::decode_json(
            self.get("dataset.json", lexique_sync::MAX_LINE_BYTES + 1)
                .await?
                .as_slice(),
        )
        .map_err(|_| DriveError::Conflict)?;
        if metadata.dataset_id != object.dataset_id() {
            return Err(DriveError::Conflict);
        }
        for file in self.find_path("dataset.json").await? {
            self.prove_parent(&file, "dataset.json").await?;
        }
        let files = self.find_path(object.path()).await?;
        if files.is_empty() {
            return Ok(lexique_sync::DeleteOutcome::AlreadyAbsent);
        }
        object
            .verify(&self.get(object.path(), object.bytes()).await?)
            .map_err(|_| DriveError::Conflict)?;
        for file in files {
            if file.mime_type == FOLDER {
                return Err(DriveError::Conflict);
            }
            self.prove_parent(&file, object.path()).await?;
            let response = self
                .request(Method::DELETE, &format!("/files/{}", file.id), &[])
                .await?;
            match response.status().as_u16() {
                200..=299 | 404 => {}
                status => return Err(DriveError::Http(status)),
            }
        }
        Ok(lexique_sync::DeleteOutcome::Deleted)
    }
}

fn check_path(path: &str) -> Result<(), DriveError> {
    validate_relative_path(path).map_err(|_| DriveError::InvalidInput)
}

fn quote(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

fn file_size(file: &File) -> Result<u64, DriveError> {
    let text = file.size.as_ref().ok_or(DriveError::InvalidResponse)?;
    let size: u64 = text.parse().map_err(|_| DriveError::InvalidResponse)?;
    if size.to_string() != *text {
        return Err(DriveError::InvalidResponse);
    }
    Ok(size)
}

fn valid_drive_file_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 512
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}
