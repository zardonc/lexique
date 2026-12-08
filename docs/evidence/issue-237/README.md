# Desktop synchronization UI (#237)

The Google Drive settings panel, first-connect dataset preview, compact sidebar
status and conflict comparison use the native #236 contract. Default OAuth
configuration stays native-only through build-time injection or the external
`LEXIQUE_GOOGLE_OAUTH_CONFIG` override; the UI
accepts an explicit BYO client ID, clears it after applying, and does not persist
it in renderer storage. Source-specific renderer, native and real-provider
results are recorded in [verification](../../verification.md).

## Behavior

- Strict Zod validation covers all command responses, status events, requests,
  conflict values and saved rating/undo history. Unknown fields, malformed
  counters, ambiguous resolutions and incorrect response kinds fail visibly.
  Browser preview reports synchronization unavailable.
- Settings display native account email, folder, dataset prefix, last sync and
  pending count, with 0/5/15/30 minute scheduling, manual sync, authorization
  cancellation, disconnect, protected native BYO persistence and replica/auth notices.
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
- Chinese, English and French controls inherit all three application themes.
  Native dialogs, labels, focus treatment and narrow layouts remain keyboard
  accessible. Sidebar status stays visible beside long content.

## Validation

Use the pnpm version in [package.json](../../../package.json) and the
`LOCAL-DEV-ENV.md` test requirements when present in the primary checkout.
Playwright owns its Vite server and browser processes.
Execution commands, tested source identities and platform limits are recorded
in [verification](../../verification.md); retained renderer receipts and
screenshots remain under [target/issue-237](../../../target/issue-237/).

The sync tests exercise connect/cancel/disconnect, every first-connect choice,
real summaries and readiness gates, intervals/BYO, sidebar states, note/card/
category resolution, source-preserving example merge, stale drafts, subscription
retry, invalid payloads, media repair, review refresh and locale/theme layouts.

## Acceptance boundary

Renderer fixtures cover UI interactions. Native storage, portable-copy,
OAuth and real-provider convergence require their own execution evidence.
The complete provider matrix belongs to #238, with the
[contract and acceptance handoff](handoff.md). #231 and #238 remain open until
that acceptance gate passes; other-platform native and release acceptance
retain their respective limits in [verification](../../verification.md).

See [native IPC](../issue-236/ipc.md),
[protocol](../../../crates/sync/README.md),
[frontend contract](../../../apps/desktop/src/platform/sync.ts) and
[conflict tests](../../../apps/desktop/e2e/sync-conflicts.spec.ts).
