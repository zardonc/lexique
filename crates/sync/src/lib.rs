//! Cloud-independent immutable sync protocol v1.

mod checkpoint;
mod codec;
mod gc;
mod membership;
pub mod merge;
mod model;
mod remote;

pub use checkpoint::*;
pub use codec::*;
pub use gc::*;
pub use membership::*;
pub use model::*;
pub use remote::*;

#[derive(Debug)]
pub enum ProtocolError {
    MembershipFork,
    Invalid(String),
    Json(serde_json::Error),
    Io(std::io::Error),
    UnsupportedVersion(u64),
    UnsupportedEncryption(String),
    LimitExceeded(&'static str),
    HashMismatch,
    IncompleteBatch(String),
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MembershipFork => write!(
                f,
                "Concurrent membership transitions require resolution; publication stopped"
            ),
            Self::Invalid(message) => write!(f, "Invalid sync protocol: {message}"),
            Self::Json(error) => write!(f, "Invalid sync JSON: {error}"),
            Self::Io(error) => write!(f, "Sync input failed: {error}"),
            Self::UnsupportedVersion(version) => write!(
                f,
                "Unsupported sync protocol version {version}; upgrade required"
            ),
            Self::UnsupportedEncryption(encryption) => write!(
                f,
                "Unsupported sync encryption {encryption}; upgrade required"
            ),
            Self::LimitExceeded(limit) => write!(f, "Sync input exceeds {limit}"),
            Self::HashMismatch => write!(f, "Sync object SHA-256 mismatch"),
            Self::IncompleteBatch(reason) => write!(f, "Waiting for complete sync batch: {reason}"),
        }
    }
}

impl std::error::Error for ProtocolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for ProtocolError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<std::io::Error> for ProtocolError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

pub trait ProtocolRecord: serde::Serialize + serde::de::DeserializeOwned {
    fn validate(&self) -> Result<(), ProtocolError>;
}
