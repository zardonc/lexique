//! Portable learning snapshot schema and admission rules; hosts supply captured time.
pub mod categories;
pub mod conjugation;
mod construction;
pub mod dictionary_catalog;
pub mod grammar;
pub mod grammar_export;
pub mod interface;
pub mod learning_snapshot;
pub mod snapshot_sync;
pub mod snapshot_validation;
pub mod speech;
pub mod speech_work;
pub mod sync_checkpoint_import;
pub mod vocabulary;
mod web_backup;
pub use crate::learning::{QueueCard, RatingRequest, ReviewScope, ReviewSettings};
pub use categories::*;
pub use conjugation::*;
pub use construction::*;
pub use dictionary_catalog::*;
pub use grammar::*;
pub use grammar_export::*;
pub use interface::*;
pub use learning_snapshot::*;
pub use speech::*;
pub use speech_work::*;
use unicode_normalization::UnicodeNormalization;
pub use vocabulary::*;
pub use web_backup::*;
pub fn normalize_headword(word: &str) -> String {
    word.trim().nfc().collect()
}
#[derive(Debug)]
pub enum LearningError {
    Invalid(String),
    Json(serde_json::Error),
}
impl From<serde_json::Error> for LearningError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
impl From<String> for LearningError {
    fn from(e: String) -> Self {
        Self::Invalid(e)
    }
}
impl std::fmt::Display for LearningError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(s) => f.write_str(s),
            Self::Json(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for LearningError {}

pub fn initial_snapshot_audio_allowed(snapshot: &LearningSnapshot, vocabulary_id: i64) -> bool {
    snapshot
        .audio_selections
        .iter()
        .find(|selection| selection.vocabulary_id == vocabulary_id)
        .is_none_or(|selection| {
            selection.current_version.is_none() && selection.desired_generation == 0
        })
        && !snapshot
            .audio_publications
            .iter()
            .any(|publication| publication.vocabulary_id == vocabulary_id)
}
