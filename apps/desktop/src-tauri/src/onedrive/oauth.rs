use crate::cloud_error::CloudError;
use crate::cloud_http::{self as http, Http};
use crate::translation_store::{CredentialStore, ONEDRIVE_OAUTH_SLOT as SLOT};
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
    ) -> Result<Self, CloudError> {
        if !super::valid_client_id(&client_id) {
            return Err(CloudError::ConfigurationNeeded);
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

    pub(crate) async fn begin(&self) -> Result<PendingAuthorization, CloudError> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| CloudError::Transport)?;
        let redirect_uri = format!(
            "http://localhost:{}/oauth/callback",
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
                    return Err(CloudError::AdministratorConsentRequired);
                }
                match error.error.as_str() {
                    "invalid_grant" => return Err(CloudError::ReauthorizationNeeded),
                    "invalid_client" | "unauthorized_client" | "invalid_scope" => {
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
            || response.scope.as_ref().is_some_and(|scope| {
                !scope
                    .split_whitespace()
                    .any(|part| part == APP_FOLDER_SCOPE || part == "Files.ReadWrite.AppFolder")
            })
        {
            return Err(CloudError::InvalidResponse);
        }
        let refresh_token = response
            .refresh_token
            .or_else(|| previous.map(|tokens| tokens.refresh_token.clone()))
            .filter(|token| valid_token(token))
            .ok_or(CloudError::ReauthorizationNeeded)?;
        let tokens = Tokens {
            client_binding: lexique_sync::sha256(self.client_id.as_bytes()),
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
        let Some(stored) = self
            .credentials
            .read(SLOT)
            .map(|value| value.map(Zeroizing::new))
            .map_err(|error| CloudError::CredentialReadFailed(error.into()))?
        else {
            return Ok(None);
        };
        let tokens: Tokens =
            serde_json::from_str(&stored).map_err(|_| CloudError::ReauthorizationNeeded)?;
        if tokens.client_binding != lexique_sync::sha256(self.client_id.as_bytes())
            || !valid_token(&tokens.refresh_token)
            || !valid_token(&tokens.access_token)
        {
            return Err(CloudError::ReauthorizationNeeded);
        }
        Ok(Some(tokens))
    }

    pub(crate) async fn disconnect(&self) -> Result<(), CloudError> {
        let mut tokens = self.tokens.lock().await;
        let result = self
            .credentials
            .clear(SLOT)
            .map_err(|error| CloudError::DisconnectCleanup {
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
            if query.get("error_description").is_some_and(|description| {
                ["AADSTS65001", "AADSTS65004", "AADSTS90094"]
                    .iter()
                    .any(|code| description.contains(code))
            }) {
                return Err(CloudError::AdministratorConsentRequired);
            }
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
    !token.is_empty() && token.len() <= 16384 && token.bytes().all(|b| b.is_ascii_graphic())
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
