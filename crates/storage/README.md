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
  intact. S2 must reconcile or use the explicit backed-up replacement flow before
  activation; this API does not silently replace an active database.

Portable `LearningSnapshot` remains v5 and still reads earlier versions. It is
independent of cloud binding: restore into its isolated destination assigns a new
replica with sequence 1, rebuilds mappings (retaining grammar exchange identities),
and seeds initial history/clocks without emitting local outbox operations. Cloud
entity identities and frontiers travel in sync checkpoints. Returning to an older
application requires its supported pre-upgrade backup and a separate data directory;
schema 22 cannot be opened by a schema-21 reader.

## Verification

```text
pnpm rust:test:build
pnpm test:rust
cargo fmt --all --check
cargo check --locked -p lexique-desktop
```

`sync_storage` and `sync_recovery` cover migration, transaction failures, idempotency,
settings/local exclusions, checkpoint staging/activation and actual subprocess exits
on both sides of commit. Tests use synthetic data. Network synchronization, merge
decisions and platform cloud acceptance belong to S2 and the desktop slices.
