# SQLite synchronization engine S2 (#234)

Date: 2026-12-01. Windows x64 checkout:
`C:/Users/inthe/.t3/worktrees/lexique/t3-4c34b4c6-e363f38982b41001`,
branch `t3/sync-engine-s2`, base `3b9a536c7548a19ca8a0e41ce3cf56a92c7c8d40`.
Raw synthetic execution evidence remains under this checkout's `target/issue-234/`.
No real credentials, Google requests, or personal learning data were used.

## Scope and handoff

The real SQLite engine applies complete verified operations atomically without
reentering outbox, deduplicates operation IDs, preserves transaction groups in
durable upload batches, verifies immutable objects before publishing manifests,
and publishes initial and threshold checkpoints. First connection supports merge,
backup-before-replacement, and independent datasets. Device preferences remain
local. Schema 23 is additive over schema 22; existing outbox, upload batches,
identities, histories, preferences, and audio survive both migration paths.

Received operation bodies and checkpoint selected-history ancestry use
`sync_operation_records`; local ancestry reuses schema-22 outbox. Manifest receipts
use `sync_verified_commits` to detect later deletion or mutation. Neither failure
clears the local library. Existing batch persistence stores frozen manifests and
checkpoint bytes. Older readers reject schema 23; rollback requires the existing
supported backup and a separate data directory.

Scheduling and IPC (#236) use `synchronize`, `connect_sync_dataset`,
`freeze_sync_batch`, `SyncReport`, `SyncStatus`, and concrete `SyncError` variants.
Conflict UI (#237) uses `sync_conflicts`, `sync_card_history`,
`resolve_sync_conflict`, and `resolve_sync_conflict_branch`. The card selection
wire value is the selected branch's first stable operation ID. Equal schedules
still require a history choice. Selection preserves unchosen history and never
reruns FSRS. Independent offline resolutions form a new explicit conflict.
Details and backup-callback requirements are in the [storage API](../../../crates/storage/README.md)
and [wire API](../../../crates/sync/README.md).

## Verification and timing

Thirty-one S2 SQLite integration tests pass, using two or three replicas and fake
immutable stores. Coverage includes all operation families, real entity/card locks,
reversed delivery, rating versus undo, equal schedules with different operation IDs,
resolution replay, post-checkpoint history continuity, original learning days and
quota, aliases, generations/tombstones, collision/gap rollback, partial manifests
and media, mutation/deletion isolation, upload during learning, uncertain commits,
complete transaction groups, and operation/segment/byte thresholds.
First connection selects the latest complete checkpoint while newer partial
checkpoints/manifests wait; category resolution rejects names outside its two branches.
Migration checks cover 21→22→23 and 22→23 with existing learning and frozen upload state.

Commands use pinned Cargo with MSVC initialized and the known portable Python on
PATH. `pnpm rust:test:build` prepares executables independently of timed execution.
The four doctest targets were also prepared using `cargo test --locked
-p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --doc`;
they contain zero assertions. `node --test scripts/test-rust.test.mjs` passes its
real-child-process check for artifact selection and failed Cargo/list/spawn/empty
inventory propagation. Normal test execution retains the exact hard 60-second
limit and every assertion.

Controlled runs explicitly set `RUST_TEST_THREADS=4` and
`RUST_TEST_NOCAPTURE=1`; database roots use the unchanged default path.
`all-08.log` passes 329 tests and all four doctest targets within 60 seconds;
reported suite time totals 38.44 seconds. This is a controlled worker-limited pass,
not a default-worker or cold-start acceptance claim.
The runner version passes the same complete gate in `all-10.log`: 329 tests,
four zero-test doctest targets, and 35.54 seconds of reported suite time. V03's
100-card transactions measured 64.1210, 65.6561 and 74.5104 ms with observable
contention. `warmup-final.log` confirms all 42 exact artifacts were prepared; the
serial focused V03 and final native compilation also pass. No test/compile workload
ran alongside this final gate.
After the final category-choice and partial-first-connect regressions, `all-12.log`
passes 330 tests and all four doctest targets on the completed source. Reported
suite time is 35.53 seconds; the three 100-card V03 samples are 62.9418, 64.8196
and 69.0854 ms. `build-13.log` separately compiles and prepares all 42 test
executables. This final run uses the same four-worker/default-path/60-second
conditions, with no concurrent test or compilation workload.

Earlier failures remain visible: `all-01.log` exposed an old-schema fixture issue
that was corrected; default runs `all-02`–`all-04` failed V03's 100-ms assertion.
`all-05` passed V03 but timed out during S2 tests. Four-worker `all-06` timed out
entering doctests; `all-07` timed out entering translation preferences despite
passing V03 and all S2 suites. `all-09` failed its final 100-card V03 sample at
103.338 ms; the first two were 63.0941 and 72.1552 ms. The short preparation
self-check overlapped that run, so it is retained as a failed run.

Exact-base comparison at the same default database path failed V03 at 108.1536 ms
(`baseline-default-01.log`); current source passed at 87.7408, 86.6300 and
82.4980 ms (`current-default-01.log`). Shared cached statements and the joined card
identity read reduce actual storage work without changing durability or assertions.
This demonstrates baseline/load sensitivity, not a guarantee that all timing
variation has one cause. Temporary-root checks were diagnostic only.

Actual executable startup measured 1,472.8 ms then 17.1 ms for the same vocabulary
test binary. Listing all 42 prepared binaries took 3,072.2 ms then 1,018.1 ms
(`startup-02.json`). The existing prebuild now lists exact Cargo JSON artifacts
before the timed gate; this does not run or skip assertions. These measurements
do not identify antivirus or any other specific external cause.

Final native `cargo check --locked -p lexique-desktop` passes (`native-05.log`,
10.06 seconds), retaining existing desktop warnings. The first attempt encountered
the Windows Store Python alias; rerunning with portable Python corrected the
environment. Rust formatting and the preparation self-check pass. An optional
strict shared Clippy attempt stopped on existing S0 large-enum/collapsible-style
findings; its added resolution-match style finding was corrected. No strict-Clippy
clean result is claimed.
The four changed Markdown documents pass 190 tracked-link checks
(`docs-scoped-final.log`). Full `pnpm test:docs` fails on two existing TTS evidence
links to missing tracked `generate_kitten_pico_demo.py` and
`verify_pico_concurrency.py`; those unrelated files were left unchanged.

Real Drive/OAuth, desktop UI/IPC scheduling, native multi-device acceptance, and
other platforms remain #236–#238 gates. The trusted replacement callback must
retain the existing complete backup including audio while host workers are paused.
