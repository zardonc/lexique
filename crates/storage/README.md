# Learning storage and sync outbox

Schema 22 keeps local integer record/card/category keys and maps them through
`sync_entity_identities`. Grammar sync identities are the existing exchange
identities. Identity triggers cover normal writes, content imports and portable
snapshot restores. Deletion leaves a generation tombstone before removing the
mapping; grammar deletion retains rating/undo provenance and consumed quota.

`configure_learning_connection` applies foreign keys, the 5-second busy timeout
and FULL synchronous durability to writable and read-only user-library opens.
`initialize` also applies it, including when the schema is already current.

All synchronized local actions use the existing IMMEDIATE business transaction.
The same transaction allocates a sequence, writes a typed `lexique_sync::OplogRecord`
to `sync_outbox.payload_json`, and advances entity parents and setting clocks.
Local outbox encoding preserves complete supported imports, including records larger
than the 1-MiB wire-line limit. Reads and unpublished dataset rebinding retain the
complete typed value and original operation provenance. Freezing/publication still
applies strict wire limits: an oversized operation returns a visible error and
remains pending with its local learning data intact.
Compound actions share `tx_group_id`; rollback also rolls back sequence allocation.
Replayed save/rating/undo requests emit no duplicate operations. Device preferences,
queue changes, resource catalogs, credentials and audio work emit no operations.
Batch addition emits only its newly created cards, including savepoint rollback
for individual failures.

`sync_state`, `sync_identity`, `sync_outbox` and `sync_frontier` expose the local
protocol state. SQLite counters use its nonnegative signed integer range; wire
counters are checked before entering SQLite. Frozen records retain their original
parent, replica, sequence and complete FSRS result. `sync_review_history` separates
rating and undo operation namespaces and preserves inactive/removed history.
`sync_retained_usage` preserves per-source quota identities alongside the existing
daily usage projection. Legacy ratings enter the initial checkpoint at sequence
zero, without inventing pre-migration oplog events. Legacy undo timestamps retain
the original review timestamp because older databases did not record an undo time.

## Checkpoints and S2 reconciliation

- `export_sync_checkpoint(&mut Connection, checkpoint_id)` returns typed snapshot
  rows. Its header, business data, histories, settings/clocks, open conflicts,
  aliases and complete tombstones come from one read transaction. The local frontier
  is `next_seq - 1`; remote frontiers are read in that same view. It performs no
  queue, preference or audio writes. The caller encodes/chunks and publishes through
  the existing protocol crate.
- `stage_sync_checkpoint(&VerifiedCheckpoint)` creates and validates a separate
  in-memory database. Wire/object verification belongs to `lexique-sync` first;
  storage then checks domain content, identities, references, progress and quotas.
  `StagedSyncCheckpoint::connection()` and `records()` expose the staged view.
- `activate_sync_checkpoint(&mut Connection, StagedSyncCheckpoint)` holds an
  IMMEDIATE transaction. An empty learning destination with no pending outbox is
  installed atomically, preserving device settings and its distinct replica ID.
  Existing learning, tombstones/history or pending local operations return
  `CheckpointActivation::ReconciliationRequired { checkpoint, local_outbox }`.
  No active rows are removed, and local operations committed during staging remain
  intact. Call S2 reconciliation or the explicit backed-up replacement flow before
  activation; this API does not silently replace an active database.

Portable `LearningSnapshot` writes v6 and still reads earlier versions. It is
independent of cloud binding: restore into its isolated destination assigns a new
replica with sequence 1, rebuilds mappings (retaining grammar exchange identities),
and retains committed identities, history, conflicts, aliases and tombstones without
emitting local outbox operations. Cloud frontiers travel in sync checkpoints. Returning to an older
application requires its supported pre-upgrade backup and a separate data directory;
schema 24 cannot be opened by an older schema reader, and older snapshot readers reject v6.

## SQLite synchronization engine (#234)

Schema 23 introduced the additive engine tables; the current schema is 24. `sync_applied_ops` remains the operation digest receipt and
`sync_batches` remains the durable upload state. Two additional tables are used:
`sync_operation_records` stores received operations and checkpoint common bases
because digest receipts cannot reconstruct content ancestry or unchosen branches.
Checkpoint baselines retain the selected history IDs when the checkpoint's head
is a resolution whose operation body is absent, preserving later branch selection.
Local operations reuse the existing durable outbox without a duplicate journal write;
`sync_verified_commits` stores immutable manifests because operation receipts cannot
detect later deletion or mutation of a checkpoint or its media. Frozen manifests
and checkpoint bytes live in the existing batch table. Upgrades preserve learning,
outbox, provider IDs, frozen bytes, histories, preferences and audio; schema-22
frozen oplogs are reconstructed and hash checked before upload.

The scheduling/IPC host (#236) consumes:

- `synchronize(&mut Connection, &impl RemoteSyncStore)` for one bounded cycle.
  It verifies complete objects before applying a batch in one IMMEDIATE transaction;
  applied operations, frontier and verified manifest receipt commit together.
  Remote application bypasses local outbox generation. It uploads frozen objects,
  verifies readback, then uploads and verifies their immutable manifest. A cycle
  freezes only operations committed before its upload phase, so concurrent learning
  stays pending for the next cycle. No SQLite transaction crosses a network await.
- `SyncReport { status, applied, published, pending, conflicts, detail }` and
  `SyncStatus::{UpToDate, PendingUpload, WaitingForCompleteBatch, NeedsFirstConnect,
  Quarantined}`. Integrity errors quarantine without clearing learning/outbox.
  `SyncError::{Storage, Protocol, Remote}` retains the concrete failure; the host
  maps provider authorization, offline, rate-limit and immutable-write errors into
  its UI/retry policy. Cancellation leaves frozen/uploading batches retryable.
- `freeze_sync_batch` exposes durable `FrozenSyncBatch { batch_id, manifest,
  objects }`. Transaction groups stay intact at the 2,000-operation/4-MiB threshold;
  the protocol's 16-MiB hard bound rejects an oversized group before persistence.
  Initial publication includes a checkpoint. Later checkpoints require catch-up,
  no open conflicts, and 2,000 operations or 50 segments since the latest fully
  covered checkpoint. Snapshot chunks split only between records at 64 MiB.
- `connect_sync_dataset(..., FirstConnectChoice, retain_backup)` implements Merge,
  ReplaceLocal and NewDataset. Merge reconciles the validated isolated checkpoint
  transactionally, retaining local operations. ReplaceLocal calls the host's trusted
  complete-backup callback with the captured portable snapshot before replacing the
  database using SQLite backup. The host must pause learning/audio workers and retain
  the existing complete backup, including local audio files; a successful callback
  means the backup is durable. NewDataset requires a newly created empty provider
  folder and leaves the old remote dataset intact.
- `reconcile_sync_checkpoint` and `replace_sync_checkpoint` consume S1's staged
  checkpoint directly. `bind_sync_dataset` binds an unpublished local library;
  `sync_local_id` resolves canonical identities and aliases to actual local IDs.

The conflict UI (#237) consumes `sync_conflicts` and `sync_card_history`. Content
resolution uses `resolve_sync_conflict(db, conflict_id, ConflictValue)`.
Category rename resolution accepts only one of the two saved category values.
Card history selection uses `resolve_sync_conflict_branch(db, conflict_id, selected_op_id)` where
`selected_op_id` is the selected branch's **first operation ID**, never a display
position. Unknown IDs fail before any write. The selected saved schedule and its
ancestry become active without rerunning FSRS; every unchosen history remains
stored and inactive. Identical schedules with distinct ratings require explicit
selection. The resulting `conflict.resolve` operation enters the ordinary outbox.
Open conflicts lock actual notes/cards and invalidate existing queue projections;
other notes/cards remain available. Multiple concurrent writers produce canonical
conflict pairs, and superseded branch heads do not leave stale locks. Independent
offline resolutions of the same conflict become a new explicit conflict.

## Verification

```text
pnpm rust:test:build
pnpm test:rust
cargo fmt --all --check
cargo check --locked -p lexique-desktop
```

For the controlled Windows S2 gate, after executable precompilation prepare
doctest compilation separately with `cargo test --locked -p lexique-core
-p lexique-storage -p lexique-dictionary -p lexique-sync --doc`, then set
`$env:RUST_TEST_THREADS='4'` in PowerShell before `pnpm test:rust`. All tests and
explicit concurrency workloads remain included, with the default database path
and the same hard 60-second limit. Default-worker failures are recorded separately
in [verification](../../docs/verification.md).
`pnpm rust:test:build` also lists the exact Cargo test artifacts to prepare measured
executable startup separately; this runs no assertions. The focused preparation
self-check is `node --test scripts/test-rust.test.mjs`.

`sync_storage` and `sync_recovery` cover migration, transaction failures, idempotency,
settings/local exclusions, checkpoint staging/activation and actual subprocess exits
on both sides of commit. `sync_engine` and `sync_remote` exercise actual SQLite
replicas with fake immutable stores, offline concurrency, conflict resolution,
quota/history projection, interrupted uploads, incomplete batches, sequence gaps
and media mutation/deletion. Real provider authorization and native desktop
acceptance remain separate gates. All fixtures contain synthetic learning data.


## Native runtime support (#236)

Schema 24 preserves every outbox row while changing its primary key to
`(replica_id, seq)`. Copied installations can restart their own sequence at one
and still publish original pending operations with their original provenance.
`rotate_sync_replica` preserves dataset/entity identities and remote frontier;
external native installation markers distinguish two portable copies on the
same machine. Migration retains all learning, audio, settings and frozen batches.
Older application versions cannot open schema 24; retain a complete backup for
rollback rather than downgrading this database in place.

Schema 25 renames Google binding, cursor and frozen-file columns to provider-neutral
fields, preserving all outbox rows, frozen manifests, cursors and cleanup state.
`sync_upload_sessions(provider, root_id, path, remote_handle_json)` retains reserved
Google IDs and future provider upload handles before upload; `sync_cycle_history` and
`sync_media_anomalies` retain native diagnostics. Native retry timers and provider
account email use device-only metadata, outside synchronization checkpoints.
OAuth client configuration and tokens are never stored in these tables.

First-connect Merge seeds missing local content for reconciliation, pulls complete
remote changes, then publishes the full reconciled checkpoint before incremental
batches. This preserves restored/deleted history, quota, tombstones and scheduling
settings even when existing pending operations precede their foundational records.
Already-bound replicas reconcile newer checkpoints before applying dependent batches.
After Disconnect, a new dataset
retains old batch bytes and publishes local operations through a new replica sequence.
Checkpoint conflict branches pass the same content validation as portable backups.
The native host downloads and stages replacements before closing readers, persists
Drive Changes inventory and cursor together with a daily rescan and explicit
revalidation rescan, and stores BYO clients in protected credentials. Unreadable
BYO credentials leave local learning available and can be replaced or cleared.
The native binary supports a privately injected compile-time Desktop OAuth default,
with optional runtime external configuration and protected BYO selection overrides.
Disconnect reports credential read/revocation failures while attempting local cleanup.

`synchronize_with_upload(db, remote, false)` performs a validated pull without
publishing pending operations or initializing an empty provider root.
`sync_dataset_summary` returns vocabulary/grammar/category counts and the most
recent saved/review/operation timestamp. `preview_sync_dataset(remote)` builds
an isolated temporary SQLite replica, including operations after the checkpoint,
and returns `{summary, ready, report}` without modifying local or remote data.
The native first-connect UI must obtain both summaries before offering choices.
A newly created provider root containing only matching `dataset.json` is also
accepted by `NewDataset`. Replacement invokes the complete-backup callback before
opening its SQLite write transaction so the native collector can safely open its
own connection while maintenance and audio workers are paused. Native installation
and folder binding, reserved IDs and diagnostic history survive the replacement
before its next network await, retaining interruption recovery.

## Durable controlled GC

`collect_sync_history` reuses verified remote discovery, staged checkpoint databases
and the existing operation application path. It verifies previous-plus-retained-chain
recovery against the entire latest checkpoint before publishing an immutable v2
replacement. `app_metadata` stores the pending plan, remaining paths and dataset-scoped
trusted proof. Each call deletes at most 16 proven obsolete transport objects and
persists each completion. Remote errors, lost responses and SQLite progress aborts
retain retry work; already absent objects complete idempotently after reopen.

Changed inventory, missing durable acknowledgments, local outbox or conflicts pause
cleanup. A later safe plan must advance or preserve the recovery baseline and retain
proof for all visible unfinished deletions, including objects whose commit was already
removed. Checkpoint objects, learning/history and outbox remain retained. Corrupt latest
recovery accepts only the previous checkpoint and chain named by the trusted proof;
missing or forked proofs stop rather than treating removal as ordinary corruption.

See [native IPC contract](../../docs/evidence/issue-236/ipc.md).
