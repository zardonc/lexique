use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};
use zeroize::Zeroizing;

const MAX_BYTES: u64 = 16_384;

#[derive(Deserialize, Serialize)]
pub struct InstalledConfig {
    pub client_id: String,
    pub client_secret: Option<Zeroizing<String>>,
}

#[derive(Deserialize)]
struct DesktopConfig {
    installed: InstalledConfig,
}

pub enum ConfigError {
    Unreadable,
    TooLarge,
    Invalid,
}

pub fn valid_client_id(id: &str) -> bool {
    id.ends_with(".apps.googleusercontent.com")
        && id.len() > ".apps.googleusercontent.com".len()
        && id.len() <= 512
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

pub fn valid_secret(secret: &str) -> bool {
    !secret.is_empty()
        && secret.len() <= 4096
        && secret.is_ascii()
        && !secret.chars().any(|c| c.is_control() || c.is_whitespace())
}

pub fn decode(bytes: &[u8]) -> Result<InstalledConfig, ConfigError> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ConfigError::TooLarge);
    }
    let config: DesktopConfig = serde_json::from_slice(bytes).map_err(|_| ConfigError::Invalid)?;
    if !valid_client_id(&config.installed.client_id)
        || config
            .installed
            .client_secret
            .as_ref()
            .is_some_and(|s| !valid_secret(s))
    {
        return Err(ConfigError::Invalid);
    }
    Ok(config.installed)
}

pub fn read(path: &Path) -> Result<InstalledConfig, ConfigError> {
    let mut bytes = Zeroizing::new(Vec::new());
    std::fs::File::open(path)
        .map_err(|_| ConfigError::Unreadable)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ConfigError::Unreadable)?;
    decode(&bytes)
}
