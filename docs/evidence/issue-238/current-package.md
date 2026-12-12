# Windows x64 acceptance packages

## Accepted multi-device package at 985a8b6

The user confirmed multi-device testing passed on 2026-12-11 with the
[Windows x64 Lite ZIP](../../../target/multidevice-20261211-985a8b6-oauth/package/Lexique-0.1.0-beta.1-windows-x64-lite.zip)
built from `985a8b6d6ee53e4b3661db9403caf493f3af4528`. It contains 188 files,
57,083,333 compressed bytes and the supplied Desktop OAuth client configuration
in the native executable. External JSON and manual Client Secret entry are
unnecessary. ZIP and native checks passed; see the
[acceptance record](multidevice-2026-12-11.md) and
[Chinese instructions](../../../target/multidevice-20261211-985a8b6-oauth/双设备测试说明.md).

Six superseded delivery archives and their obsolete program/resources have been
cleaned. Old learning-data directories and historical evidence remain. The
following entries retain their original source attribution and test results;
their ZIP files are no longer available locally.

## Dual-device package at 4e23be8

The historical portable ZIP `Lexique-0.1.0-windows-x64-portable.zip`
is built from `4e23be8a20b32ffd5059c6b357e3c7d8b261d61c`, including the real-provider
corrections through native runtime `9644a70`. It contains 188 verified files,
53,359,501 compressed bytes and 289,486,302 installed bytes. SHA256:
`e4650653567b09b2c04660e3cb6ce41aa4fd629706fbea96fa41d8c1351319ff`.
The original packages and prior synthetic devices were preserved during that run.

Use the [Chinese dual-device acceptance steps](../../../target/issue-238-two-device-4e23be8/双设备验收步骤.md)
on A/B with the same external Desktop OAuth configuration and Google account.
Each device extracts the same ZIP into an independent writable directory.
Configuration, credentials and learning data are absent from the delivery.

`pnpm test:native:fixtures`, `pnpm desktop:build --no-bundle` and
`python -X utf8 scripts/package_portable.py --output-dir target/issue-238-two-device-4e23be8/package`
passed using pinned Cargo/pnpm, portable Python and MSVC. The locked native build
used the packaged custom protocol; external OAuth configuration was unset.
ZIP readback and CRC checks passed. Actual client and prior A/B/C token values
matched zero bytes in the package, current renderer and build/evidence outputs
(91 files plus one archive, 317,472,466 audited bytes).

Two fresh ZIP extractions ran through native WebView2/SQLite schema 24. A queried
`école`, saved a synthetic note and bilingual example; B remained empty. Replica
identities differed. Normal restart retained A's exact note/source/example,
replica and entire pending outbox row/provenance. All three owned launches exited
normally. [Delivery receipt](../../../target/issue-238-two-device-4e23be8/delivery.json),
[restart readback](../../../target/issue-238-two-device-4e23be8/smoke-restart.json),
[outbox equality](../../../target/issue-238-two-device-4e23be8/smoke-outbox-after.json)
and [credential audit](../../../target/issue-238-two-device-4e23be8/credential-audit.json)
retain the results; build and fixture logs are alongside them.

This new ZIP has not yet completed cross-computer real Google Drive acceptance.
Its text-only package has no speech bundle. Listening/full-audio, production
OAuth review, other-platform, clean-machine and release gates remain open.
The earlier rebuilt-native [real Drive evidence](real-drive.md) retains its own
source/platform attribution. #238 remains open and PR #239 remains draft.

## Earlier package at 20b83f3

Date: 2026-12-02. Build source: `20b83f3d4936e0c214ae6cf1573ccca4091a14cc`.
Runtime source: `a01a5451e94987f8142f7590a5b8493f4af9c2b3`.
Later WASM-check/documentation changes do not alter this runtime.

The historical portable ZIP `Lexique-0.1.0-windows-x64-portable.zip`
contains the six review fixes and the shared-rating deletion/undo quota follow-up.
It is **53,338,174 bytes**, SHA256
`e45469767ba7fc6d198c9fd2267cec25ad14b4416bc01b3a360c5a82896be208`.
The packager verified 188 files, exact resources, manifest entries and ZIP CRCs;
installed size is 289,402,334 bytes. Existing packages were retained.

`pnpm test:native:fixtures`, `pnpm desktop:build --no-bundle` and
`python -X utf8 scripts/package_portable.py --output-dir target/issue-238-current/package`
passed using pinned Cargo 1.99.1, pnpm 11.25.0, portable Python and MSVC.
Existing compiled artifacts were reused through `CARGO_TARGET_DIR`; the resulting
executable was copied to this checkout's release directory and its hash compared
before packaging. OAuth runtime configuration was unset during build; no supplied
client values, tokens or private learning files were copied into the application.
Logs and [package receipt](../../../target/issue-238-current/package.json) are retained
under `target/issue-238-current/`.

A preceding isolated rebuild failed before compilation: frozen dependency fetches
returned network EACCES and dependency links returned EPERM. Automatic approval
review rejected alternate process termination; it was not bypassed, and the process
later exited with code 1. The integration checkout's already installed dependencies
allowed the build above without installing or copying another dependency tree.

Actual packaged WebView2/SQLite save, recognition rating, normal restart and rating
retry passed on a new isolated synthetic device. Records, saved schedule, history,
sync tables and pending outbox data were preserved; retry returned the original
rating outcome. All 187 manifest entries and the launched executable matched the
ZIP. Native close exited both owned processes with code 0; final process checks
found neither running. Exact logs, screenshots and readback are retained in the
[native acceptance receipt](../../../target/issue-238-current/native/README.md).

Packaged complete v6 backup/preview/restore remains unrun: permitted Computer Use
could not connect its native pipe (os error 2) after retry/reset, so Windows file
pickers could not be controlled. No alternate UI Automation workaround was used.
The separately precompiled native-library v6 archive test remains distinct evidence.
Crash shutdown, committed conflict-alternative restore and retained-quota restore
were not claimed by this packaged check. Real OAuth
and all six Drive scenarios remain unrun behind the prior Connect approval rejection;
fresh authorization and system-browser consent are still pending. This text-resource
package has no speech runtime/model, so listening/full-audio, other-platform,
clean-machine and release acceptance remain unverified. Keep PR #239 draft and #238 open.

## CI ABI follow-up

The backend job for `20b83f3` executed its Rust suites successfully but then failed
`node scripts/check-wasm.mjs`: the compiled shared ABI returned schema 24 while the
script still asserted 21. The existing check was reproduced locally on the current
compiled artifact and passed after updating its expected version to 24.
`target/issue-231-quota-undo/wasm-build.log`, `wasm-red.log` and `wasm-green.log`
retain separate build and red/green outputs. New remote CI results remain pending.

## Dual-device package at 6690bde

The historical portable ZIP `Lexique-0.1.0-windows-x64-portable.zip`
uses source `6690bde1db020d0cc97f19908e2796b86df077d4`, including the
[sync review corrections](../issue-239-review-fixes/README.md). It contains 188
verified files, 53,407,937 compressed bytes and 289,633,758 installed bytes.
SHA256: `279aa4ff8354ef0b79c14c57f788d2fb96b47346887ce0eb6a0f19df878ecea7`.
Use the [Chinese acceptance steps](../../../target/issue-238-two-device-6690bde/双设备验收步骤.md),
including restored-library Merge, Disconnect/new-dataset preservation and BYO
restart/no-op checks. Earlier packages and synthetic learning data remain retained.

Native fixtures, the locked native build and portable packaging passed. Two fresh
extractions passed actual WebView2/SQLite save, examples, recognition rating,
normal restart, exact records/progress/history/sync-table preservation and
idempotent rating retry. B remained empty with a distinct replica. All three
owned launches exited normally with code 0. The
[native receipt](../../../target/issue-238-two-device-6690bde/native/local-results.json)
records the source and artifact identity; native execution took 3,532 ms.

The [credential audit](../../../target/issue-238-two-device-6690bde/credential-audit.json)
found zero matches for the actual prior A/B/C access and refresh token values in
85 files plus one archive, 317,594,151 bytes. ZIP CRC passed and runtime learning
data was absent. No OAuth configuration was supplied during build. Actual external
client values were not compared because the private configuration was unavailable.

Cross-computer real Google Drive, full-audio, clean-machine, macOS execution,
production OAuth and release acceptance remain open. #238 remains open and
PR #239 remains draft; earlier provider evidence retains its own source identity.

## Dual-device package at e7d01f8

The historical portable ZIP `Lexique-0.1.0-windows-x64-portable.zip`
uses runtime source `e7d01f88e175613d0e915550c36af0c83490091c`, including the
[re-verification corrections](../issue-239-review-fixes/README.md). It contains
188 verified files, 53,408,043 compressed bytes and 289,524,190 installed bytes.
SHA256: `40378ec507f2d43490a4bb8fb4604b964a96902b0d1a2d691d24a0b05e556210`.
Use the [Chinese dual-device steps](../../../target/issue-238-two-device-e7d01f8/双设备验收步骤.md)
with the same Google account on A/B. They include restored pending/deleted history
Merge, checkpoint Q&A/pause/delete/multi-operation conflicts, protected-client
recovery and explicit/periodic Drive rescans. Earlier packages and device data remain retained.

Native fixtures, the locked native build and portable packaging passed. Two fresh
extractions passed actual WebView2/SQLite vocabulary/example save, recognition
rating, normal restart, exact records/progress/history/sync-table preservation
and idempotent retry. B remained empty with a distinct replica. All three owned
launches exited normally with code 0 and no remaining processes. The
[native receipt](../../../target/issue-238-two-device-e7d01f8/native/local-results.json)
records the runtime source; native execution took 4,093 ms.

The [credential audit](../../../target/issue-238-two-device-e7d01f8/credential-audit.json)
found zero matches for actual prior A/B/C access and refresh tokens in 88 files
plus one archive, 317,505,006 bytes. ZIP CRC passed and runtime learning data
was absent. OAuth configuration was unset for the build. External client values
were not compared because the private configuration was unavailable.

Cross-computer real Google Drive, listening/full-audio, clean-machine, macOS
execution, production OAuth and release acceptance remain open. The package has
no speech bundle. #238 remains open and PR #239 remains draft.

## Dual-device package with native default OAuth at 6a39012

The historical portable ZIP `Lexique-0.1.0-windows-x64-portable.zip`
is built from `6a3901200e8f2023b73d601b84fa57a5ece0cfa6` with the supplied private
Desktop OAuth client embedded only in the native binary. It contains 188 verified
files, 53,402,023 compressed bytes and 289,580,510 installed bytes. SHA256:
`9cfa271d543c43e6603db0257db8b5829104f0922638adf68262ce4ee523b450`.
Use the [updated Chinese steps](../../../target/issue-238-two-device-6a39012/双设备验收步骤.md)
with the same Google test account on A/B. Normal launch requires no runtime OAuth
environment variable or BYO Client ID. Runtime external configuration remains an
optional override. Original packages, synthetic devices and learning data are retained.

Native fixture preparation, the locked configured native build and portable
packaging passed. Actual packaged WebView2/SQLite save/example/rating, normal
restart, exact records/history/sync-table preservation, idempotent retry and an
independent empty B passed in 4,481 ms. All three launches exited normally with
code 0. The [native receipt](../../../target/issue-238-two-device-6a39012/native/local-results.json)
records the exact source and artifact.

The [real Drive receipt](../../../target/issue-238-two-device-6a39012/native/real-drive-results.json)
passes on two copied synthetic A/B data directories with BYO selection removed
and runtime OAuth configuration unset. Both expired protected credentials refreshed
against real Google using the packaged default. A published a native note, example
and rating; B retained them and their history. Both converged with zero pending
operations and conflicts. A's normal restart retained the note and idempotent
rating. All three hosts exited with code 0. The originals were preserved during that run.

The [actual-value audit](../../../target/issue-238-two-device-6a39012/credential-audit.json)
found zero access/refresh-token matches and no Client ID or secret outside the
native binary in the archive, frontend, SQLite, logs and evidence. The supplied
client values were present in the native executable, A/B refresh was verified,
ZIP CRC passed and runtime learning data was absent from the ZIP. The scan covered
422 files plus one archive, 1,512,924,171 bytes.

This run reused prior authorized test credentials on one Windows host. Fresh
consent-page authorization, cross-computer acceptance, the complete earlier
provider scenario matrix, full audio, clean-machine, macOS and release acceptance
remain open for this source. PR #239 remains draft and #238 remains open.
