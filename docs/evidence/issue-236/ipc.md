# Native synchronization IPC handoff

Ticket #236; consumer #237. Commands are granted only to the local `main`
window. The backend also validates the calling window label and application
origin. Packaged origins are `tauri://localhost` and `http://tauri.localhost`;
the debug development origin is `http://127.0.0.1:1420`.

## Commands and event

`invoke('sync_status')` returns `SyncView` directly. Subscribe to the main-window
`lexique-sync-status` event with the same payload. Retrieve status after subscribing
so startup changes are not lost. This read remains available during network work.

`invoke('sync_action', { action: { action: 'manual' } })` uses the following
strict discriminated request union. Unknown fields and unknown actions fail.
Responses are `{kind, data}`. Errors reject the invocation with the original
native/storage error context; an accepted OAuth/manual request completes through
status events. No request accepts a filesystem path, token, client secret, upload
bytes, network URL or UI branch position.

| action | Additional fields | Response kind |
| --- | --- | --- |
| `manual` | none | `accepted`, data `{started: boolean}`; overlapping triggers coalesce |
| `oauth_start` | none | `accepted`; opens system browser and receives native PKCE callback |
| `oauth_cancel` | none | `accepted`; cancels active or queued authorization |
| `disconnect` | none | `status`; removes binding and clears/revokes native tokens |
| `datasets` | none | `datasets`, `DatasetRoot[]` |
| `preview` | `folder_id: string|null` | `preview`, `{local: SyncDatasetSummary, remote: SyncDatasetPreview|null}` |
| `create_dataset` | none | `status`; creates and initializes a separate dataset from local data |
| `connect` | `folder_id: string|null`, `choice: 'merge'|'replace_local'|'new_dataset'` | `status` |
| `interval` | `minutes: 0|5|15|30` | `status`; durable device-only setting |
| `client` | `client_id: string|null` | `status`; protected native client selection, null selects the native default configuration |
| `history` | `limit: integer`, 1–100 | `history`, newest-first `CycleHistory[]` |
| `conflicts` | none | `conflicts`, protocol `SnapshotConflict[]` |
| `card_history` | `card_sync_id: string` | `card_history`, protocol rating/undo `SnapshotRecord[]` |
| `resolve` | `conflict_id`, exactly one of `selected_op_id: string` or `result: ConflictValue` | `resolution`, durable `OplogRecord` |
| `media_anomalies` | none | `media_anomalies`, `{path, reason}[]` |
| `repair` | `choice: 'recheck'|'new_dataset'` | `status`; actual validation or new checkpoint publication |

`connect` requires a discovered folder for merge/replacement. Null folder is
allowed for `new_dataset` and creates a separate root. The newly created root
reported by OAuth discovery bootstraps from local data. Existing roots always
require an explicit first-connect choice. Replacement uses the complete existing
native ZIP backup collector, including retained audio, under maintenance and
speech/GC pauses. Its backup is retained below the native data directory's
`backups` directory; no path is returned through IPC.

Call `preview` before presenting first-connect choices. A null folder returns
only the current local summary; a discovered folder additionally downloads and
validates remote checkpoints and oplogs into isolated temporary SQLite. It
never modifies live learning or uploads. Summary fields are `vocabulary`,
`grammar`, `categories`, nullable ISO `recent_update`. Remote preview contains
`summary`, `ready`, `report`; block merge/replacement while `ready` is false.
Post-checkpoint operations are included in the remote summary.

## DTOs

`SyncView` contains `state`, `pending`, `conflicts`, `interval_minutes`,
`dataset_id`, `replica_id`, nullable `folder_id`, `folder_name`, `account_email`,
`last_sync_at`, boolean `replica_rotated`, `client_mode` (`external` or `byo`),
`datasets`, nullable `created_folder_id`, `report` and `error`. State values are
`disconnected`, `needs_first_connect`, `authorizing`, `syncing`, `synced`,
`pending_upload`, `waiting_for_complete_batch`, `quarantined`, `upgrade_required`, `cancelled`,
`configuration_needed`, `reauthorization_needed`, `offline`, `unavailable`.
`account_email` comes from Drive `about.get` with `fields=user(emailAddress)`;
the scope remains `drive.file`. It is retained as device-only metadata.

`DatasetRoot` contains `folder_id`, `name`, `dataset_id`, nullable `modified_time`.
`SyncReport` contains protocol `status`, `applied`, `published`, `pending`,
`conflicts`, nullable `detail`. `applied` and `pending` count operations;
`published` counts committed batches; `conflicts` counts open conflicts. Report statuses are `up_to_date`, `pending_upload`,
`waiting_for_complete_batch`, `needs_first_connect`, `quarantined`.
`CycleHistory` contains ISO `started_at`, `finished_at`, `status`, numeric `applied`,
`published`, `pending`, nullable `error`. Counts are JSON integers; protocol
counters/timestamps inside oplog/history retain their decimal string contracts.

For conflicts and history, use the typed protocol DTOs in
[the protocol README](../../../crates/sync/README.md) and
[storage APIs](../../../crates/storage/README.md). Each branch exposes `op_ids`
and its saved value. Submit the selected branch's **first stable operation ID**
as `selected_op_id`; never submit `a`, `b`, a display index or recomputed FSRS
state. The backend validates the ID against the still-open conflict, commits
resolution and unlocks the actual entity atomically. Content merging instead
submits the typed `ConflictValue` as `result`.

## Configuration and lifecycle

Default OAuth configuration is injected into the native binary at build time using
`LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG`, a private installed Desktop OAuth JSON path.
`pnpm desktop:build` stages a temporary fixed-name input and removes it after the build.
An unset build input produces a binary requiring runtime configuration or BYO.
Native runtime `LEXIQUE_GOOGLE_OAUTH_CONFIG` optionally overrides the packaged default.
Default client values never cross IPC. BYO selection persists in the protected
`google_drive_client` slot across restart. A matching default supplies its secret;
a different BYO Client ID overrides the default without inheriting its secret.
The existing `client_mode: external` value denotes either native default source;
tokens use the separate protected `google_drive_oauth` slot. Unreadable client
credentials require recovery or reauthorization while local learning stays available.
Disconnect clears local credentials even if reading or revoking fails, and reports
that failure. If clearing also fails, the error retains the primary failure and
the local cleanup failure.

The scheduler starts with a delayed pull, defaults to five minutes, debounces
outbox additions for thirty seconds, limits upload frequency, adds jitter and
backs off failures. Upload spacing and retry timers survive restart. It polls durable outbox state rather than adding network
requests to rating commands. Startup and periodic pulls can defer local uploads.
Shutdown signals cancellation and returns without joining a network worker;
frozen batches and reserved provider IDs remain durable for retry. Formal restore
cancels network work before maintenance and waits at most five seconds for the
sync connection to close before replacing the database. First-connect replacement
retains native binding, reserved provider IDs and diagnostic history before
subsequent network work, so interruption remains retryable.

Installation markers live outside the portable directory and bind installation
identity to its canonical directory. A copied directory receives a new replica
and sequence 1 while keeping entity identities and pending original operation
provenance. Directory moves may conservatively rotate replica identity too.

The renderer UI and real Google/two-device acceptance belong to #237 and #238.
