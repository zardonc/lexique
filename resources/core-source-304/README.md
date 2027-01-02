# Frozen core source 304

`source.json` (`core-source-304-v1`) is the single maintained core source.
It contains the admitted CoreSense records, the 303 supplement, exact lexical
membership, fixed planned POS rows, input decisions and a frozen batch plan.
The delivery policy archives the frozen historical source snapshot and review evidence at
`../core-pilot-79/source-evidence.zip`. This archive is immutable evidence, not
an editable source; `source.json` remains the only authority. The delivery
policy requires build validation to read the archive and runtime not to extract
it. The application package
contains `core.sqlite3`, grade and example resources, and minimal notices for
license, attribution, original work links and adaptations. The local Settings
entry is “许可与署名”; source and review links point to the corresponding
versioned repository records.
`manifest.json` and `tasks.json` are derived delivery lists, not editable sources.

The approved construction scope contains 7,081 exact NFC headwords, with an
initial baseline of 4,062 admitted senses and 4,517 planned POS groups. All senses of a headword remain
in their original batch. The approved `concernant / ADJ` addition appends row 8,605,
bringing the planned POS groups to 4,518 while preserving every existing row and binding.
Its two adjective senses use the fixed Wiktionnaire revision 39773380, lines 8 and 12;
line 39 is a participle form of `concerner`, not an additional verb sense.
The approved `continue / NOM` addition appends row 8,606 and one planned POS group
without changing the original adjective at row 1,908. Its planned senses are supported
by Wiktionnaire revision 40069011, lines 9–10, and the independent Académie française
9th edition phonetics entry. Both noun senses are admitted from batch 0030 content;
the headword grade remains unknown (`null`).
The 2027-01-01 approval also reserves `contre / ADV` at row 8,607,
`contradictoire / NOM` at row 8,608, and `cool / NOM` at row 8,609. Their
fixed Wiktionnaire sources are revisions 39770876 (lines 185–187), 40069857
(lines 59, 64 and 68), and 40007841 (line 72), respectively. Batch 0030 now
admits 207 senses and 229 trilingual examples, including one `contre / ADV`
sense, three `contradictoire / NOM` senses and one `cool / NOM` sense. Their
preserved headword grades are A2, B2 and unknown (`null`), respectively. The
`contradictoire` noun gender remains unresolved and omitted.
All prior rows, identities, fields, source records, grades and bindings remain.
Existing sense IDs are retained; new senses use
`core-304-{frozen_row}-sense-{sense_index}` at their planned row. Only the
eleven recorded spelling aliases are applied; case and accents remain part
of identity. Approximate search keys do not determine membership.

Of 6,795 verified candidates, 6,608 are supported independently by an
admitted sense, Lexique 3.83 lemma or official FLELex record; 187 await source
verification. Their decisions retain input row identifiers. The 25 legacy
annotation groups remain excluded from admitted content. The separately
reported 592 extension groups await recovery of their original inventory
and independent review; they are explicitly outside the approved batch scope.

3,116 headwords have an unchanged official level matching the verified
candidate value; 3,965 remain unknown. These are construction inputs, not
newly published sense-level grades. The first thirty-two content batches
add 2,509 senses and complete 3,464 admitted senses across 1,696 headwords
with 3,517 trilingual examples. Each admitted sense in these batches has at
least one example. Batch 0032 contributes 479 senses and 500 examples across
54 headwords, retaining all 38 original CoreSense records. Batch 0031 contributes
521 senses and 521 examples across 54 headwords, retaining 29 original CoreSense
records with the approved English clarification of the correspondence sense.
Unapproved additional POS candidates remain pending. The current source has
6,571 admitted senses and 3,427 pending POS groups across 4,522 planned POS
groups and 8,609 frozen rows. Nine confirmed source POS errors
have explicit exclusion decisions; their frozen rows, bindings and original
lexical sources remain preserved, and they are not counted as senses. The 303
supplement and its 25 grades are preserved.
Pending content is never compiled as a usable sense.

Every sense in a completed content batch must include one to three natural
French examples, each with non-empty English and Chinese translations and
complete source and modification notices. Construction validation is separate
from the three formal review rounds, which retain their global completion gates.

The 135 content batches have limits of 64 work units and 512 KiB estimated
UTF-8 input. Each known sense or planned POS group is a unit. The estimate
reserves at least 6,754 bytes per unit, the maximum admitted sense measured
in the 303 pilot. Updating content preserves batch IDs and entry membership;
an over-budget batch fails validation and requires work division within
its frozen range.

From the repository root:

```powershell
pnpm core:scope:validate
pnpm core:scope:export
pnpm core:prepare
pnpm test:core:scope
```

Validate a completed batch without changing runtime resources:

```powershell
python -B -X utf8 scripts/core_batches.py resources/core-source-304/source.json resources/core-source-304 --validate-content-batch content-304-0001
```

Export writes complete per-batch inputs to `target/core-content-304/inputs`.
To refresh the tracked derived lists, export to an ignored temporary directory
and copy only its `manifest.json` and `tasks.json` here. Their check command
detects changes relative to the authoritative source.

Every content task blocks `content-complete`. Every R1 task depends on that
global gate; R2 depends on completion of all R1 tasks, and R3 on all R2 tasks.
GitHub publication uses the same dependency keys, with three aggregation
gates of 45 batches for each stage before its global gate. Nine stage entry
gates distribute the prior global gate to three groups of 45 review tasks,
within GitHub's limit of 100 downstream dependencies per blocker. Entry gates
stay open until the prior global gate closes and its acceptance evidence is
confirmed. The published graph contains 565 task and gate issues, including
twelve aggregation gates and nine entry gates, plus parent issue #304.
Independent GitHub readback confirmed all 565 hierarchy edges and 966 blocking
edges, with at most 45 incoming or outgoing blocking edges per node.
No formal language review round has started.
See [scope and delivery contract](../../docs/core-scope-304.md) and
[source notices](NOTICES.md).
