# Windows x64 D2 learner and delivery verification

Candidate source: `c8905bc8c800d09102a3a18effc4361d2c6e57a9` (merged online translation and CEFR/gender implementation). Resource: `core-162-v1+gender-2`, format 2. This is a development acceptance build, not a formal Full/Lite release. The package contains no speech model or FLELex data. Windows x64 and an installed WebView2 runtime are required.

## Prepare

1. Extract the entire acceptance ZIP to a new writable directory. Keep `Lexique.exe`, `dictionary/`, `conjugation/`, `frequency/` and notices together. Do not extract over an older installation.
2. Preserve your existing application and data. Start with the new directory and its fresh `Lexique-data/`; use copies for upgrade and failure checks. Close all Lexique windows before copying data or moving resource directories.
3. While online, use Settings → Optional CEFR grading → Open official download page to obtain your own `FleLex_TT_Beacco.tsv`. Read its terms. No real grades are redistributed with this build. The supplied synthetic TSV files are only for testing import behavior.
4. Record Windows version, WebView2 version, candidate source, test date and reviewer. Mark each check PASS, FAIL or NOT RUN, and attach the exact error or screenshot for failures.

## 1. Fresh offline lookup, saving and restart

Disconnect Wi-Fi and Ethernet before the first launch; leave the machine disconnected through restart. Do not use an online translation service for this check.

1. Open `Lexique.exe`. Look up `être`, `école`, `œil`, `aujourd’hui`, `ferme`, `gens`, and several entries from the learner packet. Select the Lexique FR–EN–ZH core rather than a supplemental dictionary.
2. Confirm French definition, IPA, English, Chinese, usage and source are readable. Inspect both adjective and noun senses of `ferme`. Noun genders should be sense-specific; `gens` remains unknown. Without a CEFR import, no invented grade should appear.
3. Save at least three different entries, add a distinctive personal note and an example, and add one entry to review. Record the saved entries, note, example, card state and due date.
4. Exit normally, launch again while offline, and confirm the same content, sources and review state remain. Close the app, move the entire extracted application directory to another writable location, reopen and confirm the same data remains.

Expected: all dictionary and saving operations work without a dictionary download. Missing speech in this build is expected and must not erase learning data.

## 2. Real learner review (#163)

Use the [44-sense learner packet](learner-review-packet.md) alongside the application. Its selected-sense IDs, not merely the headwords, identify what you reviewed.

For every sense, assess the French definition, IPA, English and Chinese meanings, usage restrictions, grammatical distinctions and optional noun gender. Pay particular attention to auxiliary versus lexical meanings, polysemy, function words and long text. Record corrections rather than silently editing the packet. This assesses written IPA; spoken playback is outside this model-free package.

Record one row per reviewed sense:

| Sense ID | Accept / correct / unsure | Field | Proposed correction and reason |
| --- | --- | --- | --- |
| etre-aux-compound-tense | | | |

Finish with reviewer, date, number actually reviewed out of 44, and overall accept / accept after corrections / reject. Unreviewed senses remain pending; noun-table approval alone does not satisfy this review.

## 3. CEFR import through the Windows file picker

1. In Settings, click Import .tsv and use the actual Windows file chooser to select `cefr-smoke-a.tsv`. It contains invented testing grades. Confirm two imported rows; core lookup for `école` shows A1 and the noun `ferme` shows B1.
2. Save `école`; check the notebook and recognition-card back. The grade is an overlay, not part of the saved note; the recognition-card front must not reveal the grade or noun gender.
3. Exit and restart offline. Confirm the resource and grades persist.
4. Try replacing with `cefr-invalid.tsv`. Expect a visible error and the previous grades to remain intact. Cancel the chooser once; existing grades and notes must remain unchanged.
5. Replace with `cefr-smoke-b.tsv`; `école` should become A2. Remove the CEFR resource; grades disappear while saved notes, examples and review progress remain. Restart and confirm removal persists.
6. Optionally import your downloaded official FLELex file through the same picker. Record its row count and a few matching grades. Do not evaluate real grading quality using the synthetic files.

## 4. Missing and corrupt core recovery (#164)

Use a separate copy of the extracted candidate with disposable test data. Close the app between every filesystem change.

1. Save a core entry and a personal note. Exit. Move `dictionary/core-pilot-79/` outside `dictionary/`, launch, and attempt a core lookup. Expect a visible unavailable-resource error; saved content and notes must remain readable.
2. Exit and restore the directory. Restart and confirm core lookup recovers.
3. Exit, preserve the original `dictionary/core-pilot-79/core.sqlite3` outside the resource directory, and replace only the disposable copy with an empty file. Launch and repeat the error/data-preservation check.
4. Exit, restore the original SQLite file and confirm recovery. Report any crash, silent empty success, lost note or changed review state.

## 5. Upgrade from your previous working build

1. In the old app, record several notes, examples, categories, review states/history and selected audio. Export a learning backup; close the old app and retain its full directory untouched.
2. Copy its entire `Lexique-data/` into another freshly extracted candidate directory. Never copy the new executable into the old installation or mix dictionary formats.
3. Launch the new candidate and confirm existing entries, sources, notes, examples, categories, card state/history and due dates remain unchanged. Test new lookup/save and restart. Existing saved digests need not acquire newly added gender.
4. This candidate has no speech runtime. Record retained audio selections/state; playback acceptance requires a matching speech-enabled package and remains separate.
5. To return to the old app, use the untouched old directory and its pre-upgrade data. Do not open migrated data with an older reader or overwrite it with an older resource.

## Return results

Send the environment details; per-section PASS/FAIL/NOT RUN; exact reviewed sense IDs and corrections; offline method; native chooser result; old build/source used for upgrade; and any failures with reproduction steps. Learner acceptance, whole-machine offline operation, picker behavior and current-candidate upgrade remain pending until these results are supplied. Other platforms and formal release are separate gates.
