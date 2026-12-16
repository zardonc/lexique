use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{StorageError, set_translation_preferences, translation_preferences};

pub(crate) const METADATA_KEY: &str = "ai-providers";
pub const DEFAULT_MIGRATED_PROFILE_ID: &str = "default-openai";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderProtocol {
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AiProviderProfile {
    pub id: String,
    pub name: String,
    pub protocol: AiProviderProtocol,
    pub base_url: String,
    pub default_model: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AiProviderConfig {
    pub profiles: Vec<AiProviderProfile>,
}

pub fn ai_providers(connection: &Connection) -> Result<AiProviderConfig, StorageError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    match value {
        Some(value) => serde_json::from_str(&value).map_err(|error| {
            StorageError::Invalid(format!("Invalid saved AI provider profiles: {error}"))
        }),
        None => Ok(AiProviderConfig::default()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderMigrationCheck {
    AlreadyMigrated,
    NeedsMigration,
    CheckLegacyCredential,
}

/// Inspects SQLite metadata to decide whether legacy OpenAI migration is needed
/// without reading the legacy credential store unless `ai-providers` is absent
/// and legacy URL/model are both empty.
pub fn ai_providers_migration_check(
    connection: &Connection,
) -> Result<AiProviderMigrationCheck, StorageError> {
    let existing: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    if existing.is_some() {
        return Ok(AiProviderMigrationCheck::AlreadyMigrated);
    }
    let prefs = translation_preferences(connection, "en")?;
    let legacy = &prefs.openai_compatible;
    if !legacy.base_url.trim().is_empty() || !legacy.model.trim().is_empty() {
        Ok(AiProviderMigrationCheck::NeedsMigration)
    } else {
        Ok(AiProviderMigrationCheck::CheckLegacyCredential)
    }
}

/// Returns true when `ai-providers` is absent and legacy OpenAI-compatible settings
/// (or a legacy credential slot) exist and require one-time migration.
pub fn ai_providers_needs_migration(
    connection: &Connection,
    has_legacy_key: bool,
) -> Result<bool, StorageError> {
    Ok(match ai_providers_migration_check(connection)? {
        AiProviderMigrationCheck::AlreadyMigrated => false,
        AiProviderMigrationCheck::NeedsMigration => true,
        AiProviderMigrationCheck::CheckLegacyCredential => has_legacy_key,
    })
}

/// Reads `ai-providers`, and if absent on first read, losslessly migrates legacy
/// `translation-preferences.openai_compatible` (or an existing legacy credential slot)
/// into a default AI Profile and binds online translation to it inside one SQLite transaction.
pub fn ai_providers_with_migration(
    connection: &Connection,
    has_legacy_key: bool,
) -> Result<AiProviderConfig, StorageError> {
    let existing: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(value) = existing {
        return serde_json::from_str(&value).map_err(|error| {
            StorageError::Invalid(format!("Invalid saved AI provider profiles: {error}"))
        });
    }

    let prefs = translation_preferences(connection, "en")?;
    let legacy = &prefs.openai_compatible;
    let has_legacy_config =
        !legacy.base_url.trim().is_empty() || !legacy.model.trim().is_empty() || has_legacy_key;

    if !has_legacy_config {
        return Ok(AiProviderConfig::default());
    }

    let tx = connection.unchecked_transaction()?;
    let existing_in_tx: Option<String> = tx
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(value) = existing_in_tx {
        return serde_json::from_str(&value).map_err(|error| {
            StorageError::Invalid(format!("Invalid saved AI provider profiles: {error}"))
        });
    }

    let mut prefs = translation_preferences(&tx, "en")?;
    let legacy = &prefs.openai_compatible;
    let migrated = AiProviderConfig {
        profiles: vec![AiProviderProfile {
            id: DEFAULT_MIGRATED_PROFILE_ID.to_string(),
            name: "OpenAI Compatible".to_string(),
            protocol: AiProviderProtocol::OpenaiCompatible,
            base_url: legacy.base_url.clone(),
            default_model: legacy.model.clone(),
        }],
    };
    set_ai_providers(&tx, &migrated)?;

    if prefs.openai_compatible.profile_id.is_none() {
        prefs.openai_compatible.profile_id = Some(DEFAULT_MIGRATED_PROFILE_ID.to_string());
        set_translation_preferences(&tx, &prefs)?;
    }

    tx.commit()?;
    Ok(migrated)
}

pub fn set_ai_providers(
    connection: &Connection,
    config: &AiProviderConfig,
) -> Result<(), StorageError> {
    connection.execute(
        "INSERT INTO app_metadata (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [METADATA_KEY, &serde_json::to_string(config)?],
    )?;
    Ok(())
}

pub fn preserve_ai_providers(
    source: &Connection,
    destination: &Connection,
) -> Result<(), StorageError> {
    let value: Option<String> = source
        .query_row(
            "SELECT value FROM app_metadata WHERE key = ?1",
            [METADATA_KEY],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(value) = value {
        destination.execute(
            "INSERT INTO app_metadata (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [METADATA_KEY, &value],
        )?;
    } else {
        destination.execute("DELETE FROM app_metadata WHERE key = ?1", [METADATA_KEY])?;
    }
    Ok(())
}
