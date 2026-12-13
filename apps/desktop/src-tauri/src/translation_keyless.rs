use std::time::Duration;

pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const TOTAL_TIMEOUT: Duration = Duration::from_secs(90);
pub(crate) const RESPONSE_LIMIT: usize = 256 * 1024;

#[cfg(test)]
pub(crate) mod test_http;

pub(crate) struct ChunkTranslation {
    pub text: String,
    pub detected_source: String,
}

pub(crate) trait Adapter {
    fn chunk_limit(&self) -> usize;
    async fn request(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<ChunkTranslation, &'static str>;
}

pub(crate) async fn translate(
    adapter: &impl Adapter,
    text: &str,
    source: &str,
    target: &str,
    mut emit: impl FnMut(&str, &str, &str),
) -> Result<crate::translation_deepl::TranslationResult, &'static str> {
    if !crate::translation_deepl::valid_text(text)
        || !matches!(source, "auto" | "fr" | "zh-CN" | "en")
        || !matches!(target, "fr" | "zh-CN" | "en")
    {
        return Err("invalid_request");
    }
    tokio::time::timeout(TOTAL_TIMEOUT, async {
        let input = text.trim_start_matches(char::is_whitespace);
        let leading = &text[..text.len() - input.len()];
        let mut chunks = chunks(input, adapter.chunk_limit()).into_iter();
        let first = chunks.next().ok_or("invalid_request")?;
        let mut translated = adapter.request(first.text, source, target).await?;
        let detected = language(&translated.detected_source);
        let reported_source = if source == "auto" { detected } else { source };
        let locked_source = if reported_source == "auto" {
            translated.detected_source.clone()
        } else {
            reported_source.into()
        };
        let target = if source == "auto" && target != "fr" && detected == target {
            translated = adapter.request(first.text, &locked_source, "fr").await?;
            "fr"
        } else {
            target
        };
        let mut output = format!(
            "{leading}{}{separator}",
            translated.text,
            separator = first.separator
        );
        emit(&output, reported_source, target);
        for chunk in chunks {
            let translated = adapter.request(chunk.text, &locked_source, target).await?;
            let delta = format!(
                "{}{separator}",
                translated.text,
                separator = chunk.separator
            );
            emit(&delta, reported_source, target);
            output.push_str(&delta);
        }
        Ok(crate::translation_deepl::TranslationResult {
            text: output,
            source: reported_source.into(),
            target: target.into(),
        })
    })
    .await
    .map_err(|_| "network_or_timeout")?
}

struct Chunk<'a> {
    text: &'a str,
    separator: &'a str,
}

fn chunks(mut text: &str, limit: usize) -> Vec<Chunk<'_>> {
    let mut chunks = Vec::new();
    while !text.is_empty() {
        let end = text
            .char_indices()
            .nth(limit)
            .map_or(text.len(), |(index, _)| index);
        let prefix = &text[..end];
        let cut = if end == text.len() {
            end
        } else {
            prefix
                .rfind('\n')
                .filter(|index| *index > 0)
                .or_else(|| {
                    prefix.char_indices().rev().find_map(|(index, ch)| {
                        let next = index + ch.len_utf8();
                        (matches!(ch, '。' | '！' | '？')
                            || (matches!(ch, '.' | '!' | '?')
                                && text[next..].chars().next().is_none_or(char::is_whitespace)))
                        .then_some(next)
                    })
                })
                .or_else(|| prefix.rfind(char::is_whitespace).filter(|index| *index > 0))
                .unwrap_or(end)
        };
        let body = text[..cut].trim_end_matches(char::is_whitespace);
        let next = text.len() - text[cut..].trim_start_matches(char::is_whitespace).len();
        chunks.push(Chunk {
            text: body,
            separator: &text[body.len()..next],
        });
        text = &text[next..];
    }
    chunks
}

pub(crate) fn client() -> Result<reqwest::Client, &'static str> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "network_or_timeout")
}

pub(crate) async fn response(
    response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, &'static str> {
    let status = response.status().as_u16();
    match status {
        401 | 403 => return Err("service_blocked_or_unavailable"),
        429 => return Err("quota_or_rate_limited"),
        _ => {}
    }
    let bytes = body(response, limit).await?;
    let body = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
    if body.trim_start().starts_with('<') && blocked_message(&body) {
        return Err("service_blocked_or_unavailable");
    }
    if status != 200 {
        return Err("invalid_response");
    }
    Ok(bytes)
}

pub(crate) async fn body(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "network_or_timeout")? {
        if bytes.len() + chunk.len() > limit {
            return Err("invalid_response");
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(crate) fn blocked_message(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    message.contains("captcha") || message.contains("unusual traffic")
}

pub(crate) fn valid_detected_language(detected: &str) -> bool {
    let mut subtags = detected.split('-');
    let primary = subtags.next().unwrap_or_default();
    (2..=3).contains(&primary.len())
        && detected.len() <= 15
        && primary.bytes().all(|ch| ch.is_ascii_alphabetic())
        && subtags.all(|tag| {
            !tag.is_empty() && tag.len() <= 8 && tag.bytes().all(|ch| ch.is_ascii_alphanumeric())
        })
}

pub(crate) fn language(detected: &str) -> &'static str {
    match detected.to_ascii_lowercase().as_str() {
        "fr" => "fr",
        "zh" | "zh-cn" | "zh-hans" => "zh-CN",
        "en" => "en",
        _ => "auto",
    }
}
