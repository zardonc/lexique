//! Native Google OAuth and immutable Drive storage. No IPC or SQLite access.

pub(crate) mod http;
mod oauth;
mod store;

pub(crate) use oauth::{OAuth, OAuthConfig};
pub(crate) use store::{ChangePage, DatasetDiscovery, DatasetRoot, GoogleDriveStore};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DriveError {
    ConfigurationNeeded,
    ReauthorizationNeeded,
    CredentialUnavailable,
    CredentialReadFailed(CredentialStoreError),
    DisconnectCleanup {
        cause: Option<Box<DriveError>>,
        cleanup: CredentialStoreError,
    },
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
    AdministratorConsentRequired,
    LargeObjectUnsupported,
}

impl std::fmt::Display for DriveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ConfigurationNeeded => "Google desktop OAuth configuration is needed",
            Self::ReauthorizationNeeded => "Google Drive requires signing in again",
            Self::CredentialUnavailable => "Could not save or clear Google credentials",
            Self::CredentialReadFailed(_) => "Could not read Google credentials",
            Self::DisconnectCleanup { cause, .. } => {
                return match cause {
                    Some(error) => write!(f, "{error}; could not clear Google credentials"),
                    None => f.write_str("Could not clear Google credentials"),
                };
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
            Self::AdministratorConsentRequired => "sync_onedrive_admin_consent",
            Self::LargeObjectUnsupported => "sync_onedrive_large_object",
        })
    }
}

impl std::error::Error for DriveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CredentialReadFailed(error) => Some(error),
            Self::DisconnectCleanup { cleanup, .. } => Some(cleanup),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CredentialStoreError(zeroize::Zeroizing<String>);

impl From<String> for CredentialStoreError {
    fn from(error: String) -> Self {
        Self(zeroize::Zeroizing::new(error))
    }
}

impl std::fmt::Display for CredentialStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credential store operation failed")
    }
}

impl std::fmt::Debug for CredentialStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for CredentialStoreError {}

#[cfg(test)]
pub(crate) mod tests;
