use crate::{LearningSnapshot, StorageError};
use serde_json::Value;
use std::io::Read;
pub fn validate_learning_snapshot(
    snapshot: &LearningSnapshot,
    captured_at: i64,
) -> Result<(), StorageError> {
    lexique_core::portable::snapshot_validation::validate_learning_snapshot(snapshot, captured_at)
        .map_err(Into::into)
}
pub(crate) fn unique_json(reader: impl Read) -> Result<Value, StorageError> {
    lexique_core::portable::snapshot_validation::unique_json(reader).map_err(Into::into)
}
pub fn read_learning_snapshot(
    reader: impl Read,
    captured_at: i64,
) -> Result<LearningSnapshot, StorageError> {
    lexique_core::portable::snapshot_validation::read_learning_snapshot(reader, captured_at)
        .map_err(Into::into)
}
