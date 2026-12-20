use super::DriveError;
use super::http::{self, Http};
use crate::translation_store::{
    CredentialStore, GOOGLE_DRIVE_OAUTH_SLOT as SLOT, LEGACY_GOOGLE_OAUTH_SLOT, clear_google_oauth,
    read_sync_credential,
};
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

#[cfg(test)]
#[path = "../../google_oauth_build.rs"]
mod build_config;
const PACKAGED_CONFIG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/google-oauth.json"));

#[path = "../../google_oauth_config.rs"]
mod config;
use config::InstalledConfig;

pub(crate) const DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive.file";

// Desktop clients are public clients; PKCE remains required with a client secret.
pub(crate) struct OAuthConfig {
    pub(super) client_id: String,
    secret: SecretSource,
}

enum SecretSource {
    Memory(Option<Zeroizing<String>>),
    External(std::path::PathBuf),
}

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
    config: OAuthConfig,
    credentials: Arc<dyn CredentialStore + Send + Sync>,
    tokens: Mutex<Option<Tokens>>,
    pub(super) http: Http,
    authorization_url: String,
    token_url: String,
    revoke_url: String,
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
        config: OAuthConfig,
        credentials: Arc<dyn CredentialStore + Send + Sync>,
    ) -> Result<Self, DriveError> {
        Ok(Self {
            config,
            credentials,
            tokens: Mutex::new(None),
            http: Http::new()?,
            authorization_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            revoke_url: "https://oauth2.googleapis.com/revoke".into(),
        })
    }

    #[cfg(test)]
    pub(super) fn with_endpoints(mut self, base: &str) -> Self {
        self.authorization_url = format!("{base}/authorize");
        self.token_url = format!("{base}/token");
        self.revoke_url = format!("{base}/revoke");
        self
    }

    pub(crate) async fn begin(&self) -> Result<PendingAuthorization, DriveError> {
        self.config.require_secret()?;
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| DriveError::Transport)?;
        let redirect_uri = format!(
            "http://127.0.0.1:{}/oauth/callback",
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
            ("client_id", self.config.client_id.as_str()),
            ("redirect_uri", &redirect_uri),
            ("response_type", "code"),
            ("scope", DRIVE_SCOPE),
            ("state", state.as_str()),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("access_type", "offline"),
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
        form.push(("client_id", self.config.client_id.as_str()));
        let secret = self.config.require_secret()?;
        form.push(("client_secret", secret.as_str()));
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
            }
            let body = http::secret_bytes(response, 65536).await?;
            if let Ok(error) = serde_json::from_slice::<ErrorResponse>(&body) {
                match error.error.as_str() {
                    "invalid_grant" => return Err(DriveError::ReauthorizationNeeded),
                    "invalid_client" | "unauthorized_client" => {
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
            || response
                .scope
                .as_ref()
                .is_some_and(|scope| scope.split_whitespace().collect::<Vec<_>>() != [DRIVE_SCOPE])
        {
            return Err(DriveError::InvalidResponse);
        }
        let refresh_token = response
            .refresh_token
            .or_else(|| previous.map(|tokens| tokens.refresh_token.clone()))
            .filter(|token| valid_token(token))
            .ok_or(DriveError::ReauthorizationNeeded)?;
        let tokens = Tokens {
            client_binding: lexique_sync::sha256(self.config.client_id.as_bytes()),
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
        let Some(stored) =
            read_sync_credential(self.credentials.as_ref(), SLOT, LEGACY_GOOGLE_OAUTH_SLOT)
                .map_err(|error| DriveError::CredentialReadFailed(error.into()))?
        else {
            return Ok(None);
        };
        let tokens: Tokens =
            serde_json::from_str(&stored).map_err(|_| DriveError::ReauthorizationNeeded)?;
        if tokens.client_binding != lexique_sync::sha256(self.config.client_id.as_bytes())
            || !valid_token(&tokens.refresh_token)
            || !valid_token(&tokens.access_token)
        {
            return Err(DriveError::ReauthorizationNeeded);
        }
        Ok(Some(tokens))
    }

    pub(crate) async fn disconnect(&self) -> Result<(), DriveError> {
        let mut tokens = self.tokens.lock().await;
        let stored = if tokens.is_some() {
            Ok(None)
        } else {
            self.load_optional()
        };
        let token = tokens
            .as_ref()
            .or(stored.as_ref().ok().and_then(Option::as_ref));
        let result = if let Err(error) = stored.as_ref() {
            Err(error.clone())
        } else if let Some(token) = token {
            match validate_endpoint(&self.revoke_url) {
                Ok(revoke_url) => {
                    let body = encode_form(&[("token", token.refresh_token.as_str())]);
                    match self
                        .http
                        .send(
                            self.http
                                .client
                                .post(revoke_url)
                                .header("Content-Type", "application/x-www-form-urlencoded")
                                .body(http::secret_body(body)),
                            true,
                        )
                        .await
                    {
                        Ok(response) if response.status().is_success() => Ok(()),
                        Ok(response) => Err(DriveError::Http(response.status().as_u16())),
                        Err(error) => Err(error),
                    }
                }
                Err(error) => Err(error),
            }
        } else {
            Ok(())
        };
        let cleared = clear_google_oauth(self.credentials.as_ref())
            .map_err(super::CredentialStoreError::from);
        *tokens = None;
        match (result, cleared) {
            (result, Err(cleanup)) => Err(DriveError::DisconnectCleanup {
                cause: result.err().map(Box::new),
                cleanup,
            }),
            (Err(error), Ok(())) => Err(error),
            _ => Ok(()),
        }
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
            "127.0.0.1:{}",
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
    config::valid_secret(token)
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

impl OAuthConfig {
    pub(crate) fn client_id(&self) -> &str {
        &self.client_id
    }

    pub(crate) fn default_available() -> bool {
        let path = std::env::var_os("LEXIQUE_GOOGLE_OAUTH_CONFIG").map(std::path::PathBuf::from);
        Self::default_available_sources(path.as_deref(), PACKAGED_CONFIG)
    }

    pub(super) fn default_available_sources(
        external: Option<&std::path::Path>,
        packaged: &[u8],
    ) -> bool {
        Self::resolve_sources(None, external, packaged)
            .and_then(|config| config.require_secret().map(|_| ()))
            .is_ok()
    }

    pub(super) fn new(client_id: String, client_secret: String) -> Result<Self, DriveError> {
        let client_secret = Zeroizing::new(client_secret);
        if !config::valid_client_id(&client_id)
            || (!client_secret.is_empty() && !valid_token(&client_secret))
        {
            return Err(DriveError::ConfigurationNeeded);
        }
        Ok(Self {
            client_id,
            secret: SecretSource::Memory((!client_secret.is_empty()).then_some(client_secret)),
        })
    }

    pub(crate) fn resolve(byo: Option<Self>) -> Result<Self, DriveError> {
        let path = std::env::var_os("LEXIQUE_GOOGLE_OAUTH_CONFIG").map(std::path::PathBuf::from);
        Self::resolve_sources(byo, path.as_deref(), PACKAGED_CONFIG)
    }

    pub(super) fn resolve_sources(
        byo: Option<Self>,
        external: Option<&std::path::Path>,
        packaged: &[u8],
    ) -> Result<Self, DriveError> {
        let default = match external {
            Some(path) => Self::from_external(path),
            None => decode_config(packaged).map(|installed| Self {
                client_id: installed.client_id,
                secret: SecretSource::Memory(installed.client_secret),
            }),
        };
        if let Some(byo) = byo {
            if byo.client_secret()?.is_some() {
                return Ok(byo);
            }
            return match default {
                Ok(config) if config.client_id == byo.client_id => Ok(config),
                _ => Ok(byo),
            };
        }
        default
    }

    pub(crate) fn byo(client_id: String) -> Result<Self, DriveError> {
        Self::new(client_id, String::new())
    }

    pub(crate) fn settings(client_id: String, client_secret: String) -> Result<Self, DriveError> {
        let config = Self::new(client_id, client_secret)?;
        config.require_secret()?;
        Ok(config)
    }

    fn require_secret(&self) -> Result<Zeroizing<String>, DriveError> {
        self.client_secret()?.ok_or(DriveError::ConfigurationNeeded)
    }

    pub(crate) fn from_external(path: &std::path::Path) -> Result<Self, DriveError> {
        let installed = external_config(path)?;
        Ok(Self {
            client_id: installed.client_id,
            secret: SecretSource::External(path.into()),
        })
    }

    fn client_secret(&self) -> Result<Option<Zeroizing<String>>, DriveError> {
        match &self.secret {
            SecretSource::Memory(secret) => Ok(secret.clone()),
            SecretSource::External(path) => {
                let config = external_config(path)?;
                if config.client_id != self.client_id {
                    return Err(DriveError::ConfigurationNeeded);
                }
                Ok(config.client_secret)
            }
        }
    }
}

fn external_config(path: &std::path::Path) -> Result<InstalledConfig, DriveError> {
    config::read(path).map_err(|_| DriveError::ConfigurationNeeded)
}

#[test]
#[ignore = "requires a private compile-time Desktop OAuth configuration"]
fn compiled_default_resolves_without_runtime_configuration() {
    assert!(std::env::var_os("LEXIQUE_GOOGLE_OAUTH_CONFIG").is_none());
    assert!(!PACKAGED_CONFIG.is_empty());
    assert!(OAuthConfig::resolve(None).is_ok());
}

fn decode_config(bytes: &[u8]) -> Result<InstalledConfig, DriveError> {
    config::decode(bytes).map_err(|_| DriveError::ConfigurationNeeded)
}
