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

The approved construction scope contains 7,081 exact NFC headwords, 4,062
admitted senses and 4,517 planned POS groups. All senses of a headword remain
in one batch. Existing sense IDs are retained; new senses use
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
newly published sense-level grades. The current runtime keeps the 4,062
admitted senses and the 303 supplement: 34 senses, 25 grades, 18 examples.
Pending content is never compiled as a usable sense.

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

Export writes complete per-batch inputs to `target/core-content-304/inputs`.
To refresh the tracked derived lists, export to an ignored temporary directory
and copy only its `manifest.json` and `tasks.json` here. Their check command
detects changes relative to the authoritative source.

Every content task blocks `content-complete`. Every R1 task depends on that
global gate; R2 depends on completion of all R1 tasks, and R3 on all R2 tasks.
The lists can be expanded into issues with the same dependency keys. No
language review round has started and no downstream issue is published here.
See [scope and delivery contract](../../docs/core-scope-304.md) and
[source notices](NOTICES.md).
