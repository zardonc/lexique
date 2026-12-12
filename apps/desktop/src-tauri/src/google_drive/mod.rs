//! Native Google OAuth and immutable Drive storage. No IPC or SQLite access.

mod http;
mod oauth;
mod store;

pub(crate) use oauth::{OAuth, OAuthConfig};
pub(crate) use store::{ChangePage, DatasetDiscovery, DatasetRoot, GoogleDriveStore};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DriveError {
    ConfigurationNeeded,
    ReauthorizationNeeded,
    CredentialUnavailable,
    CredentialReadFailed(CredentialReadError),
    DisconnectCleanup(Box<DriveError>),
    InvalidInput,
    InvalidResponse,
    CallbackRejected,
    AuthorizationDenied,
    Timeout,
    Transport,
    Http(u16),
    NotFound,
    Conflict,
    LimitExceeded,
    BrowserUnavailable,
}

impl std::fmt::Display for DriveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ConfigurationNeeded => "Google desktop OAuth configuration is needed",
            Self::ReauthorizationNeeded => "Google Drive requires signing in again",
            Self::CredentialUnavailable => "Could not save or clear Google credentials",
            Self::CredentialReadFailed(_) => "Could not read Google credentials",
            Self::DisconnectCleanup(error) => {
                return write!(f, "{error}; could not clear Google credentials");
            }
            Self::InvalidInput => "Invalid Google Drive input",
            Self::InvalidResponse => "Invalid Google service response",
            Self::CallbackRejected => "OAuth callback failed validation",
            Self::AuthorizationDenied => "Google authorization was denied",
            Self::Timeout => "Google request timed out",
            Self::Transport => "Google transport failed",
            Self::Http(status) => return write!(f, "Google request failed (HTTP {status})"),
            Self::NotFound => "Google Drive object is missing",
            Self::Conflict => "Google Drive immutable object differs",
            Self::LimitExceeded => "Google response exceeds the allowed size",
            Self::BrowserUnavailable => "Could not open the system browser",
        })
    }
}

impl std::error::Error for DriveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CredentialReadFailed(error) => Some(error),
            Self::DisconnectCleanup(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CredentialReadError(zeroize::Zeroizing<String>);

impl From<String> for CredentialReadError {
    fn from(error: String) -> Self {
        Self(zeroize::Zeroizing::new(error))
    }
}

impl std::fmt::Display for CredentialReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credential store read failed")
    }
}

impl std::fmt::Debug for CredentialReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for CredentialReadError {}

#[cfg(test)]
pub(crate) mod tests;
