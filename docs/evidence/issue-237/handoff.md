# #238 native acceptance handoff

Use the combined implementation with the [#236 IPC contract](../issue-236/ipc.md).
The renderer invokes `sync_status` and strict tagged `sync_action`, subscribes
before its initial status read, and consumes `lexique-sync-status`. All payloads
are validated in [sync.ts](../../../apps/desktop/src/platform/sync.ts) and
[sync-protocol.ts](../../../apps/desktop/src/platform/sync-protocol.ts).
No additional native contract change is required by #237.

## Configuration

Provide the default Desktop OAuth JSON only through native
`LEXIQUE_GOOGLE_OAUTH_CONFIG` pointing at an external file. Default client ID,
secret and tokens never enter renderer configuration, tracked source, builds,
fixtures or logs. The advanced UI accepts only an explicit user-entered BYO ID;
it is volatile native input and must be entered again after restart. Every
device must use the same OAuth client to discover the same datasets.

Authorization and real cloud writes remain part of #238 acceptance. Use two
independent portable data directories and the authorized test account. Preserve
their learning data and inspect the replacement/recovery summaries before
confirming those operations.

## Native checks

1. Connect/cancel/reconnect/disconnect through settings. Confirm real email from
   Drive `about.get`, folder, dataset prefix, last-sync time and pending count.
   Verify the external default configuration, explicit BYO and restart behavior,
   expired-token notice and copied-directory replica notice.
2. Discover one and multiple datasets. Compare local/remote vocabulary, grammar,
   categories and recent update with actual native data, including remote
   post-checkpoint operations. Exercise explicit merge, retained complete-backup
   replacement and new independent dataset. Incomplete/quarantined previews
   must block merge/replacement without changing local learning.
3. Modify notes/examples, grammar questions/answers, ratings/undo and category
   names independently while offline. Reconnect and verify automatic merging,
   conflict badges and continued learning of unaffected items.
4. Resolve note/example/grammar merges and verify exact source/sense retention
   after reload and restart. Select card branches by their first stable
   operation ID and compare the saved schedule directly; FSRS is not rerun.
   Verify the selected rating/undo history remains active and the other branch
   remains retained via `card_history`. Category rename offers only the two
   proposed names. Confirm entity unlocking in actual storage.
5. Try a resolution already changed by the other device. Keep the local draft,
   inspect the error, and exercise reload plus save/discard/stay/close guards.
   Confirm a background sync does not reset an unaffected revealed review card
   or lose pending rating/undo recovery.
6. Damage or remove a cloud object. Confirm the affected path/reason and local
   pending data remain visible. Exercise explicit recheck and the summary plus
   confirmation required before a separate dataset is created.
7. Verify manual/5/15/30-minute controls, sidebar actions and all three locales
   and themes in the native WebView. Check keyboard focus and narrow windows.

Run parent integration fixes and checks for the known large-CSV outbox,
strict-Clippy and broken-document-link blockers before claiming full #231
acceptance. Browser fixture results do not replace these native checks or
other-platform/release gates. See [#237 evidence](README.md).
