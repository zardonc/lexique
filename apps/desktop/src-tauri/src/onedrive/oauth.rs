use crate::google_drive::{
    DriveError,
    http::{self, Http},
};
use crate::translation_store::{CredentialStore, ONEDRIVE_OAUTH_SLOT as SLOT};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::Mutex,
};
use zeroize::Zeroizing;

pub(crate) const APP_FOLDER_SCOPE: &str = "https://graph.microsoft.com/Files.ReadWrite.AppFolder";
const SCOPE: &str = "https://graph.microsoft.com/Files.ReadWrite.AppFolder offline_access";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Tokens {
    // Bind cached tokens without persisting the external client configuration.
    client_binding: String,
    access_token: Zeroizing<String>,
    refresh_token: Zeroizing<String>,
    expires_at: u64,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Zeroizing<String>,
    refresh_token: Option<Zeroizing<String>>,
    expires_in: u64,
    token_type: String,
    scope: Option<String>,
}

pub(crate) struct OAuth {
    client_id: String,
    credentials: Arc<dyn CredentialStore + Send + Sync>,
    tokens: Mutex<Option<Tokens>>,
    pub(super) http: Http,
    authorization_url: String,
    token_url: String,
}

pub(crate) struct PendingAuthorization {
    listener: TcpListener,
    state: Zeroizing<String>,
    verifier: Zeroizing<String>,
    redirect_uri: String,
    url: Url,
}

impl OAuth {
    pub(crate) fn new(
        client_id: String,
        credentials: Arc<dyn CredentialStore + Send + Sync>,
    ) -> Result<Self, DriveError> {
        if !super::valid_client_id(&client_id) {
            return Err(DriveError::ConfigurationNeeded);
        }
        Ok(Self {
            client_id,
            credentials,
            tokens: Mutex::new(None),
            http: Http::new()?,
            authorization_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize"
                .into(),
            token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(),
        })
    }

    #[cfg(test)]
    pub(super) fn with_endpoints(mut self, base: &str) -> Self {
        self.authorization_url = format!("{base}/authorize");
        self.token_url = format!("{base}/token");
        self
    }

    pub(crate) async fn begin(&self) -> Result<PendingAuthorization, DriveError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| DriveError::Transport)?;
        let redirect_uri = format!(
            "http://localhost:{}/oauth/callback",
            listener
                .local_addr()
                .map_err(|_| DriveError::Transport)?
                .port()
        );
        let state = random_secret()?;
        let verifier = random_secret()?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = validate_endpoint(&self.authorization_url)?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", &redirect_uri),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("state", state.as_str()),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("prompt", "consent"),
        ]);
        Ok(PendingAuthorization {
            listener,
            state,
            verifier,
            redirect_uri,
            url,
        })
    }

    pub(crate) async fn finish(&self, pending: PendingAuthorization) -> Result<(), DriveError> {
        let code = tokio::time::timeout(Duration::from_secs(180), pending.callback())
            .await
            .map_err(|_| DriveError::Timeout)??;
        let mut tokens = self.tokens.lock().await;
        let response = self
            .token_request(&[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", &pending.redirect_uri),
                ("code_verifier", &pending.verifier),
            ])
            .await?;
        *tokens = Some(self.persist(response, None)?);
        Ok(())
    }

    async fn token_request(&self, form: &[(&str, &str)]) -> Result<TokenResponse, DriveError> {
        let mut form = form.to_vec();
        form.push(("client_id", self.client_id.as_str()));
        form.push(("scope", SCOPE));
        let token_url = validate_endpoint(&self.token_url)?;
        let body = encode_form(&form);
        let response = self
            .http
            .send(
                self.http
                    .client
                    .post(token_url)
                    .header("Content-Type", "application/x-www-form-urlencoded")
                    .body(http::secret_body(body)),
                true,
            )
            .await?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            #[derive(Deserialize)]
            struct ErrorResponse {
                error: String,
                #[serde(default)]
                error_codes: Vec<u32>,
            }
            let body = http::secret_bytes(response, 65536).await?;
            if let Ok(error) = serde_json::from_slice::<ErrorResponse>(&body) {
                if error
                    .error_codes
                    .iter()
                    .any(|code| matches!(code, 65001 | 65004 | 90094))
                {
                    return Err(DriveError::AdministratorConsentRequired);
                }
                match error.error.as_str() {
                    "invalid_grant" => return Err(DriveError::ReauthorizationNeeded),
                    "invalid_client" | "unauthorized_client" | "invalid_scope" => {
                        return Err(DriveError::ConfigurationNeeded);
                    }
                    _ => (),
                }
            }
            return Err(DriveError::Http(status));
        }
        http::json(response).await
    }

    fn persist(
        &self,
        response: TokenResponse,
        previous: Option<&Tokens>,
    ) -> Result<Tokens, DriveError> {
        if !response.token_type.eq_ignore_ascii_case("Bearer")
            || !valid_token(&response.access_token)
            || response.expires_in == 0
            || response.expires_in > 86400
            || response.scope.as_ref().is_some_and(|scope| {
                !scope
                    .split_whitespace()
                    .any(|part| part == APP_FOLDER_SCOPE || part == "Files.ReadWrite.AppFolder")
            })
        {
            return Err(DriveError::InvalidResponse);
        }
        let refresh_token = response
            .refresh_token
            .or_else(|| previous.map(|tokens| tokens.refresh_token.clone()))
            .filter(|token| valid_token(token))
            .ok_or(DriveError::ReauthorizationNeeded)?;
        let tokens = Tokens {
            client_binding: lexique_sync::sha256(self.client_id.as_bytes()),
            access_token: response.access_token,
            refresh_token,
            expires_at: now()?
                .checked_add(response.expires_in)
                .ok_or(DriveError::InvalidResponse)?,
        };
        let encoded = Zeroizing::new(
            serde_json::to_string(&tokens).map_err(|_| DriveError::InvalidResponse)?,
        );
        self.credentials
            .write(SLOT, &encoded)
            .map_err(|_| DriveError::CredentialUnavailable)?;
        Ok(tokens)
    }

    pub(crate) async fn access_token(&self) -> Result<Zeroizing<String>, DriveError> {
        let mut tokens = self.tokens.lock().await;
        if tokens.is_none() {
            *tokens = Some(self.load()?);
        }
        let previous = tokens.as_ref().ok_or(DriveError::ReauthorizationNeeded)?;
        if previous.expires_at <= now()?.saturating_add(30) {
            let response = self
                .token_request(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", previous.refresh_token.as_str()),
                ])
                .await?;
            *tokens = Some(self.persist(response, Some(previous))?);
        }
        Ok(tokens
            .as_ref()
            .ok_or(DriveError::ReauthorizationNeeded)?
            .access_token
            .clone())
    }

    fn load(&self) -> Result<Tokens, DriveError> {
        self.load_optional()?
            .ok_or(DriveError::ReauthorizationNeeded)
    }

    fn load_optional(&self) -> Result<Option<Tokens>, DriveError> {
        let Some(stored) = self
            .credentials
            .read(SLOT)
            .map(|value| value.map(Zeroizing::new))
            .map_err(|error| DriveError::CredentialReadFailed(error.into()))?
        else {
            return Ok(None);
        };
        let tokens: Tokens =
            serde_json::from_str(&stored).map_err(|_| DriveError::ReauthorizationNeeded)?;
        if tokens.client_binding != lexique_sync::sha256(self.client_id.as_bytes())
            || !valid_token(&tokens.refresh_token)
            || !valid_token(&tokens.access_token)
        {
            return Err(DriveError::ReauthorizationNeeded);
        }
        Ok(Some(tokens))
    }

    pub(crate) async fn disconnect(&self) -> Result<(), DriveError> {
        let mut tokens = self.tokens.lock().await;
        let result = self
            .credentials
            .clear(SLOT)
            .map_err(|error| DriveError::DisconnectCleanup {
                cause: None,
                cleanup: error.into(),
            });
        *tokens = None;
        result
    }
}

impl PendingAuthorization {
    pub(crate) fn authorization_url(&self) -> &str {
        self.url.as_str()
    }

    pub(crate) async fn open_browser(&self) -> Result<(), DriveError> {
        let url = self.url.to_string();
        tokio::task::spawn_blocking(move || {
            crate::dictionary_links::open(&url).map_err(|_| DriveError::BrowserUnavailable)
        })
        .await
        .map_err(|_| DriveError::BrowserUnavailable)?
    }

    async fn callback(&self) -> Result<Zeroizing<String>, DriveError> {
        let (mut socket, address) = self
            .listener
            .accept()
            .await
            .map_err(|_| DriveError::Transport)?;
        if !address.ip().is_loopback() {
            return Err(DriveError::CallbackRejected);
        }
        let mut request = Zeroizing::new(Vec::new());
        loop {
            let mut chunk = [0; 1024];
            let count = socket
                .read(&mut chunk)
                .await
                .map_err(|_| DriveError::Transport)?;
            if count == 0 || request.len() + count > 8192 {
                return Err(DriveError::CallbackRejected);
            }
            request.extend_from_slice(&chunk[..count]);
            if request.windows(4).any(|part| part == b"\r\n\r\n") {
                break;
            }
        }
        let result = self.validate_callback(&request);
        let (status, text) = if result.is_ok() {
            ("200 OK", "Authorization received. You may close this tab.")
        } else {
            ("400 Bad Request", "Authorization callback rejected.")
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
        socket
            .write_all(response.as_bytes())
            .await
            .map_err(|_| DriveError::Transport)?;
        result
    }

    fn validate_callback(&self, request: &[u8]) -> Result<Zeroizing<String>, DriveError> {
        let request = std::str::from_utf8(request).map_err(|_| DriveError::CallbackRejected)?;
        let mut lines = request.lines();
        let first: Vec<_> = lines
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        if first.len() != 3
            || first[0] != "GET"
            || first[2] != "HTTP/1.1"
            || !first[1].starts_with("/oauth/callback?")
        {
            return Err(DriveError::CallbackRejected);
        }
        let redirect = Url::parse(&self.redirect_uri).map_err(|_| DriveError::CallbackRejected)?;
        let hosts: Vec<_> = lines
            .take_while(|line| !line.is_empty())
            .filter_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.eq_ignore_ascii_case("host").then_some(value.trim())
            })
            .collect();
        let host = format!(
            "localhost:{}",
            redirect.port().ok_or(DriveError::CallbackRejected)?
        );
        if hosts != [host.as_str()] {
            return Err(DriveError::CallbackRejected);
        }
        let mut query = std::collections::BTreeMap::new();
        for (key, value) in form_urlencoded::parse(first[1]["/oauth/callback?".len()..].as_bytes())
        {
            if query
                .insert(key.into_owned(), Zeroizing::new(value.into_owned()))
                .is_some()
            {
                return Err(DriveError::CallbackRejected);
            }
        }
        if query.get("state").map(|state| state.as_str()) != Some(self.state.as_str()) {
            return Err(DriveError::CallbackRejected);
        }
        if query.contains_key("error") {
            if query.get("error_description").is_some_and(|description| {
                ["AADSTS65001", "AADSTS65004", "AADSTS90094"]
                    .iter()
                    .any(|code| description.contains(code))
            }) {
                return Err(DriveError::AdministratorConsentRequired);
            }
            return Err(DriveError::AuthorizationDenied);
        }
        query
            .remove("code")
            .filter(|code| {
                !code.is_empty() && code.len() <= 4096 && !code.chars().any(char::is_control)
            })
            .ok_or(DriveError::CallbackRejected)
    }
}

fn validate_endpoint(endpoint: &str) -> Result<Url, DriveError> {
    let url = Url::parse(endpoint).map_err(|_| DriveError::InvalidInput)?;
    if url.scheme() == "https" {
        return Ok(url);
    }
    #[cfg(test)]
    if url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "localhost")) {
        return Ok(url);
    }
    Err(DriveError::InvalidInput)
}

fn push_form_component(out: &mut String, value: &str) {
    use std::fmt::Write as _;
    for byte in value.as_bytes() {
        match *byte {
            b' ' => out.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(*byte as char);
            }
            other => {
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
}

fn encode_form(form: &[(&str, &str)]) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::new());
    for (index, (key, value)) in form.iter().enumerate() {
        if index > 0 {
            out.push('&');
        }
        push_form_component(&mut out, key);
        out.push('=');
        push_form_component(&mut out, value);
    }
    out
}

fn valid_token(token: &str) -> bool {
    !token.is_empty() && token.len() <= 16384 && token.bytes().all(|b| b.is_ascii_graphic())
}

fn now() -> Result<u64, DriveError> {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|_| DriveError::InvalidInput)
}

fn random_secret() -> Result<Zeroizing<String>, DriveError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| DriveError::Transport)?;
    let encoded = Zeroizing::new(URL_SAFE_NO_PAD.encode(bytes));
    zeroize::Zeroize::zeroize(&mut bytes);
    Ok(encoded)
}
