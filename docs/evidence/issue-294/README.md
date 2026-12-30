# #294 final integration validation

Available local validation is recorded separately from actual acceptance. #287 and #294
remain **OPEN**. Real Google/Microsoft accounts and a dedicated authorized cloud dataset,
hosted HTTPS, Windows GUI convergence and physical mobile Safari/PWA/audible playback
were not supplied or observed. Docker and Node 24 were absent; HTTP tests ran on Node
26.13.1. There is no release or full-platform claim.

## Source and evidence identity

The serialized Windows x64 native cohort tested integration commit
`bdbc148ce773fdd65387c59c0d726ac6e3df39da`, tree
`78c7384209acf8ba1cbb27502487d39c49f76fce`. Cargo 1.99.1 was resolved using `rustup
which cargo`, placed first on PATH, and run with initialized MSVC and managed Python
3.12 resolved through uv. Its private cache is `target/rust-final`.

Full logs, recipes, compiler output, source metadata and pre/post execution hashes remain
in this validation worktree's ignored `target/issue-294`. Shared parent receipts are
`C:/Users/inthe/.t3/scratch/lexique-spec-276/issue-294.md` and `final-validation.md`.
The final tracked commit adds fixtures and documentation; it must not be described as a
previously tested entire commit. Native results apply to the stated source boundaries.
Changes integrated later require the newly affected checks.

The #293 merger found six shared/storage binaries rebuilt after earlier passing logs.
Those historical results do not prove the executed bytes. This cohort captures executable
paths, hashes and timestamps immediately before and after every actual execution; retained
compiler and run logs establish the connection. Later builds do not replace those receipts.

## Completed local checks

| Check | Result / evidence under `target/issue-294` |
| --- | --- |
| `pnpm rust:test:build` then full `pnpm test:rust` | PASS, 479 tests, no ignored; `native-results.json`, `backend-before.json`, `backend-after.json` |
| Nine documented desktop release groups | PASS: 387/7/23/19/1/1/1/1/18 tests; ten ignored total; `native-group-*-{before,after}.json` and matching logs |
| Speech cache | PASS, 11 tests, one ignored; `speech-cache.log` and pre/post hashes |
| Rust formatting, locked workspace check | PASS; `rust-format.log`, `workspace-check.log` |
| Required four-crate strict all-target Clippy | PASS; `boundary-clippy.log` |
| Extra workspace-wide strict Clippy | FAIL on baseline desktop warnings, diagnostic only; `workspace-clippy.log` |
| Frontend lint/typecheck/build | PASS; `frontend-final-results.json` and `*-final.log` |
| Full desktop E2E | FAIL, 948 passed / 11 OCR/MDX failures; `desktop-full.log` and `desktop-full/` |
| Same-source focused OCR/pipeline/MDX after resource preparation | PASS, all 27; `desktop-ocr-stable.log`; original full-suite failure remains |
| Full Web IndexedDB/WASM suite | FAIL: 122 passed / 2 failed / 5 production-only skipped; `web-final.log`; mixed-artifact boundary retained |
| Exact-artifact foreground throttling | FAIL: expected one changes GET, observed two before sixty seconds; `foreground-exact.log`, pre/post hashes and trace |
| Emitted production checks | PASS, all 6: byte identity, durable rating/undo, OneDrive CSP, offline PWA, waiting-worker protection and controlled speech; `production-exact.log` |
| Final exact-artifact retirement/recovery and GC group | FAIL: 11 passed / 1 failed; all eight existing GC checks and three rejoin scenarios pass; `acceptance-exact.log` |
| BFF lint/typecheck/build and HTTP | PASS; 64 HTTP tests on installed Node 26; `independent-results.json`, `bff-http.log`, `production-final.log` |
| Scheduling conformance | PASS, 74 fixed + 4,096 calibration vectors; `scheduling.log` |
| Learning and backup conformance / actual WASM ABI | PASS, 133 learning/scheduling parity cases + 22 backup cases and schema 25; `learning.log`, `learning-backups.log`, `wasm-abi.log` |
| Native fixture tooling | Initial Python Store alias failure; managed-Python rerun PASS, 3 tests; `native-fixtures-python.log` |
| Workers dry-run | PASS; `worker-dry-run.log`; no hosted deployment |
| Current native application and Lite package | BUILD PASS, 188 verified files; `native-build.log`, `portable-final.log`; GUI unrun |

All native execution caps remain the unchanged hard 60 seconds; compilation is separate.
No workload, V03 budget, every-attempt assertion or runner was weakened. Passing split
scopes do not replace a failed full suite. The exact bdbc CI run also has macOS membership,
Windows ARM timing and Windows portable timeout failures recorded by the parent in
`ci-final-295.json`; separate implementation/revalidation is required.

The desktop full run logged an OCR resource `EBUSY` at teardown after all test entries.
Resource preparation overlapped that run. The same-source focused suite passed once
preparation settled; the specific EBUSY error is not proven to cause the prior failures.

The full Web run failed foreground throttling and schema-change draft retention. The
foreground case reproduces with the restored exact compiled WASM. For schema changes,
`runtime.ts` routes the version-change message to `block`; `main.tsx` replaces the mounted
learning application with device isolation UI, removing the dirty editor. The focused
test shows the Reload alert, then times out at `failures.spec.ts:45` waiting for Save.
The parent confirmed this draft-retention regression against the earlier #280 receipt;
runtime fixes are outside this validation task. Neither failure was suppressed.

The final exact-artifact Google/Merge scenario timed out at
`final-acceptance-fixture.ts:80` → `helpers.ts:12` while creating the first next-checkpoint
word. The trace records filling `deuxième`, then a blank headword and disabled Create
button. Its exact WASM identity passed before the failure. The other three scenarios and
all eight GC checks passed; earlier four-scenario passes remain separate evidence. The
cause of this intermittent UI failure is unresolved, and no automatic rerun or assertion
change was used to turn it into a pass. The parent has the log, screenshots and trace.

## Browser and native recovery boundary

New `final-acceptance.spec.ts` scenarios cover Google Drive and OneDrive, each with
protected Merge and ReplaceLocal. Actual browser IndexedDB/shared WASM and the current
native SQLite executable run against simulated provider HTTP. C edits offline, B retires
C, C returns isolated without publication, downloads a complete saved backup and rejoins
under a new identity/current epoch. Missing acknowledgments block deletion; all active
replicas durably acknowledge before cleanup, and unmanaged objects survive.

A fresh browser replica recovers a deliberately corrupted latest checkpoint using the
previous checkpoint and retained chain. Tests compare every protocol wire record and
frontier, including stable identities, dual cards, grammar, rating/undo and retained quota.
The native executable then previews/stages/switches the recovered snapshot through actual
SQLite, exports a desktop Stored ZIP and restores it into the browser with complete payload
comparison. Tombstones are compared as an identity set; rating/undo history stays ordered.

Existing GC tests separately cover interrupted/lost-response cleanup, reopen, missing
proof/acknowledgments and unresolved branches. Remote stores are simulated; these tests
cannot establish actual provider deletion or provider-specific recovery.

Each scenario retains objects/proofs, complete expected/recovered snapshots, request counts,
elapsed times and data scale in `acceptance.json`, plus `native-exchange.log` and
`native-executable.json`. Observed object count alone is never used as recovery proof.
There are no new performance thresholds.

Successful final scenarios contain 4–5 vocabulary records, three cards, one grammar
record, two current ratings and retained quota history. Per-stage object/byte/request/time
measurements and full expected/recovered payloads are retained alongside the executed
native and browser hashes. This small synthetic scale does not establish large-dataset
or actual-provider performance/recovery acceptance.

## Artifact and remaining acceptance limits

The native exchange executable is
`target/rust-final/release/deps/lexique_desktop_lib-e9cc854d1b4a268a.exe`, 47,009,280 bytes,
SHA-256 `5139a2d1ae8ec226f7069c8f1adaf14c573f6216115dd10c217e57b1cf30509f`.
Before/after hashes surround each native exchange.

The separately compiled WASM is 4,914,326 raw bytes / 1,030,794 gzip bytes (Node default
gzip), SHA-256 `ff550c5ab9906b8232f2382d8720fae677fff344e93f4f684fbe393ed41152ac`.
The stated 350 KiB design goal remains unmet. Browser and emitted-byte evidence must
match the actual artifact used for that run. Wrangler's dry-run invoked its custom build
and rewrote the dev-imported WASM during the first full Web run; this mixed-artifact run
is retained and cannot substitute for the final exact-byte production checks.
The production identity fixture first rejected those mismatched bytes, then passed after
restoring the owning compiled artifact. `production-exact/**/wasm-identity.json` proves
compiled, served and browser-fetched/executed bytes match, with schema 25. Exact artifact
manifests surround the final production and acceptance runs; no later rebuild substitutes
for the recorded executions.

The Lite ZIP is 60,554,065 bytes, SHA-256
`632e6fd32ac6110184fe65d2977480eaa155844ef54905e27e0478868c4d83f1`.
It contains no task learning data and was not run as a native GUI acceptance package.

Production speech tests use controlled start/error events. They establish persistence and
eligibility behavior on the emitted bundle, not audible output or mobile playback.
Follow [deployment](../../google-web-self-deployment.md),
[OneDrive configuration](../../onedrive-web-deployment.md) and
[retirement/recovery](../../cloud-retirement-and-recovery.md) for actual acceptance.
