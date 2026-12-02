# Desktop synchronization UI (#237)

The Google Drive settings panel, first-connect dataset preview, compact sidebar
status and conflict comparison use the native #236 contract. Default OAuth
configuration stays native-only through `LEXIQUE_GOOGLE_OAUTH_CONFIG`; the UI
accepts an explicit BYO client ID, clears it after applying, and does not persist
it in renderer storage. No real account authorization was performed.

Implemented on Windows x64 from local `feat/google-drive-sync-v1`
`31ac3622bd688c37ae4afc0a25d57fd02aedaffa`. The primary checkout's seven planning
edits are preserved. Dependencies, native code, schema and protocol limits are
unchanged.

## Behavior

- Strict Zod validation covers all command responses, status events, requests,
  conflict values and saved rating/undo history. Unknown fields, malformed
  counters, ambiguous resolutions and incorrect response kinds fail visibly.
  Browser preview reports synchronization unavailable.
- Settings display native account email, folder, dataset prefix, last sync and
  pending count, with 0/5/15/30 minute scheduling, manual sync, authorization
  cancellation, disconnect, volatile BYO input and replica/auth notices.
- First connection previews actual local and selected remote vocabulary,
  grammar, category and update summaries. Merge, native-backup replacement and
  an independent dataset require explicit selection. Incomplete or quarantined
  remote data blocks merge/replacement. Media recovery lists affected objects
  and offers explicit recheck or a local-summary-confirmed new dataset.
- Conflict comparison supports vocabulary, examples and their provenance,
  grammar notes and grammar questions/answers. Card scheduling and category
  rename use saved branches. Selection submits `branch.op_ids[0]`; merging
  submits one typed result. Card history displays saved ratings/undo, phases,
  due dates and retained history without recalculating FSRS.
- Successful resolution reloads notebook/categories and uses existing review
  invalidation to recheck eligibility while preserving an unaffected presented
  card. Dirty drafts use the existing save/discard/stay and close guards.
  Stale resolutions keep the draft and expose the native error.
- Chinese, English and French controls inherit white, warm and dark themes.
  Native dialogs, labels, focus treatment and narrow layouts remain keyboard
  accessible. Sidebar status stays visible beside long content.

## Validation

Run from this worktree with pnpm 11.25.0 and installed Edge at
`C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe`. Playwright owns
its Vite server and browser processes. Complete logs and nine locale/theme
screenshots are retained under [target/issue-237](../../../target/issue-237/).
The final source commit and command results are recorded in the retained
[verification receipt](../../../target/issue-237/verification.json).

| Check | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Passed |
| `pnpm lint` | Passed |
| `pnpm typecheck` | Passed |
| `pnpm build` | Passed; Vite reports its bundle-size advisory |
| `pnpm test:e2e --workers=2` | Passed: 551 tests, including 30 sync cases; 5.2 minutes |
| `git diff --check` | Passed |
| `pnpm test:docs` | Failed only on the two pre-existing Pico-script links |
| Changed-document validation | Passed: 3 documents, 200 links |

The sync tests exercise connect/cancel/disconnect, every first-connect choice,
real summaries and readiness gates, intervals/BYO, sidebar states, note/card/
category resolution, source-preserving example merge, stale drafts, subscription
retry, invalid payloads, media repair, review refresh and locale/theme layouts.

## Acceptance boundary

These are renderer interactions against the native fixture, not real Google,
native storage, portable-copy or two-device acceptance. #236's separately
prepared 337 backend checks remain its evidence; backend execution was not
repeated for this frontend-only change. Real authorization, account discovery,
backup replacement and two-device convergence belong to #238, with the
[contract and acceptance handoff](handoff.md).

Known integration blockers remain the supported large-CSV outbox encoding
failure at the 1 MiB wire-line limit, seven S0 strict-Clippy findings, and two
pre-existing documentation links to absent Pico scripts. Wire limits and
existing assertions are preserved; these blockers require parent integration
work. Other-platform native and formal release acceptance remain open.

See [native IPC](../issue-236/ipc.md),
[protocol](../../../crates/sync/README.md),
[frontend contract](../../../apps/desktop/src/platform/sync.ts) and
[conflict tests](../../../apps/desktop/e2e/sync-conflicts.spec.ts).
