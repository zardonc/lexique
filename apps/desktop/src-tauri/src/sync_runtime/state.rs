use super::drive::DurableError;
use crate::cloud_dataset::DatasetRoot;
use crate::cloud_error::CloudError;
use lexique_storage as storage;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SyncState {
    Disconnected,
    NeedsFirstConnect,
    Authorizing,
    Syncing,
    Synced,
    PendingUpload,
    WaitingForCompleteBatch,
    Quarantined,
    UpgradeRequired,
    Cancelled,
    ConfigurationNeeded,
    ReauthorizationNeeded,
    Offline,
    Unavailable,
    ReplicaRetired,
    MembershipChanged,
}

impl SyncState {
    pub(super) fn read(value: String) -> Result<Self, SyncFailure> {
        serde_json::from_value(serde_json::Value::String(value)).map_err(Into::into)
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::NeedsFirstConnect => "needs_first_connect",
            Self::Authorizing => "authorizing",
            Self::Syncing => "syncing",
            Self::Synced => "synced",
            Self::PendingUpload => "pending_upload",
            Self::WaitingForCompleteBatch => "waiting_for_complete_batch",
            Self::Quarantined => "quarantined",
            Self::UpgradeRequired => "upgrade_required",
            Self::Cancelled => "cancelled",
            Self::ConfigurationNeeded => "configuration_needed",
            Self::ReauthorizationNeeded => "reauthorization_needed",
            Self::Offline => "offline",
            Self::Unavailable => "unavailable",
            Self::ReplicaRetired => "replica_retired",
            Self::MembershipChanged => "membership_changed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ClientMode {
    External,
    Byo,
}

#[derive(Debug, Clone)]
pub(crate) struct SyncFailure {
    pub(super) state: SyncState,
    pub(super) message: String,
}

impl SyncFailure {
    pub(super) fn unavailable(message: impl Into<String>) -> Self {
        Self {
            state: SyncState::Unavailable,
            message: message.into(),
        }
    }
    pub(super) fn cancelled() -> Self {
        Self {
            state: SyncState::Cancelled,
            message: "sync_cancelled".into(),
        }
    }
    pub(super) fn credential_cleanup_failed(&self, cleanup: String) -> Self {
        let cleanup = CloudError::DisconnectCleanup {
            cause: None,
            cleanup: cleanup.into(),
        };
        Self {
            state: self.state,
            message: format!("{self}; {cleanup}"),
        }
    }
}

impl std::fmt::Display for SyncFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for SyncFailure {}
impl From<SyncFailure> for String {
    fn from(error: SyncFailure) -> Self {
        error.to_string()
    }
}
impl From<String> for SyncFailure {
    fn from(message: String) -> Self {
        Self::unavailable(message)
    }
}
impl From<&str> for SyncFailure {
    fn from(message: &str) -> Self {
        Self::unavailable(message)
    }
}
impl From<std::io::Error> for SyncFailure {
    fn from(error: std::io::Error) -> Self {
        Self::unavailable(error.to_string())
    }
}
impl From<rusqlite::Error> for SyncFailure {
    fn from(error: rusqlite::Error) -> Self {
        Self::unavailable(error.to_string())
    }
}
impl From<serde_json::Error> for SyncFailure {
    fn from(error: serde_json::Error) -> Self {
        Self::unavailable(error.to_string())
    }
}
impl From<storage::StorageError> for SyncFailure {
    fn from(error: storage::StorageError) -> Self {
        Self::unavailable(error.to_string())
    }
}
impl From<CloudError> for SyncFailure {
    fn from(error: CloudError) -> Self {
        let state = match &error {
            CloudError::ConfigurationNeeded => SyncState::ConfigurationNeeded,
            CloudError::ReauthorizationNeeded => SyncState::ReauthorizationNeeded,
            CloudError::Conflict | CloudError::NotFound => SyncState::Quarantined,
            CloudError::Timeout | CloudError::Transport | CloudError::Http(_) => SyncState::Offline,
            CloudError::DisconnectCleanup { cause, .. } => {
                cause.as_deref().map_or(SyncState::Unavailable, |cause| {
                    Self::from(cause.clone()).state
                })
            }
            _ => SyncState::Unavailable,
        };
        Self {
            state,
            message: error.to_string(),
        }
    }
}
impl From<DurableError> for SyncFailure {
    fn from(error: DurableError) -> Self {
        let message = error.to_string();
        let state = match error {
            DurableError::Drive(error) | DurableError::Retention { cause: error, .. } => {
                Self::from(error).state
            }
            DurableError::Storage(_) => SyncState::Unavailable,
        };
        Self { state, message }
    }
}
impl<E: std::fmt::Display + Into<SyncFailure>> From<storage::SyncError<E>> for SyncFailure {
    fn from(error: storage::SyncError<E>) -> Self {
        let message = error.to_string();
        let state = match error {
            storage::SyncError::Remote(error) => error.into().state,
            storage::SyncError::Protocol(
                lexique_sync::ProtocolError::MembershipFork
                | lexique_sync::ProtocolError::IncompleteBatch(_),
            ) => SyncState::MembershipChanged,
            storage::SyncError::Protocol(
                lexique_sync::ProtocolError::UnsupportedVersion(_)
                | lexique_sync::ProtocolError::UnsupportedEncryption(_),
            ) => SyncState::UpgradeRequired,
            storage::SyncError::Storage(
                storage::StorageError::Database(_) | storage::StorageError::Json(_),
            ) => SyncState::Unavailable,
            storage::SyncError::Storage(storage::StorageError::FutureSchema(_)) => {
                SyncState::UpgradeRequired
            }
            storage::SyncError::Storage(_) | storage::SyncError::Protocol(_) => {
                SyncState::Quarantined
            }
        };
        Self { state, message }
    }
}

#[derive(Clone, Serialize)]
pub(crate) struct SyncView {
    pub epoch: u32,
    pub replicas: Vec<lexique_sync::ReplicaSummary>,
    pub provider: lexique_sync::SyncProvider,
    pub available_providers: Vec<lexique_sync::SyncProvider>,
    pub state: SyncState,
    pub cleanup_pending: bool,
    pub pending: i64,
    pub conflicts: i64,
    pub interval_minutes: u32,
    pub dataset_id: String,
    pub replica_id: String,
    pub folder_id: Option<String>,
    pub folder_name: Option<String>,
    pub account_email: Option<String>,
    pub last_sync_at: Option<String>,
    pub replica_rotated: bool,
    pub client_mode: ClientMode,
    pub default_client_available: bool,
    pub datasets: Vec<DatasetRoot>,
    pub created_folder_id: Option<String>,
    pub report: Option<storage::SyncReport>,
    pub error: Option<String>,
}

impl SyncView {
    pub(super) fn check_provider(
        &self,
        provider: lexique_sync::SyncProvider,
    ) -> Result<(), SyncFailure> {
        if provider == self.provider {
            return Ok(());
        }
        if self.cleanup_pending {
            return Err("sync_provider_cleanup_pending".into());
        }
        if self.folder_id.is_some()
            || self.account_email.is_some()
            || self.state == SyncState::Authorizing
        {
            return Err("sync_provider_connected".into());
        }
        if !self.available_providers.contains(&provider) {
            return Err("sync_provider_unavailable".into());
        }
        Ok(())
    }
    pub(super) fn can_sync(&self) -> bool {
        self.available_providers.contains(&self.provider)
            && !self.cleanup_pending
            && self.folder_id.is_some()
            && !matches!(
                self.state,
                SyncState::UpgradeRequired
                    | SyncState::ReauthorizationNeeded
                    | SyncState::ReplicaRetired
                    | SyncState::MembershipChanged
            )
    }

    pub(super) fn client_saved(&mut self, byo: bool) {
        self.client_mode = if byo {
            ClientMode::Byo
        } else {
            ClientMode::External
        };
        self.state = SyncState::Disconnected;
        self.account_email = None;
        self.error = None;
        self.datasets.clear();
        self.created_folder_id = None;
        self.report = None;
    }

    pub(super) fn refresh(&mut self, fresh: Self) {
        self.provider = fresh.provider;
        self.available_providers = fresh.available_providers;
        if matches!(self.state, SyncState::Synced | SyncState::PendingUpload) {
            self.state = fresh.state;
        }
        self.pending = fresh.pending;
        self.cleanup_pending = fresh.cleanup_pending;
        self.conflicts = fresh.conflicts;
        self.interval_minutes = fresh.interval_minutes;
        self.dataset_id = fresh.dataset_id;
        self.replica_id = fresh.replica_id;
        self.epoch = fresh.epoch;
        self.replicas = fresh.replicas;
        self.folder_id = fresh.folder_id;
        self.folder_name = fresh.folder_name;
        self.last_sync_at = fresh.last_sync_at;
        self.account_email = fresh.account_email;
        self.default_client_available = fresh.default_client_available;
    }
}

pub(super) fn cleanup_pending(db: &Connection) -> Result<bool, SyncFailure> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM app_metadata WHERE key=?1)",
        [super::DISCONNECT_PENDING],
        |r| r.get(0),
    )?)
}

pub(super) fn read_view(db: &Connection, rotated: bool) -> Result<SyncView, SyncFailure> {
    let provider: String = db.query_row("SELECT provider FROM sync_state WHERE id=1", [], |r| {
        r.get(0)
    })?;
    let provider = serde_json::from_value(serde_json::Value::String(provider))?;
    let state = storage::sync_state(db).map_err(SyncFailure::from)?;
    let (status, interval, folder_id, folder_name, last_sync_at) = db.query_row(
        "SELECT status,auto_sync_interval_min,remote_root_id,remote_root_name,last_sync_at FROM sync_state WHERE id=1", [],
        |r| Ok((r.get::<_, String>(0)?,r.get(1)?,r.get::<_, Option<String>>(2)?,r.get(3)?,r.get(4)?))).map_err(SyncFailure::from)?;
    let isolation = storage::sync_reconfiguration(db)?;
    let status = if isolation.is_some() {
        SyncState::ReplicaRetired
    } else {
        SyncState::read(status)?
    };
    let pending = db
        .query_row(
            "SELECT count(*) FROM sync_outbox WHERE published_at IS NULL",
            [],
            |r| r.get(0),
        )
        .map_err(SyncFailure::from)?;
    let account_email: Option<String> = db
        .query_row(
            "SELECT value FROM app_metadata WHERE key=?1",
            [super::ACCOUNT_EMAIL],
            |r| r.get(0),
        )
        .optional()?;
    Ok(SyncView {
        epoch: state.epoch,
        replicas: if folder_id.is_some() {
            storage::sync_replica_roster(db)?
        } else {
            vec![]
        },
        provider,
        available_providers: vec![
            lexique_sync::SyncProvider::GoogleDrive,
            lexique_sync::SyncProvider::OneDrive,
        ],
        cleanup_pending: cleanup_pending(db)?,
        state: if matches!(
            status,
            SyncState::Disconnected
                | SyncState::Synced
                | SyncState::PendingUpload
                | SyncState::Offline
        ) && folder_id.is_none()
            && account_email.is_some()
        {
            SyncState::NeedsFirstConnect
        } else if status == SyncState::Synced && pending > 0 {
            SyncState::PendingUpload
        } else {
            status
        },
        pending,
        conflicts: db
            .query_row(
                "SELECT count(*) FROM sync_conflicts WHERE status='open'",
                [],
                |r| r.get(0),
            )
            .map_err(SyncFailure::from)?,
        interval_minutes: interval,
        dataset_id: state.dataset_id,
        replica_id: state.replica_id,
        folder_id,
        folder_name,
        account_email,
        last_sync_at,
        replica_rotated: rotated,
        client_mode: ClientMode::External,
        default_client_available: provider == lexique_sync::SyncProvider::GoogleDrive
            && crate::google_drive::OAuthConfig::default_available(),
        datasets: vec![],
        created_folder_id: None,
        report: None,
        error: isolation.map(|member| format!("Cloud epoch {} requires reconfiguration. Local learning and pending edits are retained.", member.epoch)),
    })
}

pub(super) fn append_error(error: &mut Option<SyncFailure>, detail: impl std::fmt::Display) {
    match error {
        Some(error) => {
            error.message.push_str("; ");
            error.message.push_str(&detail.to_string());
        }
        None => *error = Some(SyncFailure::unavailable(detail.to_string())),
    }
}

pub(super) fn persisted_failure_state(
    db: &Connection,
    error: &SyncFailure,
) -> Result<SyncState, SyncFailure> {
    if error.state == SyncState::UpgradeRequired {
        return Ok(SyncState::UpgradeRequired);
    }
    let persisted = db.query_row(
        "SELECT status,remote_root_id,EXISTS(SELECT 1 FROM app_metadata WHERE key=?1) FROM sync_state WHERE id=1",
        [super::ACCOUNT_EMAIL],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, bool>(2)?)),
    ).map_err(SyncFailure::from).and_then(|(status, folder, authorized)| {
        Ok((SyncState::read(status)?, folder, authorized))
    }).map_err(|read| SyncFailure::unavailable(format!("{error}; could not read persisted sync status: {read}")))?;
    if storage::sync_reconfiguration(db)
        .map_err(|read| {
            SyncFailure::unavailable(format!(
                "{error}; could not read persisted sync status: {read}"
            ))
        })?
        .is_some()
    {
        return Ok(SyncState::ReplicaRetired);
    }
    Ok(match persisted {
        (SyncState::Quarantined, _, _) => SyncState::Quarantined,
        (SyncState::UpgradeRequired, _, _) => SyncState::UpgradeRequired,
        (SyncState::ReauthorizationNeeded, _, _) => SyncState::ReauthorizationNeeded,
        (_, None, true) if error.state == SyncState::Offline => SyncState::NeedsFirstConnect,
        _ => error.state,
    })
}

pub(super) fn retain_sync_error<E: std::fmt::Display + Into<SyncFailure>>(
    db: &Connection,
    error: storage::SyncError<E>,
) -> SyncFailure {
    let mut error = SyncFailure::from(error);
    if matches!(
        error.state,
        SyncState::Quarantined | SyncState::UpgradeRequired
    ) && let Err(retain) = db.execute(
        "UPDATE sync_state SET status=?1 WHERE id=1",
        [error.state.as_str()],
    ) {
        error.message.push_str(&format!(
            "; could not retain {}: {retain}",
            error.state.as_str()
        ));
    }
    error
}

pub(super) fn status_name(status: storage::SyncStatus) -> SyncState {
    match status {
        storage::SyncStatus::UpToDate => SyncState::Synced,
        storage::SyncStatus::PendingUpload => SyncState::PendingUpload,
        storage::SyncStatus::WaitingForCompleteBatch => SyncState::WaitingForCompleteBatch,
        storage::SyncStatus::NeedsFirstConnect => SyncState::NeedsFirstConnect,
        storage::SyncStatus::Quarantined => SyncState::Quarantined,
        storage::SyncStatus::ReplicaRetired => SyncState::ReplicaRetired,
        storage::SyncStatus::MembershipChanged => SyncState::MembershipChanged,
    }
}
