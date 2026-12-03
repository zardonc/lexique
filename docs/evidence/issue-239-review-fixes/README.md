# Google Drive sync review corrections

Review base: `817d1d9386ff57f67e34b88e22395a435a1b7fba`.
Reviewed source: `4e23be8a20b32ffd5059c6b357e3c7d8b261d61c`.
Verified correction runtime source: `e7d01f88e175613d0e915550c36af0c83490091c`.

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
| Legacy or restored records omitted by Merge | First-connect reconciles local content and publishes a complete checkpoint before incremental batches. Deleted/restored history, quota, tombstones, memberships, pause state and scheduling settings remain represented; original review operation IDs remain stable. |
| Published history prevents a new binding after Disconnect | A new binding archives original frozen batch bytes and republishes local operations with a fresh replica sequence; old cloud objects remain unchanged. |
| Metadata-only folder reports successful bootstrap | Preview and replacement preparation remain waiting until a complete checkpoint exists. An empty local device does not bind an uninitialized folder. |
| Drive Changes cursor unused | Native discovery persists scoped inventory and cursor atomically, applies all pages and removals, and uses the adapter's full rescan after cursor expiry. |
| BYO configuration lost or resets unchanged credentials | Protected credentials retain the custom client across restart. Applying the same client leaves OAuth tokens and binding intact; changed clients require authorization. |
| Untouched checkpoint heads miss concurrent branches | Checkpoint receivers retain note, Q&A, category and card candidates across pauses and concurrent deletes. Full-history and checkpoint-only peers validate compatible branch-head ancestry and saved choices. |

## Validation

| Command | Result |
| --- | --- |
| `pnpm rust:test:build`, then `pnpm test:rust` | 358 passed; all four backend crates and doctests, unchanged hard 60-second execution limit |
| `cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --all-targets -- -D warnings` | Passed |
| `cargo fmt --all --check` | Passed |
| Native release compilation and partitioned library tests | 248 distinct tests passed before the final Q&A-base/cache adjustment, including runtime 14, Drive adapter 35 and damaged Windows DPAPI recovery; three owned child entry points ignored |
| Final native release precompilation, then `node scripts/test-rust.mjs --desktop-lib sync_runtime:: --test-threads=1` | 14 passed under the unchanged 60-second deadline |
| `pnpm lint`, `pnpm typecheck`, `pnpm build` | Passed |
| `pnpm --filter @lexique/desktop test:e2e sync-settings.spec.ts` | 8 passed in 6.8 s |
| `pnpm --filter @lexique/desktop test:e2e sync-settings.spec.ts` | 8 passed |
| `pnpm test:docs`, `git diff --check` | Passed |
| `pnpm test:native:fixtures`, `pnpm desktop:build --no-bundle`, portable packaging | Passed; 188 verified files at runtime source `e7d01f8` |
| Packaged native save/rating/restart/retry and independent B | Passed; exact records, history and sync tables retained; all three launches exited normally |

Logs are retained under [issue-239-review-fixes](../../../target/issue-239-review-fixes/reverify-backend-final.log).
Package logs and the [native receipt](../../../target/issue-238-two-device-e7d01f8/native/local-results.json)
are retained under `target/issue-238-two-device-e7d01f8/`.
Focused storage regressions cover malformed checkpoint isolation, preserved frozen
bytes and old cloud objects, exact restored card progress/history and memberships,
and checkpoint-only note/card/Q&A branch selection. Concurrent Q&A edits from
the same checkpoint retain a matching Q&A base and survive checkpoint export.
Final lint/typecheck/build and all eight sync-settings tests pass.

## Acceptance limits

The earlier authenticated provider run retains its own source identity in
[real-drive.md](../issue-238/real-drive.md). It does not establish real-provider
acceptance for these changes. The new package and steps are recorded in
[current-package.md](../issue-238/current-package.md). Cross-computer Google Drive,
full-audio, macOS execution, clean-machine and release acceptance remain open.
The package audit found no prior A/B/C access/refresh token values. External
client-value comparison was not performed because the private configuration
was unavailable; OAuth configuration was unset for the build.

## Re-verification corrections

- Unreadable BYO credentials yield visible reauthorization diagnostics while local
  startup continues. Replacing or clearing the client repairs its protected slot;
  unchanged readable clients retain credentials. Other credential slots remain intact.
- Network failures use offline status; local maintenance/storage/action failures
  remain unavailable, and persisted quarantine stays authoritative. Secondary
  timer/status/history/anomaly failures append context to the original error.
- Drive inventory periodically rescans after 24 hours, after clock rollback, and
  during explicit revalidation. Cursor expiry retains the adapter's full rescan.
- First-connect Merge is preselected and labelled recommended in all three locales.
  Native radio controls retain explicit confirmation, following Modern Web Guidance.
- External Desktop OAuth configuration was runtime-only in the `e7d01f8` acceptance
  package. Portable v6 backup and CI coverage retain the authorized preservation
  and verification requirements.
- Review-card creation and lookup reuse the existing SQLite statement cache.
  All nine file-backed Windows V03 samples meet the unchanged 100 ms lock and
  250 ms writer budgets; maximum times are 48.78 / 62.77 ms. The preceding
  macOS Intel CI retry at `7d193fb` exceeded the lock budget at 126.86 ms;
  recovery on the updated source requires new CI evidence.

## Default OAuth and disconnect verification

The review of `1085d9f` identified missing packaged default OAuth configuration
and swallowed credential-read failures during Disconnect. The native build now
accepts a private installed Desktop OAuth JSON through
`LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG`. The build wrapper uses a temporary fixed-name
alias so Google's downloaded filename does not enter Cargo metadata. Only the
Client ID and optional secret are embedded in the native binary. Runtime external
configuration and BYO remain supported; a matching BYO ID inherits the default
secret, while a different ID does not. Client values remain outside IPC,
frontend output, SQLite and tracked configuration.

Disconnect distinguishes absent credentials from unreadable or malformed
credentials, attempts local cleanup on failure, and reports read/revocation
errors. A simultaneous cleanup failure retains the original error. A valid cached
token can still be revoked after its saved slot becomes unreadable.

| Check | Result |
| --- | --- |
| Credential-read regression against the prior implementation | Reproduced incorrect successful disconnect |
| Locked release native library precompilation with supplied private build config | Passed |
| `google_drive::` native tests | 39 passed in 11.75 s; private-config check excluded by default |
| Explicit compiled-default check with runtime configuration unset | 1 passed |
| `sync_runtime::` native tests | 14 passed in 0.64 s |
| `pnpm test:build-args` | 3 passed, including alias cleanup on success/failure and redacted staging errors |
| `pnpm lint`, `pnpm typecheck`, `pnpm build` | Passed |

The reviewed `1085d9f` head has all 11 CI checks passing, including macOS Intel.
That establishes CI recovery for that head; subsequent changes require their own CI.
Portable package results are recorded in [current-package.md](../issue-238/current-package.md).

Runtime source `6a39012` passes actual configured portable execution and real
same-account Drive refresh/publication on copied synthetic A/B directories without
runtime OAuth configuration or BYO selection. Note/example/rating propagation,
zero pending/conflicts, restart preservation and idempotent rating passed; all
three processes exited normally. The actual-value audit verifies the supplied
client only in the native executable and no prior or refreshed tokens in the
package, frontend, SQLite, logs or evidence. Fresh consent-page and cross-computer
acceptance remain open; this targeted run does not replace the earlier provider
scenario matrix.
