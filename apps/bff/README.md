# Private authentication BFF

The Fetch handler provides Google Drive and OneDrive login, OIDC account admission, sealed refresh sessions,
token renewal and logout. Workers Static Assets and Node 24 Docker serve the same handler and
static application on one HTTPS origin. Learning data travels directly between the browser and
the selected cloud provider; this service has no session database or file proxy.

For Microsoft configuration, personal/organization account admission, same-Application-ID desktop
interoperability and transfer policy, see [OneDrive deployment](../../docs/onedrive-web-deployment.md).

For the same-project Desktop/Web setup, current consent policy, HTTPS deployment,
rotation and backup/recovery steps, follow the [Google self-deployment guide](../../docs/google-web-self-deployment.md).
Actual provider/platform acceptance is tracked in [#287 evidence](../../docs/evidence/issue-287/README.md).

## Configuration

Create a Google OAuth **Web application** client. Register exactly
`https://your-domain.example/api/auth/google_drive/callback`, with your actual public domain.
Set `PUBLIC_ORIGIN` to that HTTPS origin without a trailing slash. The handler uses this explicit
value for callbacks, redirects and POST Origin checks, regardless of Host or forwarded headers.
For desktop and Web Drive interoperability, create both clients in the same Google Cloud project.
Enable the Drive API and request `openid email https://www.googleapis.com/auth/drive.file`.
Publish the consent screen to **In production** when ready: Google Testing-mode refresh tokens
for these scopes expire after seven days. Branding, domain and production OAuth requirements
remain operator responsibilities.

Copy [config.example.env](config.example.env) to an ignored `.env` for Docker. Configure
`ALLOWED_GOOGLE_SUBS` or `ALLOWED_GOOGLE_EMAILS` as comma- or whitespace-separated account lists.
Subjects match exactly; emails match case-insensitively and require the signed boolean
`email_verified: true`. Both lists empty means login is disabled, with a real
`allowlist_not_configured` error. The allowlist is checked again on each token refresh.

Generate a 32-byte sealing key locally:

```sh
node -e "console.log(require('node:crypto').randomBytes(32).toString('base64url'))"
```

Keep that value in deployment secrets, outside source, static assets and logs. Use a unique
`COOKIE_SEALING_KID` for each key generation. Sessions expire after `SESSION_TTL_SECONDS`
(default 30 days, configurable from 10 minutes to 90 days); refresh preserves the original expiry.
Every cookie is AES-256-GCM sealed with an HKDF-SHA256 key, a fresh 96-bit IV, and cookie name,
version and kid authenticated as AAD. Cookies have `__Host-`, HttpOnly, Secure, Path=/ and
SameSite=Lax. OAuth temporary cookies expire after ten minutes and bind provider, state,
PKCE verifier, nonce and the one-time consent retry. Cookie size is bounded below 4096 bytes.

Starting login creates a unique `session_id` in a sealed `kind: login` anchor at
`__Host-lexique_session` and binds the same ID into `__Host-lexique_oauth-<session_id>`. The anchor
contains no refresh credential. Successful callbacks write `__Host-lexique_refresh-<session_id>`
and clear only that login's temporary OAuth cookie. Renewals write the matching refresh cookie;
neither operation changes the anchor. Requests require the valid anchor plus its matching credential cookie and
provider. During reauthorization, the anchor can retain one previous session ID and its
credential until the new login completes. A late callback cannot restore a signed-out
anchor, interrupt a newer pending login, or overwrite that login's credential.
Cookie names remain authenticated by the sealing AAD.
Starting login removes unrelated renewal and temporary OAuth cookies; logout clears all presented renewal
and temporary cookies and the anchor. An unfinished temporary OAuth cookie expires after ten
minutes. All error responses leave cookies unchanged
and retain their real HTTP error; an older failure cannot delete a newer login or a
successful concurrent renewal.
An authorization started before the transaction-cookie upgrade still has the legacy
`__Host-lexique_oauth` name. Its callback returns `403 invalid_oauth_cookie`; start login
again to obtain a transaction cookie. The legacy cookie expires within ten minutes.
The Web client serializes token requests across same-origin tabs with a per-provider
Web Lock held through response processing, so rotating refresh tokens are used in order.
Access tokens and page-local request deduplication remain in memory.
Existing credential-bearing anchors without `kind: login`, or sessions whose credential
rotated into the previous shared renewal cookie, require login again. Older application
versions reject the new anchor; application rollback requires a new login and does not
change local learning data.

For graceful key rotation, set the new key/kid and put the previous key in the optional
`PREVIOUS_COOKIE_SEALING_KEYS` JSON object keyed by its previous kid. Renewals use the current
key, while the login anchor keeps its original key until expiry. Retain previous keys for the
remaining anchor lifetime; removing an entry requires affected sessions to log in again.
For emergency revocation remove old entries immediately; individual session revocation requires
revoking the Google grant. Zero-database sessions do not support a server-side session denylist.

## API

| Route | Behavior |
| --- | --- |
| `GET /api/auth/providers` | `{ providers: [{ provider, client_id_hint, login_enabled }] }`; configured Google Drive and OneDrive are listed with masked public identifiers. |
| `GET /api/auth/google_drive/login` | Redirect to Google with PKCE S256, nonce, state and offline access. |
| `GET /api/auth/google_drive/callback` | Validate state, OIDC RS256 signature, issuer, audience, expiry, nonce and admission, then redirect to `/`. Missing first-session refresh token triggers `prompt=consent` once. |
| `POST /api/auth/google_drive/token` | Return `{ access_token, expires_in, sub, email? }` and write the sealed renewal cookie; preserve the login anchor. |
| `GET /api/auth/google_drive/session` | Return the admitted `{ provider, sub, email }` without refreshing or disclosing tokens; no-store and no cookie changes on failure. |
| `POST /api/auth/google_drive/logout` | Best-effort remote revocation, clear OAuth, login and renewal cookies, return 204. |
| `/api/auth/onedrive/{login,callback,token,session,logout}` | Same methods and control-plane contract as Google; confidential `/common` authorization, tenant-scoped signature/admission, sealed refresh rotation and local logout. |

All POST API requests require exact `Origin: PUBLIC_ORIGIN`, `Sec-Fetch-Site: same-origin`
and `X-Lexique-CSRF: 1`. Cross-origin CORS access is disabled. Responses are `no-store`.
The browser must hold short-lived access tokens only in memory. Client secrets and refresh
tokens never appear in JSON, redirects or diagnostic logs. Rejected identities trigger
best-effort credential revocation and cookie deletion. Temporary provider outages return 503
and preserve an existing session for retry. Logout completes locally even if revocation fails.

Authorization login/callback traffic shares a 10-per-minute IP budget; refresh has separate
12-per-minute IP and provider/subject budgets. Excess requests receive 429 and Retry-After.
Docker uses bounded process-memory counters and the socket peer address; a reverse proxy shares
its IP budget. Workers uses the required rate-limit bindings and the trusted edge client IP.
Workers limits are per Cloudflare location; configure WAF rules for additional perimeter limits.

## Workers

```sh
pnpm install --frozen-lockfile
pnpm bff:build
pnpm --filter @lexique/bff exec wrangler secret put GOOGLE_CLIENT_ID
pnpm --filter @lexique/bff exec wrangler secret put GOOGLE_CLIENT_SECRET
pnpm --filter @lexique/bff exec wrangler secret put COOKIE_SEALING_KEY
pnpm --filter @lexique/bff exec wrangler secret put ALLOWED_GOOGLE_SUBS
pnpm bff:deploy:worker
```

Update `PUBLIC_ORIGIN` in [wrangler.toml](wrangler.toml) and configure your matching custom domain.
Optional allowlisted emails, previous keys and extra connect origins can also be deployment secrets.
Both rate namespaces must be unique within your Cloudflare account. `run_worker_first = true`
ensures security headers and API routing also apply to assets. Wrangler's build command compiles
the locked shared WASM and production Web entry; `assets.directory` points to
`apps/desktop/dist-web`, including the Service Worker and app manifest.

## Docker

```sh
docker compose -f apps/bff/docker-compose.yml up --build -d
```

Configure your HTTPS reverse proxy to serve your public domain and forward all routes to
`127.0.0.1:8080`. The container runs unprivileged and needs no writable volume. Mount the
assembled Web build read-only at `/srv/static`, or set `WEB_STATIC_DIR` to another mounted directory.
The multi-stage Dockerfile builds the pinned Rust WASM and production Web assets into the image.
Keep credentials outside that directory. For direct local Node execution after `pnpm bff:build`,
`pnpm bff:start` uses `WEB_STATIC_DIR` or `apps/desktop/dist-web`.
Plain HTTP local smoke checks manually transport cookies; real browser login requires HTTPS.

Static HTML, scripts, styles and WASM receive strict CSP, HSTS, nosniff and no-referrer headers.
The CSP permits WebAssembly and same-origin resources plus Google Drive, Microsoft Graph and
OneDrive download domains. `EXTRA_CONNECT_SRC` may append space- or comma-separated HTTPS
origins for custom enterprise domains; it cannot inject CSP directives or enable other schemes.

## Verification

The Web shell caches only its exact same-origin HTML, JS, CSS, WASM and font build allowlist.
Authentication routes, tokens and cloud learning files are never cached. A waiting Service Worker
requires a user click; the update button waits for saved edits and an empty outbox. Other tabs keep
their drafts when the worker activates. IndexedDB remains the durable source of pending operations.
Offline reopen and rating work after the initial successful precache. Storage is best-effort unless
the browser reports persistent permission; site-data deletion still removes the library. On Safari,
add to the Home Screen before signing in and use that app's separate storage consistently.

```sh
pnpm bff:lint
pnpm bff:typecheck
pnpm bff:build
pnpm bff:test
pnpm --filter @lexique/bff exec wrangler deploy --dry-run
docker build --tag lexique-bff-ci --file apps/bff/Dockerfile .
pnpm --filter @lexique/bff test:docker
```

The public HTTP tests use an actual loopback OAuth server, RSA-signed ID tokens and cookie
round trips. Both deployment wrappers exercise authorization and static WASM. The separate
Docker test starts and removes its own container; CI runs it on Node 24 and Docker.

Local fixture tests do not prove real Google account consent, hosted Workers deployment,
mobile browser cookie behavior or Docker availability on a given machine. Retain those
acceptance gates for the assembled app in #287/#294.

## Protocol and runtime references

Protocol validation uses pinned MIT-licensed [oauth4webapi 3.8.9](https://github.com/panva/oauth4webapi)
and its maintained [OIDC example](https://github.com/panva/oauth4webapi/blob/main/examples/oidc.ts).
The implementation explicitly calls application-level signature validation in addition to
the library's claim checks. Dependency license text is included in the Docker image.

- [Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)
- [Google server-side OAuth](https://developers.google.com/identity/protocols/oauth2/web-server)
- [Workers Static Assets binding](https://developers.cloudflare.com/workers/static-assets/binding)
- [Workers rate-limit binding](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit)
- [Node 24 HTTP](https://nodejs.org/docs/latest-v24.x/api/http.html)
- [MIT license](https://github.com/panva/oauth4webapi/blob/main/LICENSE.md)
