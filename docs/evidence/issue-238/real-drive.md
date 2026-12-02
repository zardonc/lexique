# Real Google Drive acceptance

Date: 2026-12-02. Platform: Windows x64. Isolated synthetic devices A/B.
Evidence root: `target/issue-238-current/real-drive-1796251139199/`.

## Authorization and credentials

Rebuilt native runtime `06465d7` accepted both renderer OAuth actions, completed
real Google authorization and confirmed the account through Drive. The
synthetic note survived a controlled restart and normal authenticated close.
The external Desktop OAuth JSON was supplied only at runtime.

The actual access token, refresh token, client ID and client secret were compared
in memory against 4,094 source, renderer, binary, log, JSON and learning-database
files plus the retained ZIP entries: zero matches across 1,530,832,253 bytes.
Native tokens are DPAPI-protected in the separate credential slot. Raw tokens
were neither printed nor persisted by the audit. Private crash dumps remain
separate from publishable artifacts.

One startup dump faulted in `RTSSHooks64.dll + 0x1490AF`; a same-binary restart
recovered. The user reported RTSS closed. The original dump and module-range
analysis are retained in the ignored evidence root.

## Folder creation contract

The first real root was created, but initialization rejected the create response
because it omitted the private properties required for verification. Folder
creation now requests the same full metadata fields used by readback, covering
both dataset roots and nested folders. Validation is unchanged.

The existing dataset-creation regression reproduced this failure with a mock
that returns default fields when no field selection is requested. After the fix,
all 35 native Drive adapter tests passed in 6.49 seconds. Rustfmt passed;
compilation was separate from the unchanged hard 60-second execution limit.
The incomplete root belongs to this synthetic dataset and is retained.

## Provider scenarios

Runtime `692b7a8` created a complete new dataset and published its initial batch.
Empty B completed real authorization, validated a remote preview containing one
vocabulary record, one grammar record and one category, and initialized by
applying 14 operations. Native readback matched content, examples, dictionary
source, grammar card, categories, scheduling settings and rating/undo state.

Process-local proxy failure produced native `offline` status. A committed an
edit and rating, then was forcibly stopped. Restart preserved records, progress
and all three pending outbox records exactly. Copied C rotated its replica while
retaining those original operation identities; its new operation started at
sequence one. After normal network access was restored, A/B/C automatically
published their pending batches without manual triggers.

Concurrent offline note edits produced the same conflict on A/B. Saved-branch
selection now reserves `selected_branch` metadata for card progress; note and
category selections retain the selected saved value and existing branch checks.
Existing vocabulary, grammar and category regressions reproduced the rejection
before the fix. All 20 sync-engine tests passed in 1.45 seconds afterward,
including the card-history cases; native retry remains pending.

| Scenario | Verified status |
| --- | --- |
| A OAuth/root/checkpoint and B initialization | Passed real publication, validated remote preview and native initialization |
| Offline vocabulary/examples/grammar/categories/cards/settings/conflicts/quotas | Native content/settings and initial rating/undo convergence passed; conflict detected; resolution retry, later deletion/quota checks and listening remain pending |
| Offline commit, force-close/restart, automatic upload resume | Passed with exact records/progress/outbox preservation and automatic authenticated upload |
| Copied C replica rotation and publication | Rotation, original pending provenance, new sequence one and automatic publication passed; final convergence pending |
| Own test-object damage, quarantine and repair | Pending |
| Network-in-flight shutdown and credential audit | Actual credential audit and normal authenticated close passed; in-flight shutdown pending |

The original portable ZIP is retained. A/B use separately rebuilt native
executables; no new portable ZIP acceptance is claimed. Listening/full-audio,
other-platform, clean-machine and release acceptance remain unrun. Keep #238
open and PR #239 draft until the required provider/native scenarios pass.
