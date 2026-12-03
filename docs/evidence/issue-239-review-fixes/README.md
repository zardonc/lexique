# Google Drive sync review corrections

Review base: `817d1d9386ff57f67e34b88e22395a435a1b7fba`.
Reviewed source: `4e23be8a20b32ffd5059c6b357e3c7d8b261d61c`.

## Standards

| Finding | Resulting behavior |
| --- | --- |
| Invalid checkpoint conflict branches and content | Protocol rejects empty identifiers, empty branches and mismatched entity kinds. Checkpoint staging reuses portable-backup content validators; invalid branches return an error before conflict construction. |
| Quarantine overwritten by offline status | Native failures retain typed storage/protocol quarantine and preserve the original error; action and worker status use the persisted quarantine. |
| Native writes outside maintenance admission | Account, binding, disconnect and post-cycle metadata writes remain inside accepted operations, including callbacks using additional connections. |
| Readers closed during cloud download | Replacement prepares checkpoint and incrementals in isolation, then acquires maintenance for the complete backup and installation. Folder binding changes after successful connection. |
| Stale storage/architecture contracts | Documentation reflects schema 24, portable v6, sync module boundaries, protected BYO persistence and separate provider/package evidence. |
| Incomplete strict backend CI | CI Clippy covers all four backend crates. The recovery fixture uses a monotonic suffix for parallel temporary paths. |

## Spec

| Finding | Resulting behavior |
| --- | --- |
| Legacy or restored records omitted by Merge | First-connect queues missing note/category/card operations, membership, pause state and retained rating/undo history in the reconciliation transaction. Original review operation IDs remain stable. |
| Published history prevents a new binding after Disconnect | A new binding archives original frozen batch bytes and republishes local operations with a fresh replica sequence; old cloud objects remain unchanged. |
| Metadata-only folder reports successful bootstrap | Preview and replacement preparation remain waiting until a complete checkpoint exists. An empty local device does not bind an uninitialized folder. |
| Drive Changes cursor unused | Native discovery persists scoped inventory and cursor atomically, applies all pages and removals, and uses the adapter's full rescan after cursor expiry. |
| BYO configuration lost or resets unchanged credentials | Protected credentials retain the custom client across restart. Applying the same client leaves OAuth tokens and binding intact; changed clients require authorization. |
| Untouched checkpoint heads miss concurrent branches | Note and card regressions cover a checkpoint-only receiver without a new local operation. Conflict detection retains the checkpoint candidate, incoming candidate and selected rating history. |

## Validation

| Command | Result |
| --- | --- |
| `pnpm rust:test:build`, then `pnpm test:rust` | 353 passed; all four backend crates and doctests, unchanged hard 60-second execution limit |
| `cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --all-targets -- -D warnings` | Passed |
| `cargo fmt --all --check` | Passed |
| Native release compilation and focused library tests | Runtime 12, Drive adapter 35, protected credentials 4, credential slots 1 and maintenance 1 passed |
| `pnpm lint`, `pnpm typecheck`, `pnpm build` | Passed |
| `pnpm --filter @lexique/desktop test:e2e sync-settings.spec.ts` | 8 passed |
| `pnpm test:docs`, `git diff --check` | Passed |
| `pnpm test:native:fixtures`, `pnpm desktop:build --no-bundle`, portable packaging | Passed; 188 verified files at source `6690bde` |
| Packaged native save/rating/restart/retry and independent B | Passed; exact records, history and sync tables retained; all three launches exited normally |

Logs are retained under [issue-239-review-fixes](../../../target/issue-239-review-fixes/backend.log).
Focused storage regressions cover malformed checkpoint isolation, preserved frozen
bytes and old cloud objects, exact restored card progress/history and memberships,
and checkpoint-only note/card branch selection.

## Acceptance limits

The earlier authenticated provider run retains its own source identity in
[real-drive.md](../issue-238/real-drive.md). It does not establish real-provider
acceptance for these changes. The new package and steps are recorded in
[current-package.md](../issue-238/current-package.md). Cross-computer Google Drive,
full-audio, macOS execution, clean-machine and release acceptance remain open.
The package audit found no prior A/B/C access/refresh token values. External
client-value comparison was not performed because the private configuration
was unavailable; OAuth configuration was unset for the build.
