# Shared learning JSON ABI

The desktop and WebAssembly hosts call `lexique-core` for original learning-day usage, review scope, pause and due eligibility, candidate order, snapshot v6 admission and construction. The same artifact includes `lexique-sync` conflict, history, scheduling-clock, deletion-barrier and verified-checkpoint decisions. SQLite reads and writes, filesystem access, network access, time and random identity generation remain host responsibilities.

Build with `pnpm learning:build` and run the native and actual WebAssembly fixtures with `pnpm test:learning`. The artifact is `target/wasm32-unknown-unknown/wasm/lexique_core.wasm`; it has no host imports. Existing `schedule_request`, `schedule_execute` and `schedule_result` exports remain available.

## Entries and limits

`lexique_core::json::execute_json(entry, bytes)` is the native counterpart of the WASM ABI. Every result is UTF-8 JSON containing either `{"Ok": value}` or `{"Err": "message"}`. Invalid UTF-8, malformed input, unknown entries, invalid domain values and exceeded limits return real errors.

Browser hosts and the native/WASM parity scripts use the frozen `JsonEntry` table in
`scripts/wasm-json.mjs`, with readonly literal declarations in `wasm-json.d.mts`.
Its named entries retain the numeric values below and the existing Rust dispatch.

| Entry | Input | Input limit | Output limit |
| --- | --- | --- | --- |
| 1 | Existing `ScheduleRequest` | 16 KiB | 64 KiB |
| 2 | Learning day, host time, settings, effective ratings and retained usage | 16 KiB | 1 MiB |
| 3 | Host time, timezone, scope, settings, usage, ratings and candidates | 16 KiB | 1 MiB |
| 4 | Commit manifest | 1 MiB | 2 MiB |
| 5 | Oplog JSONL segment | 16 MiB | 32 MiB |
| 6 | Tagged sync decision request | 16 MiB | 32 MiB |
| 7 | `{captured_at, snapshot}` for strict import | 64 MiB | 64 MiB |
| 8 | `{captured_at, snapshot}` for v6 construction | 64 MiB | 64 MiB |
| 9 | `{manifest, objects}` for checkpoint verification | 64 MiB | 64 MiB |
| 10 | `{candidates: [{manifest, objects}]}` for verified checkpoint selection | 64 MiB | 64 MiB |
| 11 | `{now, id}` for host context validation | 16 KiB | 64 KiB |
| 12 | Host context and operation facts for oplog construction | 1 MiB | 2 MiB |
| 13 | Tagged bounded learning-host plan: `context`, `clock`, `eligibility`, `candidates`, `window` | 16 KiB | 64 KiB |
| 14 | Eight-byte little-endian signed capture time, followed by raw JSON or desktop Stored ZIP bytes | 64 MiB | 64 MiB |
| 15 | Dataset metadata, validated with the shared protocol decoder | 1 MiB | 2 MiB |
| 16 | `{manifest, objects, base}` for complete immutable oplog-batch verification | 64 MiB | 64 MiB |
| 17 | Immutable v2 membership transition and checkpoint manifest | 1 MiB | 2 MiB |
| 18 | `{dataset_id, transitions}` for membership chain selection | 1 MiB | 2 MiB |
| 19 | Durable replica acknowledgment | 1 MiB | 2 MiB |
| 20 | `{known, acks, membership}` for the replica roster | 1 MiB | 2 MiB |
| 21 | Immutable v2 GC replacement proof | 1 MiB | 2 MiB |
| 22 | `{dataset_id, replacements}` for the complete replacement chain | 64 MiB | 2 MiB |
| 23 | `{request, candidates}` for GC planning with verified checkpoint objects | 64 MiB | 2 MiB |
| 24 | `{replacement, manifests, checkpoints}` for trusted fallback baseline/chain validation | 64 MiB | 2 MiB |
| 25 | Replacement proof to derive controlled managed deletion tokens | 1 MiB | 2 MiB |
| 26 | `{replacement, latest, records, frontier}` to compare host replay with the verified latest checkpoint | 64 MiB | 2 MiB |

Entry 6 actions are `conflict`, `headword_conflict`, `clock`, `delete`, `plan`, `history`, `identity`, `deletion_conflict`, `deleted_conflict` and `resolve`. Merge requests validate operations, ancestry and retained history before making decisions. Checkpoint and batch objects are JSONL strings; the aggregate request limit applies after JSON escaping. Objects are verified against the manifest before selection or application, including sequence and transaction-group completeness. Entry 12 uses the supplied host ID and Unix time, validates the operation, and supplies its protocol header and creation timestamp.

The host creates random 128-bit identities and supplies time. Generated IDs, dataset IDs, replica IDs, commit IDs and transaction-group IDs use 32 lowercase hexadecimal characters. Existing portable grammar exchange identities and historical operation names retain their established protocol contracts. Scheduling-clock inputs use milliseconds; learning timestamps and host `now` use Unix seconds. Pure computation reads no system clock or randomness.

Entry 13 supports large stored collections without passing an entire history or queue through a 16 KiB request. The Web host batches rating and retained-usage facts through entry 2, carrying forward the Rust-produced totals as aggregate usage. It batches candidate facts through entry 13, sorts opaque rank keys returned by Rust, and supplies global class counts and usage to `window`. Rust owns classification, quota admission, balancing, empty-queue reasons and window positions; the host only selects the returned records. Windows contain at most four cards, and each candidate class supports up to 1,000,000 entries. Native selection and bounded windows share the same admission and position functions.

GC planning requires all current nonretired replicas to acknowledge the latest complete
checkpoint. Before publishing its immutable v2 proof, the host replays the previous
checkpoint and retained chain through its existing apply path; entry 26 compares every
learning/history record and the frontier. Entries 21–25 validate identity, replacement
ancestry and the retained baseline, and derive only obsolete managed paths. SQLite and
strict IndexedDB own the durable 16-object retry plan; the WASM module deletes nothing.

## Buffer lifecycle

1. Call `abi_request(entry, byte_length)`. Zero means allocation was refused; `abi_execute` then returns the associated error.
2. Obtain a fresh view of exported `memory.buffer`, validate the pointer range, and write exactly those UTF-8 bytes.
3. Call `abi_execute(entry, pointer, byte_length)`. The entry, pointer and length must match the current allocation. Rust validates these facts before reading its owned buffer.
4. Read `abi_result()` and `abi_result_len()`, validate the range and output limit, and copy the result before decoding it.
5. Call `abi_release()` in a `finally` block. Every new request and release invalidates all previous pointers and views.

Execution frees the input allocation. Release frees the output allocation and resets buffer capacities to zero. WebAssembly memory retains its high-water pages for reuse; release does not shrink the exported memory. Hosts requiring complete reclamation can drop an isolated instance after copying the result and reuse the compiled module for subsequent instances. [The host helper](../scripts/wasm-json.mjs) performs range checks, fatal UTF-8 decoding, result copying and release.

## Learning and snapshot semantics

Effective ratings exclude inactive and undone history. Usage is classified using each rating's recorded timezone and learning day, then combined with retained usage from that original day. Current timezone changes never rewrite historical days. Offline excess remains in history; remaining limits saturate at zero. Intraday learning remains eligible after daily quota exhaustion.

Vocabulary scopes include recognition and listening cards selected by the category union or the uncategorized condition. Grammar cards remain independent. Pause, sync locks and future due times exclude candidates before quota admission. The desktop retains its persisted queue positions and audio availability boundary; pure selection preserves the established review-day ordering, new/review interleaving and independent sibling cards.

Snapshot construction supplies empty desktop audio/task collections and default dictionary, speech, interface and conjugation metadata where absent. It requires learning state and runs the same full validation used by desktop import and capture. Existing snapshot versions remain supported by strict import. Snapshot v6 includes identity watermarks and committed sync identities, conflicts, aliases, tombstones and confirmed history.

Entry 14 reads raw JSON v1–v6 and the desktop Stored archive's `snapshot.json` or
`learning-snapshot.json`, rejecting duplicate or ambiguous entries, unsupported
compression, encryption and inconsistent headers. JSON/manifest CRC is checked;
`audio/*` bytes are discarded. Included references become `source_missing`, with
audio-version verification `missing`, before the shared snapshot validator runs.
The archive layout follows [ZIP APPNOTE](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT)
sections 4.3.7, 4.3.12 and 4.3.16. It introduces no host imports or decompressor.

The fixed FSRS `6.6.2` implementation, scalar math, recorded parameters and timezone database remain unchanged. Choosing a saved conflict branch or projecting history preserves the saved schedule rather than rerunning FSRS.
