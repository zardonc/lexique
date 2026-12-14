use crate::translation_deepl::TranslationResult;
use crate::translation_keyless::{self, Adapter, ChunkTranslation};
use reqwest::Url;
use std::sync::OnceLock;

pub(crate) const HOST: &str = "edge.microsoft.com";
const ENDPOINT: &str = "https://edge.microsoft.com/translate/translatetext";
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
    #[cfg(test)]
    endpoint: Option<String>,
}

impl Microsoft {
    fn new() -> Result<Self, &'static str> {
        Ok(Self {
            client: translation_keyless::client()?,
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
        translation_keyless::translate(self, text, source, target, emit).await
    }
}

impl Adapter for Microsoft {
    fn chunk_limit(&self) -> usize {
        1000
    }

    async fn request(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<ChunkTranslation, &'static str> {
        let mut url = Url::parse(ENDPOINT).map_err(|_| "invalid_response")?;
        #[cfg(test)]
        if let Some(endpoint) = &self.endpoint {
            url = Url::parse(endpoint).map_err(|_| "invalid_response")?;
            url.set_path("/translate/translatetext");
        }
        url.query_pairs_mut().extend_pairs([
            ("to", edge_language(target)),
            ("isEnterpriseClient", "false"),
        ]);
        if source != "auto" {
            url.query_pairs_mut()
                .append_pair("from", edge_language(source));
        }
        let response = self
            .client
            .post(url)
            .header(reqwest::header::HOST, HOST)
            .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
            .json(&[text])
            .send()
            .await
            .map_err(|_| "network_or_timeout")?;
        let bytes =
            translation_keyless::response(response, translation_keyless::RESPONSE_LIMIT).await?;
        let payload: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| "invalid_response")?;
        let item = payload.get(0).unwrap_or(&payload);
        if item.get("ShowCaptcha").and_then(serde_json::Value::as_bool) == Some(true) {
            return Err("service_blocked_or_unavailable");
        }
        let error = item.get("error").unwrap_or(item);
        match error
            .get("code")
            .or_else(|| error.get("StatusCode"))
            .and_then(serde_json::Value::as_u64)
        {
            Some(401 | 403) => return Err("service_blocked_or_unavailable"),
            Some(429) => return Err("quota_or_rate_limited"),
            Some(code) if code != 200 => return Err("invalid_response"),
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
        if !translation_keyless::valid_detected_language(detected) {
            return Err("invalid_response");
        }
        Ok(ChunkTranslation {
            text: translated.into(),
            detected_source: detected.into(),
        })
    }
}

fn edge_language(language: &str) -> &str {
    match language {
        "zh-CN" => "zh-Hans",
        _ => language,
    }
}

#[cfg(test)]
mod tests;
