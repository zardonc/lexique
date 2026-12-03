# Real Google Drive acceptance

Windows x64, isolated synthetic devices A/B/C. Run: 2026-12-02–03 UTC.
Final native runtime source: `9644a70f02a38fcc8ddf6d99f4350d388a46d1ad`.
Evidence root: `target/issue-238-current/real-drive-1796251139199/`.

Real Google authorization, initial publication, empty-device initialization and
three-device convergence passed. A/B/C ended with identical vocabulary/examples,
dictionary sources, grammar/cards, categories/membership, settings, saved
schedules and all seven retained rating/undo history identities and activity
flags. Each reported `synced`, zero pending operations and zero open conflicts.
Daily usage converged to one new card and zero review cards.

## Provider scenarios

| Scenario | Verified status |
| --- | --- |
| A OAuth/root/checkpoint and B initialization | Same-account authorization, real publication, validated remote preview and native initialization passed |
| Offline learning, settings, conflicts, history, deletion and quotas | Text/card operations, saved-note branch selection, deletion confirmation, late edit/undo non-resurrection, exact saved schedules/history and quota convergence passed |
| Offline commit, force-close/restart, automatic upload resume | Exact records/progress/three pending operations survived restart; authenticated publication resumed automatically |
| Copied C replica rotation and publication | Original pending provenance retained; fresh replica started sequence one; publication and final A/B/C convergence passed |
| Own test-object damage, quarantine and repair | Invalid and trashed metadata quarantined sync; local learning/outbox stayed exact; original bytes restored, object untrashed and explicit recheck passed |
| Network-in-flight shutdown and credential audit | WebView closed in 56 ms during a stalled Google-targeted CONNECT request; process exited; pending operation survived restart/publication; actual-token audit found zero matches |

Runtime `692b7a8` created a complete test dataset. Empty B previewed one vocabulary
record, one grammar record and one category, then applied 14 operations. Native
readback verified examples, source references, grammar card, categories, settings
and rating/undo state. Process-local network failure produced `offline`; A/B/C
published retained changes automatically after normal access returned.

Concurrent offline note edits produced the same conflict on A/B. Saved branch
selection propagated across all devices. A shared grammar rating raised daily
new-card usage from one to two. Offline deletion, late undo and late content edit
kept the record deleted and returned usage to one under both delivery orders.
Explicit confirmation cleared the retained grammar/card conflicts on all devices.

Only the verified synthetic root's `dataset.json` was damaged or trashed through
Drive API. Native readback confirmed exact local learning/outbox preservation.
Restoration and explicit recheck resumed sync. Final cloud readback confirmed the
original metadata bytes and untrashed state. The earlier incomplete synthetic
root and unrelated Drive data remain preserved.

Shutdown used a process-local CONNECT proxy stalling a Google-targeted request.
The measurement runs from native `finish_close` request to WebView close; it does
not measure a stalled live Google server response. The owned process exited and
one pending record survived restart/publication. The proxy was stopped.
Final A/B/C `finish_close` calls closed their WebViews; all three owned processes
exited normally. [Close receipt](../../../target/issue-238-current/real-drive-1796251139199/final-close.json).

## First-connect replacement and backup

B's native text-only replacement preview and installation passed. It retained
the dataset/folder binding and assigned a fresh replica. The automatic preservation
backup is 23,962 bytes and contains `manifest.json` plus logical snapshot v6.
Readback verified seven history entries, three conflict records, tombstones and
the former deleted-card undo activity flag, preserving B's pre-replacement state.
Final A/B/C history flags and saved schedules matched exactly after replacement.

Retained proof: [final receipt](../../../target/issue-238-current/real-drive-1796251139199/receipt.json),
[backup assertions](../../../target/issue-238-current/real-drive-1796251139199/inspect-preservation.py)
and [backup receipt](../../../target/issue-238-current/real-drive-1796251139199/preservation-backup-receipt.json).

## Native corrections and focused verification

| Source | Resulting behavior | Verification |
| --- | --- | --- |
| `06465d7` | Renderer OAuth actions map to native OAuth actions | Eight native runtime tests passed in 0.50 s; real authorization passed |
| `692b7a8` | Folder creation requests full verified metadata | 35 Drive adapter tests passed in 6.49 s; real root initialization passed |
| `8030428` | Saved vocabulary/grammar/category branches reserve card-history metadata for card progress | 20 sync-engine tests passed in 1.45 s; native saved-note selection propagated |
| `2efd532` | Invalid protocol, unsupported features, limits, input and hash errors retain quarantine | Nine runtime tests passed in 0.66 s; real corrupt metadata quarantined A/B/C |
| `52d9061` | Deletion confirmation uses validated branch history and matching tombstone when a receiver lacks the conflict row | 20 sync-engine tests passed in 1.48 s; both delivery orders and altered-branch rejection covered |
| `9644a70` | Confirmed deleted-card ratings/undos are inactive on every receiver | 20 sync-engine tests passed in 3.17 s with full history equality; final native A/B/C readback passed |

Formatting, locked compilation and documentation checks passed during these
changes. Latest packaged-protocol native release compilation passed at `9644a70`.
Compilation stayed separate from the unchanged hard 60-second test execution limit.

Final documentation check: `pnpm test:docs` passed (626 documents, 4,701 local
links); `git diff --check` passed. Final readbacks used the retained
`inspect-preservation.py`, `audit-tokens.py` and `cloud-probe.py inventory` helpers
with Python `-X utf8`; native device cleanup used `finish_close`.

## Credentials and cloud measurements

External Desktop OAuth configuration was supplied only at native runtime.
Current A/B/C access tokens, refresh tokens and client values were compared in
memory against 4,205 source, renderer, binary, log, JSON and learning database
files plus two archives, including the retained portable ZIP and preservation
backup: zero matches across 1,787,320,759 bytes. Native credentials are DPAPI-
protected in separate slots. Raw tokens were neither printed nor persisted by
the audit. Private crash dumps remain outside publishable artifacts.
[Audit helper](../../../target/issue-238-current/real-drive-1796251139199/audit-tokens.py)
and [audit receipt](../../../target/issue-238-current/real-drive-1796251139199/token-audit.json).

Final test-root inventory: 33 objects, 51,411 stored bytes. The diagnostic probe
recorded 25 requests, 40,315 response bytes, 233 uploaded bytes and 13.852 seconds
across its inventory/damage/repair actions. Final inventory/restoration readback
used four requests, 14,388 response bytes and 1.568 seconds.
These are diagnostic-probe measurements; native API totals are uninstrumented.
[Probe receipt](../../../target/issue-238-current/real-drive-1796251139199/cloud-probe-receipt.json)
and [inventory](../../../target/issue-238-current/real-drive-1796251139199/cloud-inventory.json).

## Limitations

The original portable ZIP remains unchanged; A/B/C used separately rebuilt
native executables. New-ZIP, listening-card/full-audio, other-platform native,
clean-machine, Google production review and release acceptance remain unrun.
The package has no admitted speech bundle. Browser access host and native pipe
were unavailable; Drive damage/repair used API and learning checks used native
WebView/IPC. One retained startup dump identifies `RTSSHooks64.dll + 0x1490AF`;
a same-binary restart recovered and the user reported RTSS closed.
Keep #238 open and PR #239 draft for the remaining acceptance gates.
