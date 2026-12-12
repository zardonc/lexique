# Windows x64 multi-device acceptance

On 2026-12-11, the user confirmed that multi-device testing passed with the
Windows x64 Lite package built from
`985a8b6d6ee53e4b3661db9403caf493f3af4528`. This records user acceptance of the
Google Drive multi-device test package, separately from automated local checks.

## Package and configuration

The [portable ZIP](../../../target/multidevice-20261211-985a8b6-oauth/package/Lexique-0.1.0-beta.1-windows-x64-lite.zip)
contains 188 files and is 57,083,333 bytes. The supplied Desktop OAuth client
configuration is embedded in the native executable; no runtime JSON or manual
Client Secret entry is required. The delivery contains no learning data,
standalone OAuth configuration file or account tokens. Client values were absent
from the frontend, other package files and build logs.

The [Chinese test instructions](../../../target/multidevice-20261211-985a8b6-oauth/双设备测试说明.md)
cover independent device directories, the same Google account and dataset,
offline changes, content conflicts, ratings, automatic synchronization and
normal restart. The user reported the overall result as passed; no separate
per-case results, Drive request counts or device timing measurements were supplied.

## Automated local verification

- Lint, typecheck, frontend build and locked native release compilation passed.
- The 18 portable-packager tests and two native fixture tests passed.
- ZIP CRC and all 187 file-manifest entries passed. The delivered and launched
  executables matched, with the supplied OAuth configuration in the native binary.
- With external OAuth configuration unset, A, restarted A and B reported an
  available default client. A's native SQLite save, rating, restart and idempotent
  retry passed; B started empty with an independent replica identity.
- All three native processes exited normally with code 0.

See [package audit](../../../target/multidevice-20261211-985a8b6-oauth/package-audit.json),
[native results](../../../target/multidevice-20261211-985a8b6-oauth/native-results.json)
and [build results](../../../target/multidevice-20261211-985a8b6-oauth/RESULTS.md).

## Subsequent storage maintenance

The five duplicate `invalid` constructors now share `sync::invalid`, preserving
their error variants and messages. Sync JSON paths are named once in that module
and bound as SQL parameters throughout checkpoint publication, conflict handling,
rating/undo retention, dataset summaries and first-connect reconciliation.
Protocol, SQLite schema and snapshot formats are unchanged.

`pnpm rust:fmt`, `pnpm rust:check` and `pnpm rust:test:build` passed.
The separately precompiled `pnpm test:rust` passed all 395 tests, including the
rotated-replica, conflict, checkpoint and snapshot/undo regressions, with the
runner's existing hard 60-second execution limit. See
[execution](../../../target/sync-maintenance-20261211/rust-tests.log) and
[locked compilation](../../../target/sync-maintenance-20261211/workspace-check.log).
These results apply to the storage edits on top of `985a8b6`; no replacement
package or new cross-device run was produced for this refactor.

## Retained data and remaining gates

Six superseded package deliveries were cleaned after local verification. Two old
`Lexique-data` directories and prior test evidence remain; the cleanup removed
576 distributable files totaling 1,200,469,060 bytes. The original private OAuth
JSON remains outside the repository; the generated plaintext build intermediate
was removed. See [cleanup receipt](../../../target/multidevice-20261211-985a8b6-oauth/cleanup.json).

This acceptance applies to the delivered `985a8b6` Windows x64 binary. Subsequent
storage refactoring is checked separately and does not change that package.
Full audio, macOS and other architectures, clean-machine dependencies, signing
and production OAuth/release readiness retain their separate gates. No tracker
state or published release is changed by this record.
