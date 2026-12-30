# Sync file protocol

`lexique-sync` implements ticket #232 under spec #231. It uses only serde,
serde_json and sha2; production code opens no files, connects to no network,
and depends on neither SQLite nor Tauri. Callers supply `Read` inputs or byte
slices, and implement `RemoteSyncStore` at the platform boundary.

## Wire records

- `DatasetMetadata` is `dataset.json`: protocol version 1, dataset identity,
  positive epoch, `encryption: "none"`, creation time and originating replica.
- `OplogRecord` carries dataset/epoch, replica/sequence, operation and transaction
  identities, creation time, and an optional entity identity with generation and
  parent operation. Its `operation` contains the tagged `{op_type, payload}`
  object. Only `settings.set_scheduling` has a null entity; its target and clock
  are in the payload. All sixteen v1 operation types are represented by `Operation`.
- `SnapshotRecord` uses `{record_type, payload}`. One header begins the checkpoint,
  followed by learning records, categories/memberships, cards/progress, ratings,
  undo history, retained usage, deleted grammar operations, unresolved conflicts,
  tombstones, settings and identity aliases. Empty collections emit no rows.
  Rating and undo history retain whether each operation remains active after
  conflict resolution; unselected branches remain available as history.
  All five scheduling settings must be present exactly once. Grammar question and
  answer live on their card. Full tombstones retain entity kind and generation.
- `CommitManifest` uses the fields in spec section 3.4. A checkpoint's commit ID
  is its checkpoint ID. Snapshot descriptors have null sequence bounds; oplog
  descriptors have inclusive start/end sequences. v1 `superseded_by` is null.

Dataset, replica, commit and generated entity identities are 32 lowercase hex
characters. Grammar entity identities preserve the existing imported exchange
identity contract: nonempty ASCII alphanumeric characters and hyphens.
All entity references use sync identities rather than local database row IDs.

Sequence, generation, frontier, usage and logical-clock counters are canonical
decimal strings (`Counter`, full u64 range). Unix seconds/milliseconds are signed
decimal strings (`Timestamp`, full i64 range); vocabulary/grammar creation and
update times use milliseconds, review/deletion times use seconds. Protocol version,
epoch, bounded object byte/record counts, and bounded scheduling values are JSON
integers. FSRS values use `FiniteF32` and retain f32 precision without accepting
NaN, infinity, null, or overflow to infinity.

## Codec and acceptance boundaries

`encode_json` and `encode_jsonl` sort object keys recursively, preserve array
order, emit compact UTF-8 without a BOM, and append LF to each record.
`decode_json` accepts one bounded JSON object. `decode_jsonl` requires nonempty,
LF-terminated records and rejects CRLF, truncated final lines and empty objects.
The JSON content of a line is at most 1 MiB, excluding its LF; object limits
include all bytes: 16 MiB for oplogs and 64 MiB per checkpoint chunk. Reads stop
at the applicable limit rather than consuming an unbounded input. JSON containers
are limited to 32 levels, and duplicate decoded keys are rejected at every level.
Typed records reject unknown fields. Newer versions and unsupported encryption
return distinct blocking errors before decoding their unknown payload schemas.

`verify_object` checks declared bytes, record count and SHA-256. It does not
deserialize records. `verify_oplog_batch` additionally checks every operation,
descriptor range, publisher/dataset/epoch, contiguous frontier and transaction
group. No transaction group may span objects or reappear after another group.
Missing objects or sequences return `IncompleteBatch`; no partial batch is returned.

`verify_checkpoint` verifies every chunk in manifest order and checks its unique
header and scheduling settings before returning `VerifiedCheckpoint`.
`select_checkpoint` accepts only these verified checkpoints. It selects the largest
epoch, removes frontiers strictly dominated by another candidate, then chooses
the lexicographically largest checkpoint ID among equal or concurrent frontiers.
Missing frontier entries mean zero. Candidates must belong to one dataset.

`RemoteSyncStore` exposes asynchronous paged discovery, size-bounded reads and
immutable writes. An existing identical object is a successful retry; an existing
different object is an error. Provider IDs/cursors remain opaque. The adapter owns
authorization, transport, uncertainty recovery and provider-specific durability.

## Conflict resolution wire value

`ResolveConflict` carries `conflict_id`, canonical `branch_a_op_ids` and
`branch_b_op_ids`, and typed `result`. Card resolutions additionally carry optional
`selected_branch`, a string naming the selected branch's first stable operation ID.
For example, `"selected_branch":"rating-op-b"` selects the history headed by
`rating-op-b`, independently of delivery or display order. The ID must be one of
the target conflict's two head IDs and its saved CardState must match `result`.
Identical CardState values from different ratings still require explicit history
selection. Content-only resolutions omit the field; existing fixtures are unchanged.
Storage resolves histories and unlocks the actual entity in the same transaction
that enqueues this operation; it never reruns FSRS to select a schedule.

## Controlled history collection

`plan_gc` accepts verified checkpoints, complete manifest inventory, durable acks and
the known current replica set. Missing acknowledgments, old baselines, gaps, forks,
conflicts or unpublished operations block planning. The previous checkpoint frontier
is the cleanup boundary. Latest and previous checkpoints and the whole intervening
chain remain retained; this implementation also keeps every older checkpoint.

The host replays retained history through its existing apply path. `verify_gc_replay`
compares every protocol record with the verified latest checkpoint before publication.
`GcReplacement` is immutable v2 metadata in the commits directory; all parents remain
discoverable. The supported v1 decoder rejects its header with `UnsupportedVersion(2)`
before interpreting its fields. New readers scan proofs before inspecting removed
known commits and accept only exact manifests covered by those proofs.

`ManagedDelete` has private fields and comes only from a valid replacement. Adapters
check the bound dataset, managed relative path, directory ownership and complete record
or object bytes. Historical JSON encodings compare as strict full typed records; oplog
bytes must match their descriptors. A 404 is idempotent success; all other failures keep
durable retry work. `supports_delete` defaults to false for read/write-only adapters.
`verify_gc_recovery` requires the trusted previous checkpoint and complete retained
chain before using fallback. No learning, rating, undo or quota record is deleted.

## Verification

```text
cargo test --locked --offline -p lexique-sync
cargo fmt --all --check
pnpm rust:test:build
pnpm test:rust
```

The backend prebuild and hard 60-second test runner include this crate.
Fixtures are synthetic and contain no personal learning data or credentials.
Storage/outbox, merge behavior and real cloud/platform execution belong to the
subsequent #233–#238 slices.
