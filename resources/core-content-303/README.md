# Core content pilot 303

`content.json` is the `core-content-303-v1` supplement for 32 already admitted
senses in `core-pilot-79` (`core-162-v1+gender-2`). Three senses (`table`,
`propos`, and `sens`) come from its admitted batch-97 range. It adds CEFR grades and
short French examples with Chinese and English translations. It does not add or
replace core definitions.

## Grades

The grade values come from the CECR tags in the user-provided UTF-8 export of
*The Only French Deck*. On December 30, 2026, the user confirmed that the
information had been checked against official sources and that the grades are
CEFR-derived and consistent. The selected values are bound to the matching
headword and POS in the admitted core. The export is not claimed to be a
byte-for-byte copy of the author's pinned file.

The author origin is pinned to commit
`a8b42d9433c7258950bfb00e02b8fe01a9587de2`; the deck author declares CC
BY-NC-SA 4.0. The fixed official FLELex TT-Beacco snapshot at
`target/issue-302/author/flelex-TT-Beacco.tsv` (14,236 data rows; 718,413
bytes) is retained as supporting reference where its headword/POS pair agrees.
It does not replace the user-confirmed grade.

Six senses have `level: null` because the supplied label does not bind cleanly
to the selected sense/POS: the noun senses of `être`, `aller`, `dire`, `beau`,
`nouveau`, and `lire`. No grade is inferred for them.

## Examples

The 18 French examples are newly composed from their admitted French
definitions; the Chinese and English translations are newly composed as well.
No Anki definitions or examples were copied. Each example keeps its selected
definition's original attribution, fixed source, and CC BY-SA 4.0 license,
with a field-specific span and modification notice. Definition-derived
examples remain under that source license.

## License boundary

The supplement preserves separate source layers. Admitted definitions and
definition-derived examples retain their recorded CC BY-SA 4.0 provenance.
CEFR grade data retains the deck author's CC BY-NC-SA 4.0 declaration. This
file does not relicense either layer or assert that the local export is the
pinned upstream file.
