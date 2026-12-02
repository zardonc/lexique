# Native synchronization integration evidence (#236)

Implemented on isolated `t3/google-drive-sync-runtime`, starting from local
integration `821428254a1536f25031e145e4534ae3c5e21cab` on Windows x64,
2026-12-01. The seven primary planning edits remain untouched. No PR, push,
issue closure or cleanup was performed.

## Result and contracts

The native host assembles SQLite, GoogleDriveStore and protected CredentialStore
in one serialized background worker. It coalesces manual requests, delays startup
pull, debounces outbox writes for 30 seconds, enforces upload spacing, supports
0/5/15/30 minute intervals, and retains retry timers and provider upload IDs.
Shutdown cancels network work and returns immediately; formal restore additionally
waits for the SQLite connection to close. Portable installation markers live
outside the data directory and distinguish two copies on the same machine,
including copies made before first launch. Replica rotation preserves pending
original operation provenance and all entity identities.

Restricted main-window IPC includes authorization, dataset selection and three
first-connect choices, status/history, conflict resolution using the selected
branch operation ID, media anomalies and actual repair. The read-only preview
returns both local and selected remote summaries before first-connect choice;
remote operations after the checkpoint are included. Account email is the actual
Drive `about.get fields=user(emailAddress)` result with `drive.file` unchanged.
Default OAuth configuration is read only from the user-authorized external JSON
through native `LEXIQUE_GOOGLE_OAUTH_CONFIG`. Developer client values never enter
app source, build, frontend, IPC, logs or database; tokens remain separate.
BYO client ID is volatile native input. No real credential values were used in
test fixtures or retained evidence.

The replacement callback reuses the existing complete backup collector while
MaintenanceCoordinator and speech workers are paused. Its real-audio regression
verifies backup readback and that a failed backup preserves learning and pending
operations. Schema 24 preserves original outbox rows while allowing per-replica
sequences. See [IPC/DTO/event handoff](ipc.md) and
[storage API and migration notes](../../../crates/storage/README.md).

## Validation

Complete local command logs are retained under `target/issue-236/` in this
worktree. Compilation uses pinned Cargo and MSVC, with the real Python executable
on PATH. Native runner partitions retain their hard 60-second limits.

| Check | Result | Log |
| --- | --- | --- |
| `cargo fmt --all --check` | Passed | `fmt.log` |
| `cargo check --locked --workspace` | Passed | `workspace-check-final.log` |
| Locked release native test compilation | Passed | `native-rating-build4.log` |
| Native `sync_` partition | 14 passed, including actual rating batch/empty-cycle checks | `native-ratings-final4.log` |
| Native complete backups | 22 passed | `native-delivery-backup.log` |
| Native restore excluding separately partitioned forced-exit tests | 18 passed, 1 existing ignored | `native-delivery-restore.log` |
| Native Google OAuth/Drive tests | 33 passed | `native-drive.log` |
| Supported large CSV native baseline | Failed, existing outbox/protocol regression | `native-baseline-csv.log` |
| Prepared full backend gate | 337 passed, four zero-test doctest targets | `backend-full-final.log` |
| Documentation tracked-link check | Failed only the two known TTS links | `docs-final.log` |

Final backend precompilation prepared exactly 42 executables with `--list`.
The controlled runner used `RUST_TEST_THREADS=4`, `RUST_TEST_NOCAPTURE=1` and
default database paths, retaining the hard 60-second limit. Reported suite times
totaled 40.14 seconds; V03 100-card transaction samples were 74.67/70.60/70.50 ms.
The first gate failed because shared legacy fixture teardown omitted schema-24
tables. Both teardown fixtures were updated without weakening their assertions,
and the final full gate passed.

Replacement binding loss was reproduced by a focused failing SQLite regression;
the fix preserves installation/folder binding, reserved upload IDs and native
cycle/anomaly history before any subsequent network await. The four affected
storage partitions passed 46 tests before the additional category-preview check;
the final full gate includes that check.

TDD evidence includes replica rotation/provenance, startup pull without upload,
metadata-only new root, clone receiver convergence, preview without remote writes,
strict IPC parsing, debounce/manual coalescing, immediate shutdown cancellation,
and two actual SQLite copies before first launch. Initial failures and subsequent
passing logs are retained. Backup test setup corrections (database creation and
protocol checkpoint ID format, and published-batch counter semantics) are recorded
separately from implementation failures. The final native rating test checks
three actual SQLite ratings produce zero immediate requests, one committed batch
containing all three records after debounce, and no upload on the next empty cycle.

The large CSV baseline failure is
`note_import::tests::valid_saved_csv_exports_larger_than_32_mib_preview_and_reimport_exactly`
at `note_import_tests.rs:172`: `Sync input exceeds 1 MiB JSON line`. The existing
supported fixture and protocol limits were preserved. The integration parent owns
that regression. Strict Clippy has seven reported S0 baseline findings and was
not rerun for this ticket. Full docs have two known missing TTS script targets.

## Limits

Real Google authorization/writes, two-device convergence, native WebView UI,
macOS execution, clean-machine installation and release acceptance are unrun;
#237/#238 own those checks. The frontend was unchanged. Formal restore's separately
partitioned forced-exit suites and full desktop suite were not rerun; relevant
backup/restore partitions passed, and the known CSV failure is recorded explicitly.
