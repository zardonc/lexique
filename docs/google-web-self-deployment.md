# Google Web self-deployment and recovery

Use one HTTPS origin for the learning app and authentication BFF. This guide covers
Google Drive on Workers and Docker; implementation and platform acceptance are recorded
in [#287 evidence](evidence/issue-287/README.md). Run commands from the repository root.

Current integration checks and their exact artifact identities are recorded in
[#294 evidence](evidence/issue-294/README.md). Local HTTP checks and Workers dry-run
passed; they do not establish hosted authorization, Docker/Node 24 execution or mobile
playback. #287 and #294 remain open for the actual service and platform observations.
For target switching, offline replica retirement, paused cleanup and corrupt-checkpoint
recovery, follow the [retirement and recovery guide](cloud-retirement-and-recovery.md).

## Google project and consent

1. Select one Google Cloud project and enable the Google Drive API. Configure Google
   Auth Platform Branding, Audience and Data Access for that project.
2. Create a **Desktop app** OAuth client and a separate **Web application** OAuth client
   in that same project. On Windows, enter the Desktop ID and its matching secret in
   Settings → Cloud sync → Advanced settings, or use the external desktop OAuth config.
   The BFF receives only the Web ID and its matching secret. Desktop loopback callbacks
   retain the native application's existing PKCE flow.
3. Set the Web client's authorized redirect URI to exactly
   `https://lexique.example.com/api/auth/google_drive/callback`, replacing the hostname.
   Set `PUBLIC_ORIGIN=https://lexique.example.com`, without a path or trailing slash.
   If configuring authorized JavaScript origins, use this same origin. This app uses
   the BFF authorization-code flow; a JavaScript origin alone does not register a callback.
4. Request only `openid email https://www.googleapis.com/auth/drive.file`. Google classifies
   `drive.file` as non-sensitive, per-file access. The same project is the configuration
   boundary for cross-client consent; use the same Google account and explicitly select
   the same dataset on both clients. Actual shared-file visibility still needs the
   [two-device acceptance](evidence/issue-287/README.md#actual-service-and-platform-matrix).

Official policy was checked on **2026-12-20**:

| Audience / publishing status | Effect for this app |
| --- | --- |
| External, Testing | Up to 100 listed test users; Google displays a test warning. Refresh tokens expire after seven days because `drive.file` exceeds the identity-only exception. Add every intended account to the project's test-user list. |
| External, In production | Removes the Testing-only seven-day rule for newly issued grants. Tokens can still expire or be revoked; existing expired tokens require login again. Publishing and Google verification are separate actions. |
| Internal | Limited to accounts in the project's Google Workspace/Cloud Identity organization; personal or outside accounts receive `org_internal`. |

`drive.file` avoids sensitive/restricted-scope verification requirements. Branding/domain
verification and any requirements Google shows for the actual project remain separate.
Adding sensitive/restricted scopes changes verification and user-cap obligations. Publishing
does not change the BFF allowlist or guarantee indefinite refresh sessions. Check the
[Audience](https://support.google.com/cloud/answer/15549945?hl=en),
[refresh-token policy](https://developers.google.com/identity/protocols/oauth2),
[cross-client identity](https://developers.google.com/identity/protocols/oauth2/cross-client-identity)
and [Drive scopes](https://developers.google.com/drive/api/guides/api-specific-auth).

## Private configuration

The [example environment](../apps/bff/config.example.env) lists all required values.
Set `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `COOKIE_SEALING_KEY`, a unique
`COOKIE_SEALING_KID`, and at least one allowlist. Generate 32 random bytes locally:

```sh
node -e "console.log(require('node:crypto').randomBytes(32).toString('base64url'))"
```

Transfer the result directly to the deployment secret store or private Docker `.env`.
Keep secrets and private account lists outside static assets, Git, screenshots and logs.
No `VITE_*` variable may contain them. Treat server configuration backups as secrets.

Prefer exact Google `sub` values in `ALLOWED_GOOGLE_SUBS`. Alternatively use
`ALLOWED_GOOGLE_EMAILS`, matched case-insensitively only for a signed, verified email.
Lists are comma- or whitespace-separated. Both empty disables login with
`allowlist_not_configured`; removing an account is enforced on the next refresh.
To bootstrap a subject, allowlist the intended verified email privately, log in, then
inspect `/api/auth/google_drive/session` locally and transfer only its subject to the
secret store. The session response contains identity data; exclude it from shared evidence.

The browser receives short-lived access tokens only in memory. Refresh tokens live in
sealed HttpOnly/Secure cookies. A server restart needs the same sealing key to retain
sessions. The default `SESSION_TTL_SECONDS=2592000` gives a 30-day absolute session;
refresh does not extend it. Configuration accepts 600–7776000 seconds.

## Workers HTTPS deployment

Use a hostname in a Cloudflare zone you control. In [wrangler.toml](../apps/bff/wrangler.toml),
set `PUBLIC_ORIGIN` and `COOKIE_SEALING_KID` under `[vars]`. Add the following at the
top level, before `[build]`, using your actual hostname:

```toml
workers_dev = false
routes = [{ pattern = "lexique.example.com", custom_domain = true }]
```

Keep `assets.run_worker_first = true`, the existing `ASSETS` binding and both rate-limit
bindings. Their namespace IDs must be unique in your Cloudflare account. A Workers Custom
Domain supplies the DNS/certificate integration; verify active HTTPS for this exact hostname.

```sh
pnpm install --frozen-lockfile
pnpm --filter @lexique/bff exec wrangler login
pnpm --filter @lexique/bff exec wrangler secret put GOOGLE_CLIENT_ID
pnpm --filter @lexique/bff exec wrangler secret put GOOGLE_CLIENT_SECRET
pnpm --filter @lexique/bff exec wrangler secret put COOKIE_SEALING_KEY
pnpm --filter @lexique/bff exec wrangler secret put ALLOWED_GOOGLE_SUBS
pnpm --filter @lexique/bff exec wrangler deploy --dry-run --outdir ../../target/worker-dry-run
pnpm bff:deploy:worker
```

Use `ALLOWED_GOOGLE_EMAILS` instead when bootstrapping. Secret commands prompt locally.
The configured Wrangler build compiles locked Rust WASM and the production Web/SW assets;
dry-run checks assembly and bindings, while deploy requires a real account and zone.
Record the deployed Worker version, Git SHA and browser-observed build separately.
See [Workers Custom Domains](https://developers.cloudflare.com/workers/configuration/routing/custom-domains/).

## Docker HTTPS deployment

Create `apps/bff/.env` from [config.example.env](../apps/bff/config.example.env), with the
Web client, allowlist, origin and sealing key. The repository ignores `.env` files and
excludes them from Docker's build context. Restrict file access on the deployment host.

```sh
pnpm install --frozen-lockfile
docker compose -f apps/bff/docker-compose.yml up --build -d
docker compose -f apps/bff/docker-compose.yml ps
```

The [multi-stage image](../apps/bff/Dockerfile) builds pinned Rust WASM, the Web app and
BFF. [Compose](../apps/bff/docker-compose.yml) binds the unprivileged, read-only container
only to `127.0.0.1:8080`. No learning-data or session database volume is required. If
overriding static assets, mount the complete matching Web build read-only at `/srv/static`.

Place an HTTPS reverse proxy on the same host and forward **all routes unchanged**,
including `/api/auth/*`, `/sw.js`, `/manifest.webmanifest` and `/assets/*`, to the container.
For example, an independently installed Caddy can use this Caddyfile:

```caddyfile
lexique.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

Point the public hostname's DNS at the proxy and make ports 80/443 available for its
certificate workflow. Validate/reload the proxy with its own service instructions.
Caddy's [HTTPS quick-start](https://caddyserver.com/docs/quick-starts/https) and
[reverse proxy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy) describe
these requirements. A proxy in a separate container needs a reachable private upstream;
its own loopback is a different host.

Preserve Set-Cookie and request Origin/Sec-Fetch-Site/CSRF headers. Disable caching for
`/api/auth/*`, HTML and `sw.js`; retain the BFF CSP/security headers. Avoid recording
callback query strings, cookies, authorization headers or token responses in proxy logs.
The BFF builds callbacks from `PUBLIC_ORIGIN`, independent of forwarded Host headers.
Plain HTTP loopback smoke is useful for assembly, but browser OAuth needs public HTTPS.
Record the image ID/digest, Git SHA and proxy/hostname identity for actual deployment tests.

## Deployment acceptance and rotation

At the public origin, verify HTML, JS, WASM, manifest and SW load with the correct MIME
types and security headers. `/api/auth/providers` must show the configured provider and
`login_enabled: true`. Complete real login on the registered callback and manually sync
a synthetic dataset. A different unallowlisted account must be refused. Record only
sanitized status/error and expected/actual observations; HTTP tests cannot prove this login.

**Google Web client secret:** on the project's Clients page add a new secret to the
existing Web client. Google currently permits two active secrets. Update the deployment
secret (`wrangler secret put GOOGLE_CLIENT_SECRET`, or edit the private `.env` and run
`docker compose -f apps/bff/docker-compose.yml up -d --force-recreate`). Verify a fresh
login and renewal of an existing session through the new deployment before disabling
and deleting the old secret. Keep the Web client ID and Desktop client unchanged.
See [Google client-secret rotation](https://support.google.com/cloud/answer/6158849?hl=en).

**Cookie sealing key:** generate a new key and unique kid. Deploy them together with
`PREVIOUS_COOKIE_SEALING_KEYS={"old-kid":"old-base64url-key"}` in the private configuration.
Renewals use the new key, while each login anchor keeps its original sealing key until
expiry. Verify both an existing session's renewal and a fresh login, and retain previous
keys for the remaining anchor lifetime. Removing an old key requires affected sessions
to log in again, including sessions that have refreshed. For emergency invalidation,
remove compromised previous keys immediately; removing a key does not revoke Google's
grant. Revoke that grant separately when needed. Stateless sessions have no individual
server-side cookie denylist. Keep a protected configuration backup; a missing sealing
key can require reauthorization but does not delete the learning library.

## Backup, restore and origin changes

1. In Web Settings, download the complete learning JSON and verify the file is saved.
   Back up before replacement, account cleanup, site-data deletion or changing hostname.
   The snapshot preserves learning identity, cards, schedules and history; it does not
   contain credentials, pending transport batches or device voice/interface preferences.
2. Keep a desktop `.lexique-backup` as an independent copy. Web restore accepts JSON v1–v6
   and the desktop Stored ZIP's `snapshot.json` or `learning-snapshot.json`; embedded audio
   is ignored. Desktop Backup and restore previews Web JSON through the existing importer.
3. Import through Settings. A nonempty Web library shows counts and pending operations,
   offers a backup download plus saved-backup confirmation, and requires an explicit
   checkbox for direct overwrite. Cancel or failed validation leaves the existing library
   intact. Successful restore preserves learning history, creates new replica/dataset
   identities and clears previous transport state. Reconnect and choose the intended
   cloud dataset explicitly; keep the independent backup until convergence is checked.
4. On a new HTTPS origin, cookies, IndexedDB and SW storage are separate. Register its
   exact callback, update `PUBLIC_ORIGIN` and deploy matching assets/configuration. Sync
   or export on the old origin first; log in on the new one and pull the intended cloud
   dataset or import the saved JSON. Preserve the old origin and backup until verification.
   An image rollback alone does not migrate browser data or undo a storage schema change.

For Safari, install to the Home Screen **before** login and use that app consistently.
Safari tabs and Home Screen apps require separate storage/authorization observations;
installation is not a migration of the tab's learning library. Persistent storage and
Home Screen installation reduce some eviction risks without guaranteeing retention under
device pressure or site-data deletion. Keep independent backups and sync regularly.
WebKit documents initial copying of login cookies when adding a Home Screen app on
iOS/iPadOS 17.2, with no other local storage copied and no subsequent shared website data.
Verify this behavior on the actual OS; a copied login cookie does not transfer IndexedDB.
See [WebKit storage policy](https://webkit.org/blog/14403/updates-to-storage-policy/) and
[Safari 17.2 web-app cookies](https://webkit.org/blog/14787/webkit-features-in-safari-17-2/).

## Remaining acceptance

Real Windows ↔ Google ↔ Web convergence, native missing-audio repair, actual audible
browser French speech, mobile offline/forced-close/retry, iOS partition behavior and
hosted Workers/Docker execution remain the explicit gates in the
[acceptance matrix](evidence/issue-287/README.md). Their absence keeps #287 open.
