# #238 Windows x64 acceptance preparation

The supported large CSV import now commits its complete learning data and typed
outbox operation. Wire publication still rejects oversized JSON lines and leaves
local data and pending provenance intact. Strict CI Clippy and the two broken
historical TTS evidence references are corrected.

**Real Google Drive acceptance is incomplete.** OAuth start was blocked by
automatic approval review, so no token was obtained and no test cloud files were
created, modified or deleted. #238 remains open.

## Source and fixed artifact

The artifact below retains its original source attribution. The rebuilt package
including the review and shared-rating fixes is recorded in [current-package.md](current-package.md);
its local save/rating/restart acceptance passed, while packaged v6 restore and real Drive acceptance remain pending.

Base: `a8c02bc0f270b84fea61f95777ec8fae49f034f2`.
Runtime source/build: `6b8316a89ac628791486d1c83bda6b3dd46ee2c5`.
The latest local integration branch was merged before that commit.

- [Fixed portable ZIP](../../../target/issue-238/package/Lexique-0.1.0-windows-x64-portable.zip):
  53,096,966 bytes; SHA-256
  `25e29adbb1ae43c1bb83a3d67fd8f6bf2609545b09ed7823af6c3d6a7476ae8d`.
  Packager verified 188 files, 288,621,023 installed bytes.
- [Build log](../../../target/issue-238/portable-build.log) and
  [verification receipt](verification.json) and [parent handoff](handoff.md).
- Independent retained portable directories: [A](../../../target/issue-238/devices/A/),
  [B](../../../target/issue-238/devices/B/) and copied [C](../../../target/issue-238/devices/C/).
  All contain only this task's synthetic learning. A and C retain pending operations.

This package includes the text resources and no speech runtime/model. Native
listening-card and complete audio-backup replacement acceptance still require an
admitted nonprivate speech bundle. Existing native backup tests are separate evidence.

## Verification

| Check | Result | Retained proof |
| --- | --- | --- |
| Original native >32-MiB CSV regression | Reproduced the 1-MiB outbox failure in 0.17 s; original assertions pass in the final native suite | [Failure](../../../target/issue-238/large-import-red-direct.err), [native suite](../../../target/issue-238/native-full.log) |
| New oversized local import regression | Red 0.25 s; green 0.48 s; restart/rebind/rotation preserve data and pending operation; freeze rejects oversized publication | [Red](../../../target/issue-238/outbox-red.log), [green](../../../target/issue-238/outbox-green.log), [test](../../../crates/storage/tests/sync_recovery.rs) |
| Frontend lint/typecheck/build | Passed | [Lint](../../../target/issue-238/frontend-lint.log), [typecheck](../../../target/issue-238/frontend-typecheck.log), [build](../../../target/issue-238/frontend-build.log) |
| Browser UI | Focused bootstrap 5 passed; integrated suite 551 passed, 2 workers, 5.6 min | [Bootstrap](../../../target/issue-238/browser-bootstrap.log), [full](../../../target/issue-238/browser-full.log) |
| Strict CI Clippy | Passed; no lint suppression | [Final](../../../target/issue-238/clippy-green.log) |
| Rust format / locked workspace compilation | Passed | [Format](../../../target/issue-238/fmt.log), [workspace](../../../target/issue-238/workspace-check.log) |
| Backend | 338 passed; 42 exact executables warmed and doctests compiled separately; 4 workers, default DB paths, NOCAPTURE, unchanged hard 60 s | [Preparation](../../../target/issue-238/backend-precompile.log), [doctests](../../../target/issue-238/doctest-precompile.log), [execution](../../../target/issue-238/backend-full.log) |
| Native desktop library | 237 passed, 3 intended helper entries ignored; all 240 entries selected once across 9 sequential partitions, one worker and hard 60 s per partition | [Native execution](../../../target/issue-238/native-full.log) |
| Document links | Passed after historical-link correction; final receipt/index check recorded in handoff | [Link check](../../../target/issue-238/docs-fixed-links.log) |

The early native runner attempt spent its execution budget rebuilding and timed
out before assertions; [its log](../../../target/issue-238/large-import-red.log)
is retained separately. The subsequent precompiled reproduction and full native
partitions establish their stated results. Compiler warnings in the desktop crate
remain visible in logs; the strict CI package selection passed.

## Actual native preauthorization checks

The packaged executable ran in WebView2 against real SQLite. A's native UI queried
`école`, saved a synthetic note and bilingual example with sense 0, and displayed
one pending operation. The core dictionary reference and frozen digest are retained.

- [Startup screenshot](../../../target/issue-238/native-a-startup.png),
  [saved-record screenshot](../../../target/issue-238/native-a-saved.png),
  [baseline](../../../target/issue-238/native-a-before-kill.json).
- Forced termination verified the exact owned A process path first. Restart kept
  the full record, source, digest, example/sense and original replica. B initialized
  with an empty independent library. [Restart/clone readback](../../../target/issue-238/native-restart-clone.json).
- Copying stopped A to C triggered actual same-machine replica rotation. C retained
  A's original pending replica/sequence/op/group and committed a new sequence-one
  operation under its new replica. [Rotation screenshot](../../../target/issue-238/native-c-replica-rotation.png),
  [new native write](../../../target/issue-238/native-c-new-write.json),
  [SQL provenance readback](../../../target/issue-238/native-readback-audit.json).
- Normal close measured from native IPC request to WebView close: A 62 ms, B 56 ms,
  C 51 ms, with no network request in flight. All owned native processes then exited.
  [Close measurements](../../../target/issue-238/native-close.json).
- Exact external client ID/secret values were checked in memory against 4,058 tracked,
  renderer and evidence files plus all 188 ZIP entries, totaling 1,021,184,770 bytes;
  zero matches. Values were neither printed nor persisted. No actual token was
  issued, so token-value audit is unrun. [Audit](../../../target/issue-238/audit.log),
  [assert-based audit/readback tool](../../../target/issue-238/audit_acceptance.py).

These checks do not establish authenticated offline/resume or Drive convergence.

## Six real-provider scenarios

| Scenario | Status / remaining proof |
| --- | --- |
| A OAuth/default root/checkpoint; B discovery/initialization | Blocked at OAuth start; no real provider cycle |
| A/B offline vocabulary/examples/grammar/categories/membership, three card types rating/undo, settings, conflicts/history/quotas/deletion-late-events | Unrun against real Drive |
| Confirm offline writes, force-kill/restart, automatic upload resume | Local preauthorization durability passed; authenticated offline rating/resume unrun |
| Copy A to C, replica rotation and sequence collisions | Native rotation, original pending provenance and new sequence 1 passed; cloud publication/convergence unrun |
| Damage/delete only own test cloud files; quarantine, retained local/outbox and explicit repair | Unrun; zero cloud files modified/deleted |
| Nonblocking shutdown and actual credential audit | Local close and exact client-value audit passed; network-in-flight exit and actual-token audit unrun |

First-connect merge, new independent dataset, preview and complete audio-backed
replacement remain native/real-provider acceptance work. Request counts, transferred
bytes and provider timing are unmeasured; browser fixture results do not replace them.

## Resume the real-provider run

Use the [#237 handoff](../issue-237/handoff.md), [native IPC contract](../issue-236/ipc.md),
[protocol](../../../crates/sync/README.md) and [storage APIs](../../../crates/storage/README.md).
Retain A/B/C and their pending data; use this fixed package identity throughout.

1. Obtain trusted approval for Lexique to request `drive.file` access to the selected
   test Google account. Automatic approval review rejected the native Connect action
   because parent-agent summaries and authorization retrieved from another thread
   were not accepted as trusted user approval in this child context. It was not run.
2. In PowerShell 7, inject only the external configuration path at native runtime:

   ```powershell
   $env:LEXIQUE_GOOGLE_OAUTH_CONFIG = '<external Desktop OAuth JSON path>'
   Start-Process -FilePath (Resolve-Path 'target/issue-238/devices/A/Lexique.exe')
   ```

   Open Settings → Connect Google Drive. The user must complete account login/consent
   in the system browser and return to Lexique for the native loopback callback.
   Computer Use/browser takeover was unavailable: its native pipe returned os error 2
   after the prescribed retry/reset. Native WebView2 CDP checks worked independently.
3. Verify actual account email, root and initial checkpoint, then launch B with the
   same external client/account. Preserve any pre-existing Drive datasets; choose a
   newly dedicated test dataset whenever needed. Run the six scenarios and retain
   actual manifests, database readback, screenshots, byte/request counts and timings.
4. Supply admitted nonprivate speech resources before listening-card/full-audio
   replacement checks. Confirm the preview and retained complete backup before
   replacement. Never modify/delete a cloud object outside the newly created test set.
5. Rerun `pnpm test:docs` after recording actual results. Keep #238 open until every
   real-provider scenario has passed and parent independent review is complete.

## Boundaries

macOS native execution, Google production OAuth review, v1.1 GC/retirement,
OneDrive, M6 browser persistence/sync, clean-machine and release acceptance are
unrun. Parent independent review and delivery remain outstanding. No push, PR,
issue closure, primary planning edit or worktree cleanup was performed here.
