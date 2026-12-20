# Google deployment and acceptance (#287)

Date: 2026-12-20. [Issue #287](https://github.com/zardonc/lexique/issues/287) remains open:
the deployment/recovery guide and local checks are complete; real service and device gates
below are blocked. Follow the [self-deployment guide](../../google-web-self-deployment.md).

## Source, build and environment

The prepared checkout was clean and matched integration commit
`5527edb58638aa83d412b0203439642063beecaa`, tree
`ef4022a3cc72901020c8fbf4f1084358e484e6cc`. The checks below built that runtime source;
this ticket changes documentation only. The final ticket commit/tree and integration
ancestry are recorded in the external `issue-287.md` handoff.

Owning checkout: `C:/Users/inthe/.t3/worktrees/lexique/t3-c9ab058e-a5057beaabe0d4a8`.
Raw logs, synthetic smoke script, browser artifacts and `artifacts.json` remain under
its ignored `target/issue-287/`. Shared receipt:
`C:/Users/inthe/.t3/scratch/lexique-spec-276/issue-287.md`.

| Identity | Observed value |
| --- | --- |
| OS / shell | Windows 11 Home x64, 10.0.26300; PowerShell 7 |
| Toolchain | Node 26.13.1, pnpm 11.25.0, pinned Cargo/Rust 1.99.1 |
| Browser | Installed Edge 159.0.4402.72, automated desktop Chromium |
| Build | Locked release WASM + production Vite Web/SW + emitted Node/Worker BFF bundles |
| WASM | 4,551,899 raw bytes; 952,942 gzip bytes; 358,400-byte design target remains unmet |
| Local deployment | Emitted Node bundle, HTTP loopback port 1464, synthetic configuration; no provider calls |
| Browser deployment | Existing production PWA server, HTTP loopback port 1463, real IndexedDB/WASM/SW, simulated Google/BFF identity |
| Workers | Wrangler 4.176.0 dry-run, 37 assets and ASSETS/AUTH_LIMIT/TOKEN_LIMIT bindings; no hosted version |
| Google account/project | No authorized account or private Desktop/Web configuration supplied to this task; no actual project or provider test |
| Hosted Docker/mobile | Docker CLI unavailable; no hosted Docker endpoint, authorized Cloudflare zone or physical mobile test device supplied |
| Native resource inspection | An older Windows executable was already running; available primary release executable dated 2026-12-18. Neither is established as this source, and neither was operated or stopped. |

The environment had no Google/Cloudflare/Lexique deployment variable names configured.
Inspection did not read credential stores, private AI configuration, browser profiles or
the running application's data. Tool absence alone does not prove an account cannot exist;
the task had no authorized account/device/hosted resource to use.

## Automated and local deployment observations

| Command | Exit / actual result | Evidence under `target/issue-287/` |
| --- | --- | --- |
| `pnpm install --frozen-lockfile` | 0; pinned dependencies, lockfiles unchanged | `install.log` |
| `pnpm bff:build` with pinned Cargo first on PATH | 0; actual WASM/Web/SW/Node/Worker build | `build.log`, `artifacts.json` |
| `pnpm --filter @lexique/bff exec node --test --test-timeout=60000 test/deployment.test.mjs` | 0; 12 passed, actual loopback Node/Worker wrappers and WebAssembly, synthetic OIDC and Worker bindings | `deployment-tests.log` |
| `node target/issue-287/compiled-node-smoke.mjs` | 0; emitted bundle serves actual HTML/SW/manifest/icon/WASM; WASM instantiated with no host imports; missing allowlist returns login disabled and 503 `allowlist_not_configured` | `compiled-node-smoke.log`, retained script |
| `pnpm --filter @lexique/desktop exec playwright test --config playwright.web.config.ts pwa.spec.ts --grep 'production BFF PWA reopens' --output ../../target/issue-287/production-browser` | 0; 1 passed, 6.1s, actual offline reopen/rating persistence/undo eligibility and automatic online retry | `production-browser.log`, `production-browser/` |
| `pnpm --filter @lexique/bff exec wrangler deploy --dry-run --outdir ../../target/issue-287/worker-dry-run` | 0; production build, assets and required bindings assembled | `worker-dry-run.log`, `worker-dry-run/` |
| `pnpm test:docs` | 0; 672 documents, 5,235 local links, no problems | `docs.log`; final rerun in receipt |

The browser command used `WEB_PRODUCTION=1`, `WEB_BFF=1`, `WEB_PORT=1463` and
`PLAYWRIGHT_EXECUTABLE_PATH=C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe`.
Playwright owned its server and temporary browser context. The compiled-bundle smoke
started and stopped only its child Node process. Tests use synthetic learning data.
Worker-wrapper execution and dry-run do not establish hosted Cloudflare execution;
HTTP loopback does not establish HTTPS OAuth or Docker container execution.

Final documentation/link and whitespace checks are recorded in the external receipt.
Frontend/BFF lint and typecheck are inherited from #286's exact source; this ticket
changes no code. No new Rust/native tests or runner changes were introduced. Full
combined suites and native SQLite exchange verification remain integration-owned,
with separate compilation and the unchanged hard 60-second Rust execution limit.

## Inherited evidence

| Ticket / tested source | Evidence that can be retained | Boundary |
| --- | --- | --- |
| #286, `5527edb5` (same runtime source) | 23 selected Web cases, 4 strengthened device cases, 2 production PWA cases and 58 BFF cases; lint/typecheck/build/docs | Selections overlap; not a full-suite pass. Google identity/transport and Worker bindings use synthetic boundaries. |
| #286, `5527edb5` | Mixed Google selection: **9 passed, 1 unexpected-navigation failure**; isolated unchanged-source token/account case passed | The isolated pass does not erase the combined failure. Final combined verification remains pending. |
| #285, `7537bb96` | All 27 Google cases; 55 selected browser passes, 2 skips; native shared-importer format exchange | Earlier integrated source, simulated Drive. Not current native SQLite/GUI or physical provider acceptance. |
| #283, `5336f6df` | Eight speech-gating cases and production recognition/listening rating/reload/undo | Controlled speech events prove admission logic, not audible output or mobile voice availability. |
| #282, `8b939b94` | Browser JSON/native preview/recoverable-switch fixture evidence | Earlier build; does not establish current native SQLite exchange or device interoperability. |

Prior user-reported Google acceptance and released desktop binaries retain their own
source/build identity. They do not establish this runtime source's Google M6 readiness.

## Actual service and platform matrix

Use an explicitly authorized Google test account, both OAuth clients in the same project,
one new synthetic dataset, two distinct replicas, and independent backups. Set desktop
daily limits to admit the planned cards; install the supported Supertonic 3 resource before
audio tests. Record exact Git SHA, application build, Worker version or image digest,
origin, browser/system version, private provider label and sanitized observations.
Account subjects/emails, tokens, cookies and callback queries are excluded from shared
evidence. Every row needs expected and observed states; `blocked` is not a passing result.

| Case / procedure | Expected state to compare on Windows and Web | Actual observation / status |
| --- | --- | --- |
| HTTPS and fresh Google consent | All assets/API share one HTTPS origin; exact registered callback completes; intended account admitted, unallowlisted account refused | **Blocked:** no authorized hosted origin/account. Local Node/wrapper/dry-run results above only. |
| Desktop → Web vocabulary and grammar | Create/edit synthetic vocabulary and grammar, sync both directions; text, stable identities and grammar question/answer card agree | **Blocked:** no real-account two-client exchange on this build. |
| Web → desktop vocabulary and grammar | Create/edit on Web, sync to desktop and back; one stable record/card identity, no duplicate or lost content | **Blocked:** same account/native build resources missing. |
| Shared categories | Assign vocabulary and grammar to synthetic categories; edit/delete and sync; memberships and deletion barriers agree | **Blocked:** real bidirectional observation absent. |
| Web-created dual cards | Recognition and listening cards reach desktop with their IDs and progress retained; returning to Web does not reset either schedule | **Blocked:** native/provider exchange absent. |
| Rating, quota and undo | Rate recognition/grammar cards on each side; original requests, schedules, learning-day usage and history agree; latest valid undo restores before-state and quota once across reopen/sync | **Blocked:** real two-client observation absent; local persistence automation passed. |
| Note content conflict (`note_content`) | Edit the same note differently while disconnected; both branches remain visible, resolve once, sync the chosen/merged content to both replicas | **Blocked:** actual offline two-client conflict not exercised. |
| Headword identity conflict (`headword_merge`) | Create the same normalized headword independently; one canonical identity/alias after resolution, dual-card/history preservation checked | **Blocked:** actual offline two-client conflict not exercised. |
| Category rename conflict (`category_rename`) | Rename one shared category differently offline; both branches retained, chosen name and memberships converge | **Blocked:** actual offline two-client conflict not exercised. |
| Card progress conflict (`card_progress`) | Rate one card on both disconnected replicas; preserve both original schedules/history, choose a branch, converge and verify usage/latest-undo rules | **Blocked:** actual offline two-client conflict not exercised. |
| Desktop demand audio repair | With quota and installed offline Supertonic 3, Web-created listening card enters the existing preparation/repair path when demanded; actual audio plays, saved progress is unchanged | **Blocked:** no current native GUI/resource/provider observation. Older running app was preserved. |
| Actual browser French playback | Select an available French voice and play manually; current utterance actually starts and is audible before rating becomes available; cancellation/error clears eligibility; rate/reopen/undo preserves history | **Blocked:** audible playback not observed. Controlled `onstart` evidence belongs to #283. |
| Android browser offline reopen | On a real device, warm production cache, disable network, close/reopen and rate; saved content/history survive, no successful cloud claim offline | **Blocked:** no physical Android browser supplied. Desktop Chromium result is separate. |
| Mobile confirmation then force-close | After the app confirms a save/rating transaction, force-close the browser/app, reopen offline, compare original state and pending work | **Blocked:** no physical mobile lifecycle observation. |
| Mobile online retry | Reconnect after confirmed offline operations; frozen batch resumes, pending work reaches zero, Windows sees exactly one applied rating and complete history | **Blocked:** no mobile/real-provider observation. Local automatic retry passed. |
| iOS Safari tab | Record iOS/Safari version; use a normal tab, observe guidance, storage status, offline reopen, forced-close and retry | **Blocked:** no iOS device. |
| iOS Home Screen app and partitions | Install before login; record standalone launch, separate library/session behavior, login/pull, offline/force-close/retry; compare tab and app directly, including any initial cookie transfer behavior for that OS | **Blocked:** no iOS device; no storage/cookie partition assumption promoted to a result. |
| Real key rotation and recovery | Existing/new sessions work across planned Web-secret and cookie-key rotation; failed/expired authorization preserves local data; backup/import and origin migration recover synthetic learning | **Blocked:** no authorized hosted sessions. Local rotation contracts remain inherited automation. |

Google's current policy and WebKit storage documentation were checked for the runbook;
policy statements do not replace these actual observations. Missing resources leave
**#287 open**. M6 Google readiness, Docker/hosted/mobile admission, actual audio and
the WASM size target remain unresolved. M5 desktop release, macOS/other architectures,
signing/notarization and other formal release gates remain independent.
