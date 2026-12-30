use crate::cloud_error::CloudError;
use crate::cloud_http::{self as http, Http};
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
use tokio::{net::TcpListener, sync::Mutex};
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
    ) -> Result<Self, CloudError> {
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

    pub(crate) async fn begin(&self) -> Result<PendingAuthorization, CloudError> {
        self.config.require_secret()?;
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| CloudError::Transport)?;
        let redirect_uri = format!(
            "http://127.0.0.1:{}/oauth/callback",
            listener
                .local_addr()
                .map_err(|_| CloudError::Transport)?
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

    pub(crate) async fn finish(&self, pending: PendingAuthorization) -> Result<(), CloudError> {
        let code = tokio::time::timeout(Duration::from_secs(180), pending.callback())
            .await
            .map_err(|_| CloudError::Timeout)??;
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

    async fn token_request(&self, form: &[(&str, &str)]) -> Result<TokenResponse, CloudError> {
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
                    "invalid_grant" => return Err(CloudError::ReauthorizationNeeded),
                    "invalid_client" | "unauthorized_client" => {
                        return Err(CloudError::ConfigurationNeeded);
                    }
                    _ => (),
                }
            }
            return Err(CloudError::Http(status));
        }
        http::json(response).await
    }

    fn persist(
        &self,
        response: TokenResponse,
        previous: Option<&Tokens>,
    ) -> Result<Tokens, CloudError> {
        if !response.token_type.eq_ignore_ascii_case("Bearer")
            || !valid_token(&response.access_token)
            || response.expires_in == 0
            || response.expires_in > 86400
            || response
                .scope
                .as_ref()
                .is_some_and(|scope| scope.split_whitespace().collect::<Vec<_>>() != [DRIVE_SCOPE])
        {
            return Err(CloudError::InvalidResponse);
        }
        let refresh_token = response
            .refresh_token
            .or_else(|| previous.map(|tokens| tokens.refresh_token.clone()))
            .filter(|token| valid_token(token))
            .ok_or(CloudError::ReauthorizationNeeded)?;
        let tokens = Tokens {
            client_binding: lexique_sync::sha256(self.config.client_id.as_bytes()),
            access_token: response.access_token,
            refresh_token,
            expires_at: now()?
                .checked_add(response.expires_in)
                .ok_or(CloudError::InvalidResponse)?,
        };
        let encoded = Zeroizing::new(
            serde_json::to_string(&tokens).map_err(|_| CloudError::InvalidResponse)?,
        );
        self.credentials
            .write(SLOT, &encoded)
            .map_err(|_| CloudError::CredentialUnavailable)?;
        Ok(tokens)
    }

    pub(crate) async fn access_token(&self) -> Result<Zeroizing<String>, CloudError> {
        let mut tokens = self.tokens.lock().await;
        if tokens.is_none() {
            *tokens = Some(self.load()?);
        }
        let previous = tokens.as_ref().ok_or(CloudError::ReauthorizationNeeded)?;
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
            .ok_or(CloudError::ReauthorizationNeeded)?
            .access_token
            .clone())
    }

    fn load(&self) -> Result<Tokens, CloudError> {
        self.load_optional()?
            .ok_or(CloudError::ReauthorizationNeeded)
    }

    fn load_optional(&self) -> Result<Option<Tokens>, CloudError> {
        let Some(stored) =
            read_sync_credential(self.credentials.as_ref(), SLOT, LEGACY_GOOGLE_OAUTH_SLOT)
                .map_err(|error| CloudError::CredentialReadFailed(error.into()))?
        else {
            return Ok(None);
        };
        let tokens: Tokens =
            serde_json::from_str(&stored).map_err(|_| CloudError::ReauthorizationNeeded)?;
        if tokens.client_binding != lexique_sync::sha256(self.config.client_id.as_bytes())
            || !valid_token(&tokens.refresh_token)
            || !valid_token(&tokens.access_token)
        {
            return Err(CloudError::ReauthorizationNeeded);
        }
        Ok(Some(tokens))
    }

    pub(crate) async fn disconnect(&self) -> Result<(), CloudError> {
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
                        Ok(response) => Err(CloudError::Http(response.status().as_u16())),
                        Err(error) => Err(error),
                    }
                }
                Err(error) => Err(error),
            }
        } else {
            Ok(())
        };
        let cleared = clear_google_oauth(self.credentials.as_ref())
            .map_err(crate::cloud_error::CredentialStoreError::from);
        *tokens = None;
        match (result, cleared) {
            (result, Err(cleanup)) => Err(CloudError::DisconnectCleanup {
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

    pub(crate) async fn open_browser(&self) -> Result<(), CloudError> {
        crate::oauth_loopback::open_browser(self.url.to_string()).await
    }

    async fn callback(&self) -> Result<Zeroizing<String>, CloudError> {
        crate::oauth_loopback::receive(&self.listener, |request| self.validate_callback(request))
            .await
    }

    fn validate_callback(&self, request: &[u8]) -> Result<Zeroizing<String>, CloudError> {
        let mut query =
            crate::oauth_loopback::validate_request(request, &self.redirect_uri, &self.state)?;
        if query.contains_key("error") {
            return Err(CloudError::AuthorizationDenied);
        }
        crate::oauth_loopback::authorization_code(&mut query)
    }
}

fn validate_endpoint(endpoint: &str) -> Result<Url, CloudError> {
    let url = Url::parse(endpoint).map_err(|_| CloudError::InvalidInput)?;
    if url.scheme() == "https" {
        return Ok(url);
    }
    #[cfg(test)]
    if url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "localhost")) {
        return Ok(url);
    }
    Err(CloudError::InvalidInput)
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

fn now() -> Result<u64, CloudError> {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|_| CloudError::InvalidInput)
}

fn random_secret() -> Result<Zeroizing<String>, CloudError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| CloudError::Transport)?;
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

    pub(super) fn new(client_id: String, client_secret: String) -> Result<Self, CloudError> {
        let client_secret = Zeroizing::new(client_secret);
        if !config::valid_client_id(&client_id)
            || (!client_secret.is_empty() && !valid_token(&client_secret))
        {
            return Err(CloudError::ConfigurationNeeded);
        }
        Ok(Self {
            client_id,
            secret: SecretSource::Memory((!client_secret.is_empty()).then_some(client_secret)),
        })
    }

    pub(crate) fn resolve(byo: Option<Self>) -> Result<Self, CloudError> {
        let path = std::env::var_os("LEXIQUE_GOOGLE_OAUTH_CONFIG").map(std::path::PathBuf::from);
        Self::resolve_sources(byo, path.as_deref(), PACKAGED_CONFIG)
    }

    pub(super) fn resolve_sources(
        byo: Option<Self>,
        external: Option<&std::path::Path>,
        packaged: &[u8],
    ) -> Result<Self, CloudError> {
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

    pub(crate) fn byo(client_id: String) -> Result<Self, CloudError> {
        Self::new(client_id, String::new())
    }

    pub(crate) fn settings(client_id: String, client_secret: String) -> Result<Self, CloudError> {
        let config = Self::new(client_id, client_secret)?;
        config.require_secret()?;
        Ok(config)
    }

    fn require_secret(&self) -> Result<Zeroizing<String>, CloudError> {
        self.client_secret()?.ok_or(CloudError::ConfigurationNeeded)
    }

    pub(crate) fn from_external(path: &std::path::Path) -> Result<Self, CloudError> {
        let installed = external_config(path)?;
        Ok(Self {
            client_id: installed.client_id,
            secret: SecretSource::External(path.into()),
        })
    }

    fn client_secret(&self) -> Result<Option<Zeroizing<String>>, CloudError> {
        match &self.secret {
            SecretSource::Memory(secret) => Ok(secret.clone()),
            SecretSource::External(path) => {
                let config = external_config(path)?;
                if config.client_id != self.client_id {
                    return Err(CloudError::ConfigurationNeeded);
                }
                Ok(config.client_secret)
            }
        }
    }
}

fn external_config(path: &std::path::Path) -> Result<InstalledConfig, CloudError> {
    config::read(path).map_err(|_| CloudError::ConfigurationNeeded)
}

#[test]
#[ignore = "requires a private compile-time Desktop OAuth configuration"]
fn compiled_default_resolves_without_runtime_configuration() {
    assert!(std::env::var_os("LEXIQUE_GOOGLE_OAUTH_CONFIG").is_none());
    assert!(!PACKAGED_CONFIG.is_empty());
    assert!(OAuthConfig::resolve(None).is_ok());
}

fn decode_config(bytes: &[u8]) -> Result<InstalledConfig, CloudError> {
    config::decode(bytes).map_err(|_| CloudError::ConfigurationNeeded)
}
