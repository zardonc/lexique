# Native Google OAuth and Drive adapter

Ticket: [#235](https://github.com/zardonc/lexique/issues/235), part of
[#231](https://github.com/zardonc/lexique/issues/231). Date: 2026-12-01.

## Native API

[google_drive](../../../apps/desktop/src-tauri/src/google_drive/mod.rs) owns OAuth,
HTTP transport and Drive storage. It opens no SQLite connection and registers no
IPC command. The platform supplies an `Arc<dyn CredentialStore + Send + Sync>`;
Windows uses the existing DPAPI store and macOS the existing user Keychain.
Translation commands remain restricted to their own credential slots.

- `OAuthConfig::resolve(None)` loads the external Desktop OAuth JSON named by the
  native runtime environment variable `LEXIQUE_GOOGLE_OAUTH_CONFIG`. The variable
  contains a file path, never a key. `from_external(path)` supplies the same
  boundary directly. Missing, unreadable or invalid configuration returns
  `ConfigurationNeeded` without including the path or file contents in the error.
- `OAuthConfig::byo(client_id)` creates a secretless override. `resolve(Some(byo))`
  uses the matching external client's secret when available; a different client
  never receives that secret. Google may require a matching external desktop
  client secret for real token exchange.
- `OAuth::begin()` creates a random-port IPv4 loopback listener, random state and
  PKCE S256 challenge. `PendingAuthorization::open_browser()` reuses the native
  system browser opener; `OAuth::finish(pending)` validates the callback and
  exchanges the code. Dropping the future cancels the listener; abandoned flows
  time out after 180 seconds.
- `OAuth::access_token()` serializes refreshes and saves obtained tokens in
  `google_drive_oauth`. The credential record contains access/refresh tokens,
  expiry and an opaque SHA-256 client binding. It contains neither the external
  client ID nor its secret. The binding prevents using another client's cached
  token without forcing a network refresh on every restart. The external secret
  is reread only when constructing a token exchange or refresh request.
- `OAuth::disconnect()` revokes the refresh token and clears local credentials.
  A failed revocation remains an error after local clearing. Cloud files and
  learning data are preserved.
- `GoogleDriveStore::new(oauth)` provides account email, dataset discovery and
  creation. `discover_or_create(metadata)` returns the single selected root,
  creates and verifies a new root with `dataset.json`, or returns multiple roots
  for explicit selection. `create_dataset` supports the separate-dataset choice.
- `bind(folder_id)` scopes `RemoteSyncStore::{list,get,put_immutable}` to that
  dataset. Paths reuse protocol validation; files use real nested folders,
  private `lexique_root` properties and canonical relative paths in `description`.
  Exact discovery combines the root property and basename, then validates the
  description. Long oplog paths are not constrained by Drive's 124-byte custom
  property limit.
- `generate_id()` and `put_reserved(path, bytes, file_id)` let #236 persist the
  provider ID before upload. Existing IDs or paths are read back; success, 409
  and uncertain writes require matching size and SHA-256. A conflicting object
  is never replaced. Concurrent identical provider files remain readable.
- `changes(cursor)` returns paged scoped objects and provider removal IDs, plus
  the next page or next polling cursor. Removal IDs require intersection with
  known IDs by the caller and never delete local data. `rescan()` captures a
  start cursor before directory pagination; missing or expired cursors use that
  fallback. The engine still verifies commit frontiers and object contents.

Only `drive.file` is requested. Email uses `about.get` with
`fields=user(emailAddress)`. HTTP clients disable redirects and bound connection,
request and response sizes. 429/5xx responses use jittered exponential backoff,
honor numeric and HTTP-date `Retry-After`, and stop after four attempts. Uncertain
immutable uploads check the reserved ID before retrying. HTTP 401 and
`invalid_grant` return `ReauthorizationNeeded` without changing local outbox or
token records. Errors contain neither request URLs nor service response bodies.

The external OAuth JSON and secret are not copied into the checkout, build
configuration, executable, SQLite, credential store, frontend or logs. Test HTTP
endpoints are available only under `cfg(test)` and use synthetic credentials.

## Sources

Official Google documentation was checked on 2026-12-01:

- [Desktop OAuth](https://developers.google.com/identity/protocols/oauth2/native-app)
- [Drive scopes](https://developers.google.com/workspace/drive/api/guides/api-specific-auth)
- [Pre-generated upload IDs](https://developers.google.com/workspace/drive/api/guides/manage-uploads)
- [Changes and pagination](https://developers.google.com/workspace/drive/api/guides/manage-changes)
- [Custom property limits](https://developers.google.com/workspace/drive/api/guides/properties)

The maintained [oauth2-rs](https://github.com/ramosbugs/oauth2-rs) project provides
the referenced PKCE and redirect-handling design under MIT/Apache-2.0. The adapter
uses the existing reqwest and crypto dependencies without adding an OAuth SDK.

## Verification

Windows x64 checks passed on 2026-12-01:

- `cargo fmt --all --check` and `git diff --check`.
- `cargo test --locked --release -p lexique-desktop --lib --no-run`.
- Repository desktop runner: 33 Google HTTP/OAuth tests and four credential tests.
- `pnpm rust:test:build` followed by `pnpm test:rust`: 280 tests passed.
- `pnpm test:desktop:lib`: 226 tests passed, three existing owned subprocess
  entry points ignored. Each execution partition retained the 60-second limit;
  compilation was separate.
- Documentation validation passed for both changed documents. Full
  `pnpm test:docs` found two baseline missing script links in unrelated speech
  evidence documents (`generate_kitten_pico_demo.py`, `verify_pico_concurrency.py`).
- The authorized external JSON passed a native load-only check without network
  access. Its actual client ID and secret were absent from 169 audited source,
  native test executable and log files. No frontend bundle was built for this
  native-only change.

Ignored local logs are under `target/issue-235/`: `native-build.log`,
`native-focused.log`, `native-credentials.log`, `backend-build.log`,
`backend-test.log` and `desktop-all.log`. Synthetic tests cover external secret
rereading and absence from credential persistence, client switching, callbacks,
refresh/revoke, response limits, dataset discovery, immutable ID recovery,
duplicate objects, changes fallback and HTTP errors/backoff.

## Acceptance boundary

Mock HTTP and Windows DPAPI checks validate the native adapter boundary. Real
Google authorization, consent, account email visibility, cloud uploads and
two-device acceptance remain #238 work. No browser authorization or real Drive
write was performed here. macOS Keychain/platform execution remains unverified.
The failed DPAPI check uses a mismatched entropy binding on Windows; it does not
claim a second-machine portable-copy test.
