use std::time::{Duration, SystemTime};

use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use zeroize::Zeroizing;

use crate::cloud_error::CloudError;

pub(crate) struct Http {
    pub client: Client,
}

impl Http {
    pub fn new() -> Result<Self, CloudError> {
        Ok(Self {
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|_| CloudError::Transport)?,
        })
    }

    pub async fn send(&self, request: RequestBuilder, retry: bool) -> Result<Response, CloudError> {
        let request = request.build().map_err(|_| CloudError::InvalidInput)?;
        for attempt in 0..4 {
            // Real socket readiness must precede paused-clock timeout advancement in tests.
            #[cfg(test)]
            let clock = crate::translation_keyless::test_http::hold_clock_for_io();
            let result = self
                .client
                .execute(request.try_clone().ok_or(CloudError::InvalidInput)?)
                .await;
            #[cfg(test)]
            let result = result.map(|mut response| {
                response.extensions_mut().insert(clock);
                response
            });
            match result {
                Ok(response) => {
                    if response.status() == StatusCode::UNAUTHORIZED
                        && request.headers().get("authorization").is_some()
                    {
                        return Err(CloudError::ReauthorizationNeeded);
                    }
                    if retry
                        && attempt < 3
                        && (response.status() == StatusCode::TOO_MANY_REQUESTS
                            || response.status().is_server_error())
                    {
                        let delay = backoff(
                            attempt,
                            response
                                .headers()
                                .get("retry-after")
                                .and_then(|value| value.to_str().ok()),
                        )?;
                        // Release the response and its test I/O guard before backoff.
                        drop(response);
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Ok(response);
                }
                Err(error) if retry && attempt < 3 => {
                    let _ = error;
                    tokio::time::sleep(backoff(attempt, None)?).await;
                }
                Err(error) => {
                    return Err(if error.is_timeout() {
                        CloudError::Timeout
                    } else {
                        CloudError::Transport
                    });
                }
            }
        }
        Err(CloudError::Transport)
    }
}

pub(super) fn backoff(attempt: u32, retry_after: Option<&str>) -> Result<Duration, CloudError> {
    let mut random = [0; 4];
    getrandom::fill(&mut random).map_err(|_| CloudError::Transport)?;
    let base = 500 * (1_u64 << attempt);
    let jitter = u32::from_le_bytes(random) as u64 % (base + 1);
    let delay = Duration::from_millis(base + jitter);
    let minimum = retry_after
        .and_then(|value| {
            value
                .parse::<u64>()
                .ok()
                .map(Duration::from_secs)
                .or_else(|| {
                    let date = chrono::DateTime::parse_from_rfc2822(value).ok()?;
                    let now = SystemTime::now()
                        .duration_since(SystemTime::UNIX_EPOCH)
                        .ok()?
                        .as_secs();
                    Some(Duration::from_secs(
                        (date.timestamp().max(0) as u64).saturating_sub(now),
                    ))
                })
        })
        .unwrap_or_default();
    Ok(delay.max(minimum))
}

pub(crate) async fn bytes(response: Response, max: usize) -> Result<Vec<u8>, CloudError> {
    secret_bytes(response, max)
        .await
        .map(|mut bytes| std::mem::take(&mut *bytes))
}

pub(crate) async fn secret_bytes(
    mut response: Response,
    max: usize,
) -> Result<Zeroizing<Vec<u8>>, CloudError> {
    if response
        .content_length()
        .is_some_and(|size| size > max as u64)
    {
        return Err(CloudError::LimitExceeded);
    }
    let mut result = Zeroizing::new(Vec::new());
    while let Some(chunk) = response.chunk().await.map_err(|_| CloudError::Transport)? {
        if chunk.len() > max.saturating_sub(result.len()) {
            return Err(CloudError::LimitExceeded);
        }
        result.extend_from_slice(&chunk);
    }
    Ok(result)
}

pub(crate) async fn json<T: DeserializeOwned>(response: Response) -> Result<T, CloudError> {
    if !response.status().is_success() {
        return Err(CloudError::Http(response.status().as_u16()));
    }
    serde_json::from_slice(&secret_bytes(response, 1024 * 1024).await?)
        .map_err(|_| CloudError::InvalidResponse)
}

struct SecretBody(Zeroizing<String>);

impl AsRef<[u8]> for SecretBody {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

pub(crate) fn secret_body(body: Zeroizing<String>) -> reqwest::Body {
    bytes::Bytes::from_owner(SecretBody(body)).into()
}
