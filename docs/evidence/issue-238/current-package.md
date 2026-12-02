# Current Windows x64 acceptance package

Date: 2026-12-02. Build source: `20b83f3d4936e0c214ae6cf1573ccca4091a14cc`.
Runtime source: `a01a5451e94987f8142f7590a5b8493f4af9c2b3`.
Later WASM-check/documentation changes do not alter this runtime.

The [portable ZIP](../../../target/issue-238-current/package/Lexique-0.1.0-windows-x64-portable.zip)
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

Packaged native save/restart and complete v6 backup/preview/restore acceptance are
pending. Compilation and archive validation do not prove these checks. Real OAuth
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
