use crate::llm::{
    CancellationToken, LlmContentPart, LlmError, LlmFuture, LlmMessage, LlmProvider, LlmRequest,
    LlmResponse, LlmResponseFormat, LlmRole,
};

#[cfg(not(test))]
pub(crate) const STREAM_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
#[cfg(test)]
pub(crate) const STREAM_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(400);

const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_OUTPUT_CHARS: usize = 20_000;

pub(crate) fn endpoint(base: &str, model: &str, key: &str) -> Result<reqwest::Url, LlmError> {
    if base.trim().is_empty() || model.trim().is_empty() {
        return Err(LlmError::Unconfigured);
    }
    if base.len() > 512
        || base.chars().any(char::is_control)
        || model.trim().is_empty()
        || model.len() > 256
        || model.chars().any(char::is_control)
        || key.chars().any(char::is_control)
    {
        return Err(LlmError::InvalidRequest);
    }
    let mut url = reqwest::Url::parse(base).map_err(|_| LlmError::InvalidRequest)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(LlmError::InvalidRequest);
    }
    let loopback = is_loopback_base_url(base);
    if !loopback && url.scheme() != "https" {
        return Err(LlmError::InvalidRequest);
    }
    if !loopback && key.is_empty() {
        return Err(LlmError::CredentialMissing);
    }
    let mut path = url.path().trim_end_matches('/').to_owned();
    if !path.ends_with("/chat/completions") {
        path.push_str("/chat/completions");
    }
    url.set_path(&path);
    Ok(url)
}

pub(crate) fn is_loopback_base_url(base: &str) -> bool {
    let Some((_, rest)) = base.split_once("://") else {
        return false;
    };
    let Some(authority) = rest.split('/').next() else {
        return false;
    };
    let literal_host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            + "]"
    } else {
        authority
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    matches!(literal_host.as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

pub(crate) struct OpenAiCompatibleProvider {
    base_url: String,
    api_key: String,
    timeout: std::time::Duration,
}

impl OpenAiCompatibleProvider {
    pub(crate) fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            api_key: api_key.into(),
            timeout: STREAM_TIMEOUT,
        }
    }

    pub(crate) fn with_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

fn serialize_message(message: &LlmMessage) -> serde_json::Value {
    let role = match message.role {
        LlmRole::System => "system",
        LlmRole::User => "user",
        LlmRole::Assistant => "assistant",
    };
    if message.content.len() == 1 {
        if let LlmContentPart::Text(text) = &message.content[0] {
            return serde_json::json!({ "role": role, "content": text });
        }
    }
    let parts: Vec<serde_json::Value> = message
        .content
        .iter()
        .map(|part| match part {
            LlmContentPart::Text(text) => serde_json::json!({ "type": "text", "text": text }),
            LlmContentPart::ImageDataUrl { url, detail } => match detail {
                Some(detail) => serde_json::json!({
                    "type": "image_url",
                    "image_url": { "url": url, "detail": detail }
                }),
                None => serde_json::json!({ "type": "image_url", "image_url": { "url": url } }),
            },
        })
        .collect();
    serde_json::json!({ "role": role, "content": parts })
}

/// Strips zero or more leading `<think>...</think>` blocks (and any whitespace between/after them)
/// from a streaming buffer.
///
/// Returns `Ok(true)` once `pending` is ready to advance past leading thinking blocks,
/// `Ok(false)` when more streamed bytes are needed before deciding, or
/// `Err(LlmError::InvalidResponse)` if the stream finishes with an unclosed `<think>` tag.
pub(crate) fn strip_leading_think_blocks(
    pending: &mut String,
    skipping_ws: &mut bool,
    finished: bool,
) -> Result<bool, LlmError> {
    loop {
        if *skipping_ws {
            let start = pending.len() - pending.trim_start().len();
            pending.drain(..start);
            if pending.is_empty() && !finished {
                return Ok(false);
            }
            *skipping_ws = false;
        }
        let trimmed = pending.trim_start();
        if trimmed.starts_with("<think>") {
            if let Some(end) = pending.find("</think>") {
                pending.drain(..end + "</think>".len());
                *skipping_ws = true;
            } else if finished {
                return Err(LlmError::InvalidResponse);
            } else {
                return Ok(false);
            }
        } else if "<think>".starts_with(trimmed) && !finished {
            return Ok(false);
        } else {
            return Ok(true);
        }
    }
}

struct ThinkStripper {
    pending: String,
    skipping_ws: bool,
    done_prefix: bool,
    output_chars: usize,
}

impl ThinkStripper {
    fn new() -> Self {
        Self {
            pending: String::new(),
            skipping_ws: false,
            done_prefix: false,
            output_chars: 0,
        }
    }

    fn push(&mut self, chunk: &str) -> Result<String, LlmError> {
        self.pending.push_str(chunk);
        self.drain(false)
    }

    fn finish(&mut self) -> Result<String, LlmError> {
        self.drain(true)
    }

    fn drain(&mut self, finished: bool) -> Result<String, LlmError> {
        if !self.done_prefix {
            if !strip_leading_think_blocks(&mut self.pending, &mut self.skipping_ws, finished)? {
                return Ok(String::new());
            }
            self.done_prefix = true;
        }
        let emitted = std::mem::take(&mut self.pending);
        self.output_chars += emitted.chars().count();
        if self.output_chars > MAX_OUTPUT_CHARS {
            return Err(LlmError::InvalidResponse);
        }
        Ok(emitted)
    }
}

fn flush_partial(stripper: &mut ThinkStripper, on_delta: &mut (dyn FnMut(&str) + Send)) {
    if let Ok(delta) = stripper.finish() {
        if !delta.is_empty() {
            on_delta(&delta);
        }
    }
}

impl LlmProvider for OpenAiCompatibleProvider {
    fn complete<'a>(
        &'a self,
        request: LlmRequest,
        cancel: CancellationToken,
        on_delta: &'a mut (dyn FnMut(&str) + Send),
    ) -> LlmFuture<'a> {
        Box::pin(async move {
            if cancel.is_cancelled() {
                return Err(LlmError::Cancelled);
            }
            let url = endpoint(&self.base_url, &request.model, &self.api_key)?;
            let client = reqwest::Client::builder()
                .user_agent(concat!("Lexique/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(std::time::Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|_| LlmError::NetworkOrTimeout)?;

            let messages: Vec<serde_json::Value> =
                request.messages.iter().map(serialize_message).collect();
            let mut body = serde_json::Map::new();
            body.insert(
                "model".into(),
                serde_json::Value::String(request.model.trim().to_string()),
            );
            body.insert("stream".into(), serde_json::Value::Bool(request.stream));
            body.insert("messages".into(), serde_json::Value::Array(messages));
            if let Some(temperature) = request.temperature {
                if let Some(num) = serde_json::Number::from_f64(f64::from(temperature)) {
                    body.insert("temperature".into(), serde_json::Value::Number(num));
                }
            }
            if let Some(max_tokens) = request.max_tokens {
                body.insert("max_tokens".into(), serde_json::json!(max_tokens));
            }
            if request.response_format == LlmResponseFormat::JsonObject {
                body.insert(
                    "response_format".into(),
                    serde_json::json!({ "type": "json_object" }),
                );
            }

            let mut http_req = client.post(url).json(&serde_json::Value::Object(body));
            if !self.api_key.is_empty() {
                http_req = http_req.bearer_auth(&self.api_key);
            }

            let total_deadline = tokio::time::Instant::now() + self.timeout * 4;
            let mut deadline = tokio::time::Instant::now() + self.timeout;

            let mut response = tokio::select! {
                _ = cancel.cancelled() => return Err(LlmError::Cancelled),
                res = tokio::time::timeout(self.timeout, http_req.send()) => {
                    match res {
                        Ok(Ok(response)) => response,
                        Ok(Err(err)) if err.is_timeout() => return Err(LlmError::Timeout),
                        Ok(Err(_)) => return Err(LlmError::NetworkOrTimeout),
                        Err(_) => return Err(LlmError::Timeout),
                    }
                }
            };

            match response.status().as_u16() {
                200 => {}
                401 | 403 => return Err(LlmError::AuthFailed),
                429 | 456 => return Err(LlmError::QuotaOrRateLimited),
                400..=499 => return Err(LlmError::InvalidRequest),
                _ => return Err(LlmError::InvalidResponse),
            }

            let is_json = !request.stream
                || response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.to_ascii_lowercase().starts_with("application/json"));

            let mut stripper = ThinkStripper::new();
            let mut raw = Vec::new();
            let mut total = 0usize;
            let mut output = String::new();
            let mut done = false;
            let mut frame = String::new();

            loop {
                let chunk = tokio::select! {
                    _ = cancel.cancelled() => {
                        flush_partial(&mut stripper, on_delta);
                        return Err(LlmError::Cancelled);
                    }
                    res = tokio::time::timeout_at(deadline.min(total_deadline), response.chunk()) => {
                        match res {
                            Ok(Ok(chunk)) => chunk,
                            Ok(Err(err)) if err.is_timeout() => {
                                flush_partial(&mut stripper, on_delta);
                                return Err(LlmError::Timeout);
                            }
                            Ok(Err(_)) => {
                                flush_partial(&mut stripper, on_delta);
                                return Err(LlmError::NetworkOrTimeout);
                            }
                            Err(_) => {
                                flush_partial(&mut stripper, on_delta);
                                return Err(LlmError::Timeout);
                            }
                        }
                    }
                };
                let Some(chunk) = chunk else {
                    break;
                };
                total += chunk.len();
                if total > MAX_RESPONSE_BYTES {
                    flush_partial(&mut stripper, on_delta);
                    return Err(LlmError::InvalidResponse);
                }
                raw.extend_from_slice(&chunk);
                if !is_json {
                    while let Some(end) = raw.iter().position(|b| *b == b'\n') {
                        let line: Vec<_> = raw.drain(..=end).collect();
                        let line = std::str::from_utf8(&line)
                            .map_err(|_| LlmError::InvalidResponse)?
                            .trim_end_matches(['\r', '\n']);
                        if let Some(data) = line.strip_prefix("data:") {
                            if !frame.is_empty() {
                                frame.push('\n');
                            }
                            frame.push_str(data.strip_prefix(' ').unwrap_or(data));
                            continue;
                        }
                        if !line.is_empty() || frame.is_empty() {
                            continue;
                        }
                        if frame == "[DONE]" {
                            done = true;
                            break;
                        }
                        let value: serde_json::Value = match serde_json::from_str(&frame) {
                            Ok(value) => value,
                            Err(_) => {
                                flush_partial(&mut stripper, on_delta);
                                return Err(LlmError::InvalidResponse);
                            }
                        };
                        frame.clear();
                        if value.get("error").is_some() {
                            flush_partial(&mut stripper, on_delta);
                            return Err(LlmError::InvalidResponse);
                        }
                        if let Some(content) = value
                            .pointer("/choices/0/delta/content")
                            .and_then(|v| v.as_str())
                        {
                            if !content.is_empty() {
                                deadline = tokio::time::Instant::now() + self.timeout;
                            }
                            let delta = stripper.push(content)?;
                            if !delta.is_empty() {
                                on_delta(&delta);
                                output.push_str(&delta);
                            }
                        }
                    }
                    if done {
                        break;
                    }
                }
            }

            if is_json {
                let value: serde_json::Value =
                    serde_json::from_slice(&raw).map_err(|_| LlmError::InvalidResponse)?;
                let content = value
                    .pointer("/choices/0/message/content")
                    .and_then(|v| v.as_str())
                    .ok_or(LlmError::InvalidResponse)?;
                let delta = stripper.push(content)?;
                if !delta.is_empty() {
                    on_delta(&delta);
                    output.push_str(&delta);
                }
            } else if !done {
                flush_partial(&mut stripper, on_delta);
                return Err(LlmError::NetworkOrTimeout);
            }

            let delta = stripper.finish()?;
            if !delta.is_empty() {
                on_delta(&delta);
                output.push_str(&delta);
            }
            if output.trim().is_empty() {
                return Err(LlmError::InvalidResponse);
            }
            Ok(LlmResponse { text: output })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn serve_once(response: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            socket.write_all(response.as_bytes()).await.unwrap();
            req
        });
        (format!("http://{addr}/v1"), handle)
    }

    #[test]
    fn endpoint_enforces_loopback_http_and_remote_https() {
        assert!(endpoint("http://127.0.0.1:11434/v1", "qwen", "").is_ok());
        assert!(endpoint("http://localhost:11434/v1", "qwen", "").is_ok());
        assert!(endpoint("http://[::1]:11434/v1", "qwen", "").is_ok());
        assert_eq!(
            endpoint("http://api.example.com/v1", "gpt-4o", "sk-1").unwrap_err(),
            LlmError::InvalidRequest
        );
        assert_eq!(
            endpoint("https://api.example.com/v1", "gpt-4o", "").unwrap_err(),
            LlmError::CredentialMissing
        );
        assert!(endpoint("https://api.example.com/v1", "gpt-4o", "sk-1").is_ok());
    }

    #[tokio::test]
    async fn provider_streams_sse_strips_think_and_supports_multimodal_json_format() {
        let sse = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n\
            data: {\"choices\":[{\"delta\":{\"content\":\"<think>hidden\"}}]}\n\n\
            data: {\"choices\":[{\"delta\":{\"content\":\"</think>\\n{\\\"ok\\\":true}\"}}]}\n\n\
            data: [DONE]\n\n";
        let (base_url, handle) = serve_once(sse).await;
        let provider = OpenAiCompatibleProvider::new(base_url, "");
        let request = LlmRequest {
            model: "vision-model".into(),
            messages: vec![LlmMessage::user_parts(vec![
                LlmContentPart::Text("Read image".into()),
                LlmContentPart::ImageDataUrl {
                    url: "data:image/png;base64,AAAA".into(),
                    detail: Some("high".into()),
                },
            ])],
            temperature: Some(0.0),
            max_tokens: Some(64),
            stream: true,
            response_format: LlmResponseFormat::JsonObject,
        };
        let mut streamed = String::new();
        let response = provider
            .complete(request, CancellationToken::new(), &mut |delta| {
                streamed.push_str(delta)
            })
            .await
            .unwrap();
        assert_eq!(response.text, "{\"ok\":true}");
        assert_eq!(streamed, "{\"ok\":true}");

        let raw_request = handle.await.unwrap();
        assert!(raw_request.contains("\"image_url\""));
        assert!(raw_request.contains("data:image/png;base64,AAAA"));
        assert!(raw_request.contains("\"detail\":\"high\""));
        assert!(raw_request.contains("\"response_format\":{\"type\":\"json_object\"}"));
    }

    #[tokio::test]
    async fn provider_enforces_custom_timeout_as_timeout_error() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = socket.read(&mut buf).await;
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        });
        let provider = OpenAiCompatibleProvider::new(format!("http://{addr}/v1"), "")
            .with_timeout(std::time::Duration::from_millis(60));
        let request = LlmRequest {
            model: "vision-model".into(),
            messages: vec![LlmMessage::user_text("hi")],
            temperature: Some(0.1),
            max_tokens: None,
            stream: true,
            response_format: LlmResponseFormat::Text,
        };
        let err = provider
            .complete(request, CancellationToken::new(), &mut |_| {})
            .await
            .unwrap_err();
        assert_eq!(err, LlmError::Timeout);
        assert_eq!(err.code(), "network_or_timeout");
        server.await.unwrap();
    }

    #[tokio::test]
    async fn provider_honors_cancellation_token() {
        let cancel = CancellationToken::new();
        cancel.cancel();
        let provider = OpenAiCompatibleProvider::new("http://127.0.0.1:9/v1", "");
        let request = LlmRequest {
            model: "test".into(),
            messages: vec![LlmMessage::user_text("hi")],
            temperature: None,
            max_tokens: None,
            stream: false,
            response_format: LlmResponseFormat::Text,
        };
        let err = provider
            .complete(request, cancel, &mut |_| {})
            .await
            .unwrap_err();
        assert_eq!(err, LlmError::Cancelled);
    }
}
