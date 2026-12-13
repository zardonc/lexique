use crate::translation_deepl::TranslationResult;
use crate::translation_keyless::{self, Adapter, ChunkTranslation};

pub(crate) const HOST: &str = "translate.googleapis.com";
const ENDPOINT: &str = "https://translate.googleapis.com/translate_a/single";

#[cfg(test)]
static TEST_ENDPOINT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub(crate) async fn translate(
    text: &str,
    source: &str,
    target: &str,
    emit: impl FnMut(&str, &str, &str),
) -> Result<TranslationResult, &'static str> {
    let endpoint = ENDPOINT;
    #[cfg(test)]
    let endpoint = TEST_ENDPOINT.get().map_or(endpoint, String::as_str);
    translate_at(endpoint, text, source, target, emit).await
}

async fn translate_at(
    endpoint: &str,
    text: &str,
    source: &str,
    target: &str,
    emit: impl FnMut(&str, &str, &str),
) -> Result<TranslationResult, &'static str> {
    let adapter = Google {
        client: translation_keyless::client()?,
        endpoint,
    };
    translation_keyless::translate(&adapter, text, source, target, emit).await
}

struct Google<'a> {
    client: reqwest::Client,
    endpoint: &'a str,
}

impl Adapter for Google<'_> {
    fn chunk_limit(&self) -> usize {
        4000
    }

    async fn request(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<ChunkTranslation, &'static str> {
        let body = form_urlencoded::Serializer::new(String::new())
            .extend_pairs([
                ("client", "gtx"),
                ("dt", "t"),
                ("sl", source),
                ("tl", target),
                ("q", text),
            ])
            .finish();
        let response = self
            .client
            .post(self.endpoint)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body)
            .send()
            .await
            .map_err(|_| "network_or_timeout")?;
        let bytes = crate::translation_keyless::response(
            response,
            crate::translation_keyless::RESPONSE_LIMIT,
        )
        .await?;
        let payload: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| "invalid_response")?;
        if payload
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(serde_json::Value::as_str)
            .is_some_and(translation_keyless::blocked_message)
        {
            return Err("service_blocked_or_unavailable");
        }
        let segments = payload
            .get(0)
            .and_then(serde_json::Value::as_array)
            .ok_or("invalid_response")?;
        let mut translated = String::new();
        for segment in segments {
            translated.push_str(
                segment
                    .get(0)
                    .and_then(serde_json::Value::as_str)
                    .ok_or("invalid_response")?,
            );
        }
        let detected = payload
            .get(2)
            .and_then(serde_json::Value::as_str)
            .ok_or("invalid_response")?;
        let mut subtags = detected.split('-');
        let primary = subtags.next().unwrap_or_default();
        if translated.trim().is_empty()
            || !(2..=3).contains(&primary.len())
            || detected.len() > 15
            || !primary.bytes().all(|ch| ch.is_ascii_alphabetic())
            || subtags.any(|tag| {
                tag.is_empty() || tag.len() > 8 || !tag.bytes().all(|ch| ch.is_ascii_alphanumeric())
            })
        {
            return Err("invalid_response");
        }
        Ok(ChunkTranslation {
            text: translated,
            detected_source: detected.into(),
        })
    }
}

#[cfg(test)]
mod tests;
