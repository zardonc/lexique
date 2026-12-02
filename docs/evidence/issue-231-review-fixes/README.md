# Google Drive v1 review fixes

Date: 2026-12-02. Review base and local integration: `22c942469dfa1a96335553e286442412abcf5f51`.
The exact tested source commit and final check results are recorded in [verification.json](verification.json).
This addresses the original six findings. A focused re-review found an additional shared-rating undo boundary; its reproduction and follow-up fix are recorded in [quota-undo.md](quota-undo.md). Real-provider acceptance remains pending.

## Standards findings

| Finding | Resulting behavior | Regression boundary |
| --- | --- | --- |
| S1 P1: pending requests target reused IDs after cloud replacement | Reconcile rating, undo and batch requests against the original library, retaining their keys through failure. Verify checkpoint plus incrementals in isolation before complete backup and installation. Allocate cloud IDs beyond old persistent watermarks and preserve deletion receipts. Clear pending requests and batch state only after successful replacement. No remote I/O follows installation. | Real SQLite replacement, reused IDs for different words, unavailable incremental download, failed backup, old rating/batch retries and database reopen; injected renderer success, uncertain rating/batch, backup failure and Escape/close protection. |
| S2 P1: complete backup loses committed alternatives and inactive history | Logical snapshot v6 preserves open and resolved conflict alternatives with resolution state, selected and unselected rating/undo history, stable identity mappings, aliases, tombstones and retained quota. Preserve the selected schedule and conflict lock through ordinary archive validation, isolated preview and startup restore. | Exact portable payload comparison; strict nested values and undo references; checkpoint-imported inactive rating absent from legacy tables; real `.lexique-backup` export, preview, normal preparation and startup installation. |

Focused tests: [sync_remote.rs](../../../crates/storage/tests/sync_remote.rs),
[sync-replacement.spec.ts](../../../apps/desktop/e2e/sync-replacement.spec.ts),
[sync_engine.rs](../../../crates/storage/tests/sync_engine.rs),
[snapshot_admission.rs](../../../crates/storage/tests/snapshot_admission.rs), and
[restore_tests.rs](../../../apps/desktop/src-tauri/src/restore_tests.rs).

## Specification findings

| Finding | Resulting behavior | Regression boundary |
| --- | --- | --- |
| P1 #1: offline grammar deletion/rating order changes retained quota | Derive the same retained usage and saved deletion conflict whether rating or deletion arrives first. Keep deleted cards absent, history inactive and remote application out of the outbox. A late undo releases its rating's retained quota. Explicit deletion resolution and complete restore preserve quota. | Three SQLite replicas, both delivery orders, duplicate replay, equal conflict content, explicit resolution, restored tombstone/history/usage and offline undo. |
| P1 #2: remote membership bypasses saved draft revisions | Effective remote add/remove and category deletion advance affected note revisions, so existing saved-draft conflict handling preserves the user's input. No-op edges and replay do not advance revision; independent edges still merge. | Vocabulary and grammar, bulk classification, add/remove, stale full-category drafts, independent and concurrent duplicate additions. |
| P2 #3: independent dataset choice reuses selected existing folder | Renderer sends no old selection for `new_dataset`; native connection creates a fresh root even if a caller supplies an existing folder. Reuse only the root just created by discovery. | Injected renderer request plus actual mocked HTTP root-creation/discovery contracts. |
| P2 #4: empty device enters the nonempty three-choice flow | A single discovered dataset with an actually empty local library verifies preview and initializes from complete checkpoint plus incrementals without uploading. Publish syncing during automatic initialization; multiple roots retain selection. Empty selected previews initialize directly; incomplete or quarantined data cannot initialize. | Native SQLite/runtime with in-memory remote, exact incremental text, no upload, nonempty/deleted-history guard, missing/corrupt checkpoint; injected renderer automatic connection and existing selector/incomplete flows. |

Focused tests: [sync_engine.rs](../../../crates/storage/tests/sync_engine.rs),
[runtime tests](../../../apps/desktop/src-tauri/src/sync_runtime/tests.rs),
[Drive adapter tests](../../../apps/desktop/src-tauri/src/google_drive/tests.rs), and
[sync-settings.spec.ts](../../../apps/desktop/e2e/sync-settings.spec.ts).

## Backup and API contracts

The physical schema remains 24. Portable snapshots now write v6; strict storage readers and native archive manifests accept v1–v6. Legacy fixtures omit `sync_learning` and exercise their original versions. New v6 identity coverage, duplicate/reference checks, content validators and saved undo targets are required before staging/import. Local review operation IDs retain the existing review API's accepted domain.

`sync_learning` contains committed learning only: identity mappings, saved rating/undo records, conflict alternatives and resolution markers, aliases, tombstones and retained usage. It excludes OAuth configuration, credentials, account metadata, provider bindings, outbox, upload batches and remote frontiers. Restore creates a fresh disconnected replica and retains selected schedule values exactly. The archive preview exposes saved-alternative and retained-history counts; older count payloads default these two counts to zero.

Sync preview adds `local_empty`, defaulting to false for older renderer fixtures. Native emptiness includes committed records, categories, cards, history, retained usage, tombstones, deleted operations, batches and pending outbox. `new_dataset` ignores an old folder selection at both boundaries.

Older readers reject v6. Rollback requires a compatible pre-upgrade backup and a separate old-version data directory while preserving the current database and v6 backups. Removing the new collection or relabeling a v6 file as v5 loses committed learning and is unsupported. The complete pre-cloud-replacement backup uses the same v6 contract.

## Verification and reproduction logs

Commands, counts and final results are in [verification.json](verification.json). Full raw logs remain under the ignored `target/` directory of the implementing worktree. Focused original red logs:

| Finding | Log |
| --- | --- |
| S1 | `review-fixes-replacement-red.log`, `review-fixes-replacement-download-red.log` |
| S2 | `review-fixes-backup-red.log`, `review-fixes-resolved-conflict-red.log`, `review-fixes-v6-validation-red.log`, `review-fixes-resolution-marker-red.log` |
| Spec #1 | `review-fixes-quota-red.log`, `review-fixes-deletion-conflict-red.log`, `review-fixes-deletion-undo-red.log` |
| Spec #2 | `review-fixes-membership-red.log` |
| Spec #3 | `review-fixes-new-dataset-red.log` |
| Spec #4 | `review-fixes-empty-red.log` |

Final backend preparation includes all 42 executable `--list` warmups. Backend execution keeps four workers, the default database path, explicit `RUST_TEST_NOCAPTURE=1` and the unchanged hard 60-second runner. Native library checks use the existing hard-60-second partitions after separate release precompilation. A native focused attempt entered compilation and hit the existing timeout; `review-fixes-bootstrap-native.log` retains that failed attempt. Final precompiled native results are recorded separately. Legacy fixture/version failures were corrected without dropping retained-learning comparisons or weakening timeouts. CSV preservation compares all retained learning while allowing the expected new identity and updated note head; the schema-21 fixture compares all prior learning plus regenerated rating payloads and stable v6 reopen.

A prior backend run exceeded V03's 100 ms transaction limit (107.5632 ms); the unchanged isolated check passed at 69.1327–73.7506 ms. A later run passed V03 but hit the runner's hard 60-second limit. Their causes remain unconfirmed; the raw logs are `review-fixes-backend-v03-failure.log`, `review-fixes-v03-focused.log` and `review-fixes-backend-hard60-failure.log`. Passing final runs establish recovery without changing either limit. Other retained fixture failures are listed in `verification.json`; the first grammar-import failure log was overwritten, so its original raw output is unavailable.

## Acceptance and artifact limits

No actual OAuth, protected-token access or Google Drive operations were performed. The previous automatic approval rejection remains the real-provider gate; fresh user approval is still pending. All six real Drive scenarios, hearing-card/full-audio acceptance, other platforms, clean-machine and release acceptance remain unrun. Browser fixtures and native isolated tests do not establish these claims; the PR remains draft and issues remain open.

The Windows ZIP built from `6b8316a89ac628791486d1c83bda6b3dd46ee2c5` is stale for these fixes. A new portable build and new acceptance evidence are required; that ZIP must not be used as evidence for this source commit. This task produced source/tests/documentation, without push, PR changes, issue closure or worktree cleanup.

The latest local integration was merged before delivery. The primary checkout's seven planning edits were read only and never staged or changed by this task.
