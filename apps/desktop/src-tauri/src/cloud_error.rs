#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CloudError {
    ConfigurationNeeded,
    ReauthorizationNeeded,
    CredentialUnavailable,
    CredentialReadFailed(CredentialStoreError),
    DisconnectCleanup {
        cause: Option<Box<CloudError>>,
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
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ConfigurationNeeded => "Cloud desktop OAuth configuration is needed",
            Self::ReauthorizationNeeded => "Cloud storage requires signing in again",
            Self::CredentialUnavailable => "Could not save or clear cloud credentials",
            Self::CredentialReadFailed(_) => "Could not read cloud credentials",
            Self::DisconnectCleanup { cause, .. } => {
                return match cause {
                    Some(error) => write!(f, "{error}; could not clear cloud credentials"),
                    None => f.write_str("Could not clear cloud credentials"),
                };
            }
            Self::InvalidInput => "Invalid Cloud storage input",
            Self::InvalidResponse => "Invalid cloud service response",
            Self::CallbackRejected => "OAuth callback failed validation",
            Self::AuthorizationDenied => "Cloud authorization was denied",
            Self::Timeout => "Cloud request timed out",
            Self::Transport => "Cloud transport failed",
            Self::Http(status) => return write!(f, "Cloud request failed (HTTP {status})"),
            Self::NotFound => "Cloud storage object is missing",
            Self::Conflict => "Cloud storage immutable object differs",
            Self::LimitExceeded => "Cloud response exceeds the allowed size",
            Self::BrowserUnavailable => "Could not open the system browser",
            Self::AdministratorConsentRequired => "sync_onedrive_admin_consent",
        })
    }
}

impl std::error::Error for CloudError {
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
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn credential_errors_retain_context_and_redact_output() {
        let cause: CredentialStoreError = "DPAPI fixture-secret OS error".to_owned().into();
        assert_eq!(cause.0.as_str(), "DPAPI fixture-secret OS error");
        let errors = [
            CloudError::CredentialReadFailed(cause.clone()),
            CloudError::DisconnectCleanup {
                cause: Some(Box::new(CloudError::Transport)),
                cleanup: cause,
            },
        ];
        for error in errors {
            let source = error.source().unwrap();
            assert!(source.downcast_ref::<CredentialStoreError>().is_some());
            assert!(!format!("{error:?} {error} {source:?} {source}").contains("fixture-secret"));
        }
    }
}
