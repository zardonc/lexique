pub(crate) mod openai_compatible;

use std::{fmt, future::Future, pin::Pin};
use tokio::sync::watch;

#[derive(Clone, Debug)]
pub(crate) struct CancellationToken {
    tx: watch::Sender<bool>,
    rx: watch::Receiver<bool>,
}

impl CancellationToken {
    pub(crate) fn new() -> Self {
        let (tx, rx) = watch::channel(false);
        Self { tx, rx }
    }

    pub(crate) fn cancel(&self) {
        let _ = self.tx.send(true);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        *self.rx.borrow()
    }

    pub(crate) async fn cancelled(&self) {
        let mut rx = self.rx.clone();
        if *rx.borrow() {
            return;
        }
        while rx.changed().await.is_ok() {
            if *rx.borrow() {
                return;
            }
        }
    }
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LlmRole {
    System,
    User,
    #[allow(dead_code)]
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LlmContentPart {
    Text(String),
    ImageDataUrl { url: String, detail: Option<String> },
}

impl LlmContentPart {
    pub(crate) fn image_data_url_high(url: impl Into<String>) -> Self {
        Self::ImageDataUrl {
            url: url.into(),
            detail: Some("high".into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LlmMessage {
    pub role: LlmRole,
    pub content: Vec<LlmContentPart>,
}

impl LlmMessage {
    pub(crate) fn system(text: impl Into<String>) -> Self {
        Self {
            role: LlmRole::System,
            content: vec![LlmContentPart::Text(text.into())],
        }
    }

    pub(crate) fn user_text(text: impl Into<String>) -> Self {
        Self {
            role: LlmRole::User,
            content: vec![LlmContentPart::Text(text.into())],
        }
    }

    pub(crate) fn user_parts(parts: Vec<LlmContentPart>) -> Self {
        Self {
            role: LlmRole::User,
            content: parts,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum LlmResponseFormat {
    #[default]
    Text,
    #[allow(dead_code)]
    JsonObject,
}

#[derive(Debug, Clone)]
pub(crate) struct LlmRequest {
    pub model: String,
    pub messages: Vec<LlmMessage>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub stream: bool,
    pub response_format: LlmResponseFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LlmResponse {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LlmError {
    Unconfigured,
    CredentialMissing,
    InvalidRequest,
    AuthFailed,
    QuotaOrRateLimited,
    Timeout,
    NetworkOrTimeout,
    InvalidResponse,
    Cancelled,
}

impl LlmError {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::Unconfigured => "unconfigured",
            Self::CredentialMissing => "credential_missing",
            Self::InvalidRequest => "invalid_request",
            Self::AuthFailed => "auth_failed",
            Self::QuotaOrRateLimited => "quota_or_rate_limited",
            Self::Timeout | Self::NetworkOrTimeout => "network_or_timeout",
            Self::InvalidResponse => "invalid_response",
            Self::Cancelled => "cancelled",
        }
    }
}

impl fmt::Display for LlmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for LlmError {}

pub(crate) type LlmFuture<'a> =
    Pin<Box<dyn Future<Output = Result<LlmResponse, LlmError>> + Send + 'a>>;

pub(crate) trait LlmProvider: Send + Sync {
    fn complete<'a>(
        &'a self,
        request: LlmRequest,
        cancel: CancellationToken,
        on_delta: &'a mut (dyn FnMut(&str) + Send),
    ) -> LlmFuture<'a>;
}
