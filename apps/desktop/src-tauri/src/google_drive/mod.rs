//! Native Google OAuth and immutable Drive storage. No IPC or SQLite access.

mod oauth;
mod store;

pub(crate) use oauth::{OAuth, OAuthConfig};
pub(crate) use store::{ChangePage, GoogleDriveStore};

#[cfg(test)]
pub(crate) mod tests;
