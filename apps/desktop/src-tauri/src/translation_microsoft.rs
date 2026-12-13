use crate::translation_deepl::TranslationResult;
use crate::translation_keyless::{self, Adapter, ChunkTranslation};
use cookie_store::CookieStore;
use reqwest::Url;
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

pub(crate) const HOST: &str = "www.bing.com";
const ENDPOINT: &str = "https://www.bing.com/translator";
static MICROSOFT: OnceLock<Result<Microsoft, &'static str>> = OnceLock::new();
#[cfg(test)]
pub(crate) static TEST_ENDPOINT: OnceLock<String> = OnceLock::new();

pub(crate) async fn translate(
    text: &str,
    source: &str,
    target: &str,
    emit: impl FnMut(&str, &str, &str),
) -> Result<TranslationResult, &'static str> {
    MICROSOFT
        .get_or_init(Microsoft::new)
        .as_ref()
        .map_err(|error| *error)?
        .translate(text, source, target, emit)
        .await
}

struct Microsoft {
    client: reqwest::Client,
    cached: Mutex<Option<Session>>,
    #[cfg(test)]
    endpoint: Option<String>,
}

impl Microsoft {
    fn new() -> Result<Self, &'static str> {
        Ok(Self {
            client: translation_keyless::client()?,
            cached: Mutex::new(None),
            #[cfg(test)]
            endpoint: TEST_ENDPOINT.get().cloned(),
        })
    }

    async fn translate(
        &self,
        text: &str,
        source: &str,
        target: &str,
        emit: impl FnMut(&str, &str, &str),
    ) -> Result<TranslationResult, &'static str> {
        let operation = Operation {
            microsoft: self,
            refreshed: AtomicBool::new(false),
        };
        translation_keyless::translate(&operation, text, source, target, emit).await
    }

    fn request(
        &self,
        method: reqwest::Method,
        url: &Url,
        cookies: &CookieStore,
    ) -> reqwest::RequestBuilder {
        let endpoint = url.clone();
        #[cfg(test)]
        let endpoint = self.endpoint.as_ref().map_or(endpoint, |endpoint| {
            let mut endpoint = Url::parse(endpoint).unwrap();
            endpoint.set_path(url.path());
            endpoint.set_query(url.query());
            endpoint
        });
        let mut request = self
            .client
            .request(method, endpoint)
            .header(reqwest::header::HOST, url.host_str().unwrap_or_default())
            .header(reqwest::header::USER_AGENT, "Mozilla/5.0");
        let cookies = cookies
            .get_request_values(url)
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        if !cookies.is_empty() {
            request = request.header(reqwest::header::COOKIE, cookies);
        }
        request
    }

    async fn session(&self) -> Result<Session, &'static str> {
        let mut url = Url::parse(ENDPOINT).map_err(|_| "invalid_response")?;
        let mut cookies = CookieStore::default();
        let mut hops = 0;
        let response = loop {
            let response = self
                .request(reqwest::Method::GET, &url, &cookies)
                .send()
                .await
                .map_err(|_| "network_or_timeout")?;
            receive_cookies(&mut cookies, &response, &url);
            if !response.status().is_redirection() {
                break response;
            }
            if hops == 3 {
                return Err("invalid_response");
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or("invalid_response")?;
            let next = url.join(location).map_err(|_| "invalid_response")?;
            if next.scheme() != "https"
                || !matches!(next.host_str(), Some("www.bing.com" | "cn.bing.com"))
                || next.port().is_some_and(|port| port != 443)
                || !next.username().is_empty()
                || next.password().is_some()
            {
                return Err("invalid_response");
            }
            url = next;
            hops += 1;
        };
        let bytes = translation_keyless::response(response, 1024 * 1024).await?;
        let html = std::str::from_utf8(&bytes).map_err(|_| "invalid_response")?;
        if let Ok(payload) = serde_json::from_slice::<serde_json::Value>(&bytes) {
            if show_captcha(&payload) {
                return Err("service_blocked_or_unavailable");
            }
            match payload
                .get(0)
                .unwrap_or(&payload)
                .get("StatusCode")
                .and_then(serde_json::Value::as_u64)
            {
                Some(401 | 403) => return Err("service_blocked_or_unavailable"),
                Some(429) => return Err("quota_or_rate_limited"),
                _ => {}
            }
        }
        let ig = quoted(html, "IG:")?;
        let iid = quoted(html, "data-iid=")?;
        let helper = html
            .split_once("params_AbusePreventionHelper")
            .ok_or("invalid_response")?
            .1;
        let helper = helper
            .split_once('=')
            .ok_or("invalid_response")?
            .1
            .trim_start();
        let end = helper.find(']').ok_or("invalid_response")?;
        let params: serde_json::Value =
            serde_json::from_str(&helper[..=end]).map_err(|_| "invalid_response")?;
        let key = params
            .get(0)
            .and_then(serde_json::Value::as_u64)
            .ok_or("invalid_response")?;
        let token = params
            .get(1)
            .and_then(serde_json::Value::as_str)
            .filter(|token| !token.is_empty())
            .ok_or("invalid_response")?
            .to_string();
        let lifetime = params
            .get(2)
            .and_then(serde_json::Value::as_u64)
            .filter(|value| *value > 0)
            .ok_or("invalid_response")?;
        let expires_at = UNIX_EPOCH
            .checked_add(Duration::from_millis(key))
            .and_then(|issued| issued.checked_add(Duration::from_millis(lifetime)))
            .ok_or("invalid_response")?;
        Ok(Session {
            url,
            ig,
            iid,
            key,
            token,
            cookies,
            expires_at,
        })
    }

    async fn post(
        &self,
        session: &mut Session,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<ChunkTranslation, PostError> {
        let mut url = session.url.clone();
        url.set_path("/ttranslatev3");
        url.set_query(None);
        url.query_pairs_mut().extend_pairs([
            ("isVertical", "1"),
            ("IG", session.ig.as_str()),
            ("IID", session.iid.as_str()),
        ]);
        let key = session.key.to_string();
        let body = form_urlencoded::Serializer::new(String::new())
            .extend_pairs([
                ("fromLang", bing_language(source)),
                ("text", text),
                ("to", bing_language(target)),
                ("token", session.token.as_str()),
                ("key", key.as_str()),
            ])
            .finish();
        let response = self
            .request(reqwest::Method::POST, &url, &session.cookies)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .header(reqwest::header::REFERER, session.url.as_str())
            .body(body)
            .send()
            .await
            .map_err(|_| "network_or_timeout")?;
        receive_cookies(&mut session.cookies, &response, &url);
        let status = response.status().as_u16();
        let bytes =
            translation_keyless::body(response, translation_keyless::RESPONSE_LIMIT).await?;
        let body = String::from_utf8_lossy(&bytes);
        if body.trim_start().starts_with('<') && translation_keyless::blocked_message(&body) {
            return Err(PostError::Failed("service_blocked_or_unavailable"));
        }
        let payload = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
        if payload.as_ref().is_some_and(show_captcha) {
            return Err(PostError::Failed("service_blocked_or_unavailable"));
        }
        if matches!(status, 401 | 403) {
            return Err(PostError::Rejected);
        }
        if status == 429 {
            return Err(PostError::Failed("quota_or_rate_limited"));
        }
        if status != 200 {
            return Err(PostError::Failed("invalid_response"));
        }
        let payload = payload.ok_or("invalid_response")?;
        let status = payload.get(0).unwrap_or(&payload);
        match status.get("StatusCode").and_then(serde_json::Value::as_u64) {
            Some(401 | 403) => return Err(PostError::Rejected),
            Some(429) => return Err(PostError::Failed("quota_or_rate_limited")),
            Some(code) if code != 200 => return Err(PostError::Failed("invalid_response")),
            _ => {}
        }
        let item = payload.get(0).ok_or("invalid_response")?;
        let translated = item
            .get("translations")
            .and_then(|value| value.get(0))
            .and_then(|value| value.get("text"))
            .and_then(serde_json::Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .ok_or("invalid_response")?;
        let detected = item
            .get("detectedLanguage")
            .and_then(|value| value.get("language"))
            .and_then(serde_json::Value::as_str)
            .or_else(|| (source != "auto").then_some(source))
            .ok_or("invalid_response")?;
        let mut subtags = detected.split('-');
        let primary = subtags.next().unwrap_or_default();
        if !(2..=3).contains(&primary.len())
            || detected.len() > 15
            || !primary.bytes().all(|ch| ch.is_ascii_alphabetic())
            || subtags.any(|tag| {
                tag.is_empty() || tag.len() > 8 || !tag.bytes().all(|ch| ch.is_ascii_alphanumeric())
            })
        {
            return Err(PostError::Failed("invalid_response"));
        }
        Ok(ChunkTranslation {
            text: translated.into(),
            detected_source: detected.into(),
        })
    }
}

struct Session {
    url: Url,
    ig: String,
    iid: String,
    key: u64,
    token: String,
    cookies: CookieStore,
    expires_at: SystemTime,
}

fn receive_cookies(cookies: &mut CookieStore, response: &reqwest::Response, url: &Url) {
    for value in response.headers().get_all(reqwest::header::SET_COOKIE) {
        if let Ok(value) = value.to_str() {
            let _ = cookies.parse(value, url);
        }
    }
}

fn show_captcha(payload: &serde_json::Value) -> bool {
    payload
        .get(0)
        .unwrap_or(payload)
        .get("ShowCaptcha")
        .and_then(serde_json::Value::as_bool)
        == Some(true)
}

fn quoted(html: &str, marker: &str) -> Result<String, &'static str> {
    let value = html
        .split_once(marker)
        .ok_or("invalid_response")?
        .1
        .trim_start();
    let quote = value
        .chars()
        .next()
        .filter(|quote| matches!(quote, '"' | '\''))
        .ok_or("invalid_response")?;
    let value = value[1..].split_once(quote).ok_or("invalid_response")?.0;
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err("invalid_response");
    }
    Ok(value.into())
}

fn bing_language(language: &str) -> &str {
    match language {
        "auto" => "auto-detect",
        "zh-CN" => "zh-Hans",
        _ => language,
    }
}

struct Operation<'a> {
    microsoft: &'a Microsoft,
    refreshed: AtomicBool,
}

enum PostError {
    Rejected,
    Failed(&'static str),
}

impl From<&'static str> for PostError {
    fn from(error: &'static str) -> Self {
        Self::Failed(error)
    }
}

impl Adapter for Operation<'_> {
    fn chunk_limit(&self) -> usize {
        1000
    }
    async fn request(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<ChunkTranslation, &'static str> {
        let mut cached = self.microsoft.cached.lock().await;
        loop {
            if cached.is_none() {
                *cached = Some(self.microsoft.session().await?);
            }
            if cached
                .as_ref()
                .is_some_and(|session| SystemTime::now() >= session.expires_at)
            {
                *cached = None;
                if self.refreshed.swap(true, Ordering::Relaxed) {
                    return Err("service_blocked_or_unavailable");
                }
                continue;
            }
            match self
                .microsoft
                .post(
                    cached.as_mut().ok_or("invalid_response")?,
                    text,
                    source,
                    target,
                )
                .await
            {
                Ok(result) => return Ok(result),
                Err(PostError::Rejected) => {
                    *cached = None;
                    if self.refreshed.swap(true, Ordering::Relaxed) {
                        return Err("service_blocked_or_unavailable");
                    }
                }
                Err(PostError::Failed(error)) => {
                    if error == "service_blocked_or_unavailable" {
                        *cached = None;
                    }
                    return Err(error);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
