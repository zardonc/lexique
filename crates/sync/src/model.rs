use serde::{Deserialize, Serialize};

use crate::{ProtocolError, ProtocolRecord};

/// Monotonic counters are canonical decimal strings on the wire.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Counter(pub u64);

impl Serialize for Counter {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for Counter {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        let number = value.parse::<u64>().map_err(serde::de::Error::custom)?;
        if number.to_string() != value {
            return Err(serde::de::Error::custom(
                "counter must be a canonical decimal string",
            ));
        }
        Ok(Self(number))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DatasetMetadata {
    pub protocol_version: u32,
    pub dataset_id: String,
    pub epoch: u32,
    pub encryption: String,
    pub created_at: String,
    pub created_by_replica: String,
}

pub(crate) fn header(version: u32, dataset: &str, epoch: u32) -> Result<(), ProtocolError> {
    if version > 2 {
        return Err(ProtocolError::UnsupportedVersion(version as u64));
    }
    if version == 0 || epoch == 0 {
        return Err(ProtocolError::Invalid(
            "version and epoch must be positive supported values".into(),
        ));
    }
    validate_identity(dataset)
}

/// Validates a canonical 32-character lowercase hexadecimal sync identity.
pub fn validate_identity(value: &str) -> Result<(), ProtocolError> {
    if value.len() != 32
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ProtocolError::Invalid(
            "identity must be 32 lowercase hexadecimal characters".into(),
        ));
    }
    Ok(())
}

impl ProtocolRecord for DatasetMetadata {
    fn validate(&self) -> Result<(), ProtocolError> {
        header(self.protocol_version, &self.dataset_id, self.epoch)?;
        if self.encryption != "none" {
            return Err(ProtocolError::UnsupportedEncryption(
                self.encryption.clone(),
            ));
        }
        validate_identity(&self.created_by_replica)
    }
}

/// Original Unix seconds or milliseconds, as named by the enclosing field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp(pub i64);

impl Serialize for Timestamp {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        let number = value.parse::<i64>().map_err(serde::de::Error::custom)?;
        if number.to_string() != value {
            return Err(serde::de::Error::custom(
                "timestamp must be a canonical decimal string",
            ));
        }
        Ok(Self(number))
    }
}

/// FSRS uses f32; checking before serde_json prevents non-finite values becoming null.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FiniteF32(pub f32);

impl Serialize for FiniteF32 {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.0.is_finite() {
            return Err(serde::ser::Error::custom("non-finite FSRS number"));
        }
        serializer.serialize_f32(self.0)
    }
}

impl<'de> Deserialize<'de> for FiniteF32 {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f32::deserialize(deserializer)?;
        if !value.is_finite() {
            return Err(serde::de::Error::custom("non-finite FSRS number"));
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Vocabulary,
    Grammar,
    Category,
    Card,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EntityIdentity {
    pub entity_kind: EntityKind,
    pub sync_id: String,
    pub generation: Counter,
    pub parent_op_id: Option<String>,
}

impl EntityIdentity {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        entity_identity(self.entity_kind, &self.sync_id)?;
        if self.generation.0 == 0 {
            return Err(ProtocolError::Invalid("generation must be positive".into()));
        }
        Ok(())
    }
}

pub(crate) fn entity_identity(kind: EntityKind, value: &str) -> Result<(), ProtocolError> {
    if kind == EntityKind::Grammar {
        // Imported exchange identities use the existing ASCII identifier contract.
        if value.is_empty()
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(ProtocolError::Invalid(
                "invalid grammar exchange identity".into(),
            ));
        }
        Ok(())
    } else {
        validate_identity(value)
    }
}

pub(crate) fn record_identity(kind: RecordKind, value: &str) -> Result<(), ProtocolError> {
    entity_identity(
        match kind {
            RecordKind::Vocabulary => EntityKind::Vocabulary,
            RecordKind::Grammar => EntityKind::Grammar,
        },
        value,
    )
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub dictionary_id: Option<String>,
    pub dictionary: String,
    pub lookup_key: String,
    pub version: String,
    pub attribution: Option<String>,
    pub license: Option<String>,
    pub source_url: Option<String>,
    pub license_url: Option<String>,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FieldSource {
    pub title: String,
    pub version: String,
    pub attribution: String,
    pub source_url: String,
    pub license: String,
    pub license_url: String,
    pub span: String,
    pub modification: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FieldSources {
    pub definition_fr: FieldSource,
    pub ipa: FieldSource,
    pub meaning_en: FieldSource,
    pub meaning_zh: FieldSource,
    pub gender: Option<FieldSource>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CoreSense {
    pub sense_id: String,
    pub frozen_row: u32,
    pub headword: String,
    pub source_headword: String,
    pub pos: String,
    pub usage: String,
    pub definition_fr: String,
    pub ipa: String,
    pub meaning_en: String,
    pub meaning_zh: String,
    pub field_sources: FieldSources,
    pub gender: Option<NounGender>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NounGender {
    M,
    F,
    Mf,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DigestEntry {
    pub pronunciations: Vec<String>,
    pub grammar: Vec<String>,
    pub translation: Option<String>,
    pub core: Option<CoreSense>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub fr: String,
    pub zh: String,
    pub sense: Option<u32>,
    pub source: Option<Reference>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NoteFormat {
    Csv,
    Markdown,
    Zip,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ImportSource {
    pub filename: String,
    pub format: NoteFormat,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VocabularyContent {
    pub headword: String,
    pub reference: Option<Reference>,
    pub digest: Vec<DigestEntry>,
    pub import_source: Option<ImportSource>,
    pub notes: String,
    pub example_fr: String,
    pub example_zh: String,
    pub example_source: Option<Reference>,
    pub example_sense: Option<u32>,
    pub more_examples: Vec<Example>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GrammarContent {
    pub title: String,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GrammarCardContent {
    pub card_sync_id: String,
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Paused {
    pub paused: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RetainedReviewUsage {
    pub usage_id: String,
    pub learning_day: String,
    pub reviewed_at: Timestamp,
    pub new_cards: Counter,
    pub review_cards: Counter,
    pub source_op_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DeleteRecord {
    pub deleted_at: Timestamp,
    pub retained_review_usage: Vec<RetainedReviewUsage>,
    pub deleted_grammar_operations: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DeleteCategory {
    pub deleted_at: Timestamp,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CategoryContent {
    pub name: String,
    pub name_key: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecordKind {
    Vocabulary,
    Grammar,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Membership {
    pub record_kind: RecordKind,
    pub record_sync_id: String,
    pub category_sync_id: String,
    pub present: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    Recognition,
    Listening,
    Grammar,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EnsureCard {
    pub record_kind: RecordKind,
    pub record_sync_id: String,
    pub card_kind: CardKind,
}

impl EnsureCard {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        record_identity(self.record_kind, &self.record_sync_id)?;
        if (self.record_kind == RecordKind::Grammar) != (self.card_kind == CardKind::Grammar) {
            return Err(ProtocolError::Invalid(
                "card kind disagrees with learning record".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    New,
    LearningFirst,
    LearningLast,
    Review,
    Relearning,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Rating {
    Again,
    Hard,
    Good,
    Easy,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    pub stability: FiniteF32,
    pub difficulty: FiniteF32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CardState {
    pub phase: Phase,
    pub memory: Option<Memory>,
    pub last_review_at: Option<Timestamp>,
    pub due_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub version: String,
    pub parameters: Vec<FiniteF32>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scheduled {
    pub card: CardState,
    pub elapsed_days: u32,
    pub step_seconds: Option<u32>,
    pub interval_days: Option<u32>,
    pub model: Model,
    pub retention_percent: u8,
    pub timezone_database: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Quota {
    New,
    Review,
    None,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RateCard {
    pub rating: Rating,
    pub reviewed_at: Timestamp,
    pub timezone: String,
    pub learning_day: String,
    pub quota: Quota,
    pub before_state: CardState,
    pub result: Scheduled,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UndoCard {
    pub rating_op_id: String,
    pub restored_state: CardState,
    pub undone_at: Timestamp,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ConflictValue {
    Vocabulary(Box<VocabularyContent>),
    Grammar(GrammarContent),
    GrammarCard(GrammarCardContent),
    CardProgress(CardState),
    Category(CategoryContent),
    Deleted(EntityKind),
}

impl ConflictValue {
    pub fn entity_kind(&self) -> EntityKind {
        match self {
            Self::Vocabulary(_) => EntityKind::Vocabulary,
            Self::Grammar(_) | Self::GrammarCard(_) => EntityKind::Grammar,
            Self::CardProgress(_) => EntityKind::Card,
            Self::Category(_) => EntityKind::Category,
            Self::Deleted(kind) => *kind,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ResolveConflict {
    pub conflict_id: String,
    pub branch_a_op_ids: Vec<String>,
    pub branch_b_op_ids: Vec<String>,
    pub result: ConflictValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_branch: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SettingsClock {
    pub hlc_ms: Counter,
    pub hlc_counter: Counter,
    pub replica_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "key",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum SchedulingSetting {
    RetentionPercent(u8),
    NewLimit(u32),
    ReviewLimit(u32),
    NewCardsIgnoreReviewLimit(bool),
    ReviewAutoEnroll(bool),
}

impl SchedulingSetting {
    pub fn key(&self) -> &'static str {
        match self {
            Self::RetentionPercent(_) => "retention_percent",
            Self::NewLimit(_) => "new_limit",
            Self::ReviewLimit(_) => "review_limit",
            Self::NewCardsIgnoreReviewLimit(_) => "new_cards_ignore_review_limit",
            Self::ReviewAutoEnroll(_) => "review_auto_enroll",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SetScheduling {
    pub setting: SchedulingSetting,
    pub clock: SettingsClock,
}

impl SetScheduling {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        validate_identity(&self.clock.replica_id)?;
        if matches!(self.setting, SchedulingSetting::RetentionPercent(value) if !(70..=99).contains(&value))
        {
            return Err(ProtocolError::Invalid(
                "retention must be 70–99 percent".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(tag = "op_type", content = "payload", deny_unknown_fields)]
pub enum Operation {
    #[serde(rename = "vocab.upsert")]
    VocabUpsert(Box<VocabularyContent>),
    #[serde(rename = "vocab.set_paused")]
    VocabSetPaused(Paused),
    #[serde(rename = "vocab.delete")]
    VocabDelete(DeleteRecord),
    #[serde(rename = "grammar.upsert")]
    GrammarUpsert(GrammarContent),
    #[serde(rename = "grammar.upsert_card")]
    GrammarUpsertCard(GrammarCardContent),
    #[serde(rename = "grammar.set_paused")]
    GrammarSetPaused(Paused),
    #[serde(rename = "grammar.delete")]
    GrammarDelete(DeleteRecord),
    #[serde(rename = "category.create")]
    CategoryCreate(CategoryContent),
    #[serde(rename = "category.rename")]
    CategoryRename(CategoryContent),
    #[serde(rename = "category.delete")]
    CategoryDelete(DeleteCategory),
    #[serde(rename = "category.set_membership")]
    CategorySetMembership(Membership),
    #[serde(rename = "card.ensure")]
    CardEnsure(EnsureCard),
    #[serde(rename = "card.rate")]
    CardRate(RateCard),
    #[serde(rename = "card.undo")]
    CardUndo(UndoCard),
    #[serde(rename = "conflict.resolve")]
    ConflictResolve(ResolveConflict),
    #[serde(rename = "settings.set_scheduling")]
    SettingsSetScheduling(SetScheduling),
}

impl Operation {
    pub fn entity_kind(&self) -> Option<EntityKind> {
        match self {
            Self::VocabUpsert(_) | Self::VocabSetPaused(_) | Self::VocabDelete(_) => {
                Some(EntityKind::Vocabulary)
            }
            Self::GrammarUpsert(_)
            | Self::GrammarUpsertCard(_)
            | Self::GrammarSetPaused(_)
            | Self::GrammarDelete(_) => Some(EntityKind::Grammar),
            Self::CategoryCreate(_)
            | Self::CategoryRename(_)
            | Self::CategoryDelete(_)
            | Self::CategorySetMembership(_) => Some(EntityKind::Category),
            Self::CardEnsure(_) | Self::CardRate(_) | Self::CardUndo(_) => Some(EntityKind::Card),
            Self::ConflictResolve(value) => Some(value.result.entity_kind()),
            Self::SettingsSetScheduling(_) => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OplogRecord {
    pub protocol_version: u32,
    pub dataset_id: String,
    pub epoch: u32,
    pub replica_id: String,
    pub seq: Counter,
    pub op_id: String,
    pub tx_group_id: String,
    pub entity: Option<EntityIdentity>,
    pub created_at: String,
    pub operation: Operation,
}

impl ProtocolRecord for OplogRecord {
    fn validate(&self) -> Result<(), ProtocolError> {
        header(self.protocol_version, &self.dataset_id, self.epoch)?;
        validate_identity(&self.replica_id)?;
        if let Some(entity) = &self.entity {
            entity.validate()?;
        }
        if self.seq.0 == 0
            || self.op_id.is_empty()
            || self.tx_group_id.is_empty()
            || self.entity.as_ref().map(|entity| entity.entity_kind) != self.operation.entity_kind()
        {
            return Err(ProtocolError::Invalid(
                "operation identity, sequence or entity kind is inconsistent".into(),
            ));
        }
        match &self.operation {
            Operation::GrammarUpsertCard(card) => validate_identity(&card.card_sync_id)?,
            Operation::CategorySetMembership(edge) => {
                record_identity(edge.record_kind, &edge.record_sync_id)?;
                validate_identity(&edge.category_sync_id)?;
            }
            Operation::CardEnsure(card) => card.validate()?,
            Operation::SettingsSetScheduling(setting) => setting.validate()?,
            Operation::ConflictResolve(resolution)
                if resolution.branch_a_op_ids.is_empty()
                    || resolution.branch_b_op_ids.is_empty()
                    || resolution.selected_branch.as_ref().is_some_and(|id| {
                        resolution.branch_a_op_ids.first() != Some(id)
                            && resolution.branch_b_op_ids.first() != Some(id)
                    })
                    || (resolution.selected_branch.is_some()
                        && !matches!(resolution.result, ConflictValue::CardProgress(_))) =>
            {
                return Err(ProtocolError::Invalid(
                    "Selected history must name a target card branch head operation".into(),
                ));
            }
            _ => {}
        }
        Ok(())
    }
}
