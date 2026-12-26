# Cloud switching, replica retirement and recovery

Use a dedicated synthetic dataset for deletion and recovery acceptance. Google Drive
and OneDrive have one active target each; changing the target does not migrate or delete
the previous cloud. Keep an independent complete backup until exact recovery is checked.
See [Google deployment](google-web-self-deployment.md),
[OneDrive deployment](onedrive-web-deployment.md) and
[current validation evidence](evidence/issue-294/README.md).

## Switch the active cloud

1. Download the complete learning backup and verify it was saved. Record vocabulary and
   grammar identities, both card kinds, schedules, ratings/undo and quota history.
2. Disconnect while retaining local learning. Select the other provider and explicitly
   choose a dataset, or create a dedicated new dataset. Confirm the intended account and
   application folder before merging or replacing local data.
3. Check all expected records and histories after convergence and reopen. The old cloud
   remains an independent copy; do not delete it as part of switching. OneDrive clients
   need the same Application ID to observe the same application folder.

If authorization, staging, validation or a transaction fails, preserve the old local
library and backup. Retry the reported step after resolving its cause. A provider change
clears provider-specific transfer/session state; it must not reset learning history.

## Retire an offline replica

1. Let A, B and C converge. Take C offline and make identifiable local changes. From B,
   explicitly retire C and confirm the membership change.
2. Reconnect C. Expected: C is isolated, retains its original identity and pending
   operations, and publishes nothing automatically. Reopening must retain this state.
3. Choose **Keep local data and merge with cloud** or **Replace local data with latest
   cloud state**. Download the complete backup and confirm the saved file before continuing.
   Cancel or failed backup/staging must keep the old library and pending work.
4. Successful rejoin creates a fresh identity in the current epoch. Merge preserves C's
   offline changes; replacement uses the validated cloud state. Sync every active replica
   and compare the complete learning state. Keep the pre-rejoin backup independently.

## Garbage collection and damaged checkpoints

Cleanup requires a complete replacement proof and durable acknowledgments from every
active replica in the current membership epoch. A missing acknowledgment, unresolved
conflict or fork must pause deletion. Keep both current and previous complete checkpoints
and the retained chain needed for recovery. Never infer safety from a smaller object count.

On a dedicated dataset, interrupt cleanup, reopen the application and retry. Expected:
durable cleanup resumes safely, failures remain visible, and unmanaged objects survive.
Record object paths, request counts, bytes, elapsed time, data scale and the source/build
identity. Measurements are observations; this guide adds no performance threshold.

To validate recovery, damage only the latest checkpoint in the dedicated dataset, then
join a fresh replica. Compare recovered records and stable identities, dual cards, grammar
progress, every rating and undo, quota history and protocol frontier with the saved expected
state. The previous checkpoint plus retained chain must reproduce the exact state. If the
proof, chain or complete checkpoint is unavailable, retain the local library and backups;
resolve the reported error rather than deleting more objects or accepting a partial restore.

## Observed coverage and remaining gates

The current local acceptance fixtures use real browser IndexedDB/shared WASM and a current
native SQLite staging/recoverable-switch executable. Google and OneDrive HTTP behavior is
simulated. Their A/B/C Merge/Replace runs compare complete protocol records/frontier after
corrupt-latest recovery, then export a native desktop ZIP and restore it into Web.
The final stable-artifact group passed three rejoin scenarios and all eight existing GC
checks; Google/Merge timed out while creating a checkpoint word. Earlier four-scenario
passes are retained separately. Full Web schema-draft and foreground-throttling failures
also remain unresolved. See the evidence above before treating this as final acceptance.

Real provider deletion/recovery, hosted HTTPS authorization, Windows GUI convergence,
physical mobile Safari/PWA and audible playback have not been observed in this validation.
Issues #287 and #294 remain open while these actual gates are unmet. Run the same scenarios
on an authorized dedicated dataset before recording real-provider acceptance.
