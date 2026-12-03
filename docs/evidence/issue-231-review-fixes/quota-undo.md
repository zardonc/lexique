# Shared-rating deletion and undo quota

Date: 2026-12-02. Base: `26f3b7b3024602fc4d46aa9f9e1d642afc23390e`.
Tested source: `a01a5451e94987f8142f7590a5b8493f4af9c2b3`.

Before: B's rating was already shared when A deleted the grammar note and B undid its rating offline. Receiving deletion after undo imported stale retained usage, so the replicas disagreed on consumed quota. The new public SQLite sync regression failed in 0.18 seconds on the base. After: the existing shared usage writer skips usage whose rating has a selected active undo. Four replicas receiving the same deletion and undo in both orders retain no consumed slot; duplicate delivery cannot change this or resurrect the note. Receiving operations creates no local outbox entries on the observing replicas. The same regression passed in 0.35 seconds after the fix.

The shared writer is also used by checkpoint reconciliation and complete restore. Inactive, unselected undo branches do not suppress retained usage. No schema, wire format, scheduling algorithm or credentials changed.

## Verification

Raw logs are retained under `target/issue-231-quota-undo/` in the integration checkout. Existing compiled artifacts were reused through `CARGO_TARGET_DIR` pointing to the previous fix worktree; source files, prior logs and packages there were not edited.

| Command | Result | Log |
| --- | --- | --- |
| Focused precompiled shared-rating deletion/undo regression | Red on base; green after fix | `red.log`, `green.log` |
| `pnpm rust:test:build` | Passed; all 42 executables compiled and listed | `backend-build-python.log` |
| `node scripts/test-rust.mjs --warmup` | Passed immediately before execution | `immediate-warmup.log` |
| `pnpm test:rust` | 346 passed, 45.2549682 seconds, four workers, default DB path, `RUST_TEST_NOCAPTURE=1`, unchanged hard 60 seconds | `backend.log`, `backend-result.json` |
| `cargo fmt --all --check` | Passed | `fmt.log` |
| `cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary --all-targets -- -D warnings` | Passed | `clippy.log` |
| `cargo check --locked --workspace` | Passed; existing native warnings retained | `workspace.log` |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` | Passed separately from execution | `native-build.log` |
| `node scripts/test-rust.mjs --desktop-lib complete_backup_restores_checkpoint_ --test-threads=1` | One actual archive/preview/startup restore test passed; unchanged hard 60 seconds | `native-backup.log` |
| `node --test scripts/test-rust.test.mjs` | Existing preparation self-check passed, including exact artifact selection and failure propagation | `preparation-self-check.log` |

The first full preparation stopped with Python exit 9009 before tests because PATH resolved the Windows Store alias. `backend-build.log` retains that failure. Retrying with the installed portable Python completed preparation without source or limit changes. Final V03 100-card transaction samples were 83.6744, 75.5346 and 70.2371 ms; earlier timing failures remain unexplained and retained in the prior verification record.

Both CI backend preparation steps previously built three packages while timed execution included four. They now call the existing exact four-package `--warmup` entry point; this compiles and lists tests without executing assertions. CI's native single-thread setting and all hard limits remain unchanged. New remote CI results are pending; the prior draft PR head had failing backend/native checks.

## Acceptance limits

No real OAuth/Drive, tokens or cloud mutations. The previous automatic approval rejection remains pending fresh user authorization. Full audio, other-platform, clean-machine and release acceptance remain unrun. No frontend changes; the prior 556 full and 97 final-source browser checks and 241 native checks retain their original source attribution. The old portable ZIP is stale and must be rebuilt before acceptance. v6 backups still require a compatible reader. The PR remains draft and issues remain open.
