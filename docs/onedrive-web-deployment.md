# OneDrive desktop and Web deployment

The [#294 integration evidence](evidence/issue-294/README.md) separates local browser/
SQLite checks from real Microsoft authorization and physical device acceptance. Both
protected rejoin choices and corrupt-checkpoint recovery have local fixtures using
simulated Graph HTTP. Use the [retirement and recovery guide](cloud-retirement-and-recovery.md)
for expected results, paused deletion, independent backup and failure recovery. Real
application-folder convergence, provider deletion/recovery, hosted HTTPS and mobile
observations remain required; #294 stays open.

The Web client and desktop client use the same Microsoft Entra **Application (client) ID** to reach the same application folder. The desktop uses a public PKCE flow; the BFF uses a confidential PKCE flow. All browser learning files travel directly to Microsoft Graph. The BFF handles authorization and sealed refresh sessions only.

## Register both platforms in one application

Current Microsoft documentation checked on December 20, 2026 describes adding platform configurations to an existing registration, with separate Web and Mobile/Desktop redirect types. Its [platform configuration instructions](https://learn.microsoft.com/en-us/entra/identity-platform/how-to-add-redirect-uri), [redirect URI rules](https://learn.microsoft.com/en-us/entra/identity-platform/reply-url), and [public versus confidential client rules](https://learn.microsoft.com/en-us/entra/identity-platform/msal-client-applications) support this configuration: the client ID belongs to one registration; credential handling and redirect type belong to the respective client platform. This verifies the documented configuration, without claiming a real authorization run.

1. Register an application with **Accounts in any organizational directory and personal Microsoft accounts** (`AzureADandPersonalMicrosoftAccount`). This permits the `/common` authority used by both clients. A single-tenant registration will not meet this deployment's organization-plus-personal requirement. See Microsoft's [supported account types](https://learn.microsoft.com/en-us/entra/identity-platform/supported-accounts-validation).
2. Add a **Mobile and desktop applications** redirect `http://localhost/oauth/callback` for the desktop's loopback listener. Microsoft permits loopback port differences for localhost redirects. Enable the public client configuration required for the desktop flow. Supply only the Application ID to the desktop settings; a secret must never be packaged or entered there.
3. Add a **Web** redirect `https://your-domain.example/api/auth/onedrive/callback`, matching the BFF's `PUBLIC_ORIGIN` exactly. The callback belongs to the BFF; do not register it as a SPA redirect. Create a client secret and store it only in the server's deployment secret store.
4. Add Microsoft Graph delegated `Files.ReadWrite.AppFolder`. The flow also requests `openid profile email offline_access`. Organization consent and tenant policies may require administrator approval; personal accounts must have provisioned OneDrive storage. No application permission or broad Drive access is requested.

## Configure and admit accounts

Use the existing [BFF deployment instructions](../apps/bff/README.md) and [environment example](../apps/bff/config.example.env). Set `MICROSOFT_CLIENT_ID`, `MICROSOFT_CLIENT_SECRET`, `PUBLIC_ORIGIN`, the cookie sealing key/kid, and at least one Microsoft allowlist. Workers accepts the same bindings as the Node/Docker handler; keep secrets in deployment bindings or an ignored server environment file. Never use `VITE_*` for credentials.

`ALLOWED_MICROSOFT_SUBS` contains comma- or whitespace-separated **`tid:sub`** identities from a validated ID token. The tenant prefix is required because Microsoft subjects are tenant scoped. For personal accounts, `tid` is `9188040d-6c67-4c5b-b112-36a304b66dad`; `sub` remains application scoped. `ALLOWED_MICROSOFT_EMAILS` matches case-insensitively only when the signed token also contains boolean `email_verified: true`. Microsoft tokens may omit this claim or email, especially for personal accounts; use subject admission in that case. Display names and `preferred_username` never grant access. Empty allowlists deny login. Obtain the subject through an operator-controlled validated OIDC flow, rather than granting access to an unverified decoded JWT.

The BFF validates the fixed Microsoft authority's dynamic issuer by substituting UUID `tid` into `{tenantid}`, then checks RS256 signature, signing-key issuer, audience, expiry, nonce and state before admission. Unverified `tid` only selects a fixed-authority tenant; it never selects an arbitrary network host. Microsoft documents [tenant-independent issuer and signing-key validation](https://learn.microsoft.com/en-us/entra/identity-platform/access-tokens) and [personal-account claim differences](https://learn.microsoft.com/en-us/entra/identity-platform/id-token-claims-reference).

Refresh tokens remain in provider-specific sealed HttpOnly cookies. Rotation rewrites the cookie; identity changes and revoked admission fail closed. CSRF, request limits and expiry use the existing Google contract. Logout clears this application's cookies, browser token memory and persisted upload capabilities; Microsoft supplies no per-token revocation endpoint here. It does not sign the user out of every Microsoft application. Follow the existing sealing-key rotation procedure for emergency local session invalidation.

## Connect, diagnose and change cloud

In Web Settings, select **OneDrive**, sign in, then load the cloud datasets. Existing libraries use the shared merge/replace onboarding and conflict UI. Nonempty replacement requires the existing downloaded backup confirmation. Automatic synchronization uses the same engine and schedule as Google.

If a desktop library is absent, compare the signed-in account and the Application ID on both devices. The Web UI displays a masked server Application ID and accepts the desktop's public ID for comparison without storing it. A mismatch explains how to configure the BFF with the desktop's ID and sign in again. Different application registrations have isolated approots even for the same account: creating a second registration does not expose the first application's data. The masked comparison is a diagnostic aid; verify the complete public ID in server configuration when the visible parts match.

To change cloud, choose **Disconnect and keep learning**, then select the next provider and explicitly create/merge its dataset. Learning records, cards, complete history, ratings, undo and retained quotas remain local. Remote caches, frozen transfer metadata and upload session handles are cleared. There is one active target; this action does not delete or migrate the old cloud's files automatically.

## Direct transfers and evidence

Graph metadata calls carry a short-lived token held only in module memory. Downloads read `@microsoft.graph.downloadUrl` first, then fetch actual bytes without Authorization; the browser does not follow a bearer-authenticated `/content` redirect. Upload sessions use immutable `fail` behavior and actual-byte readback. Large fragments are 320 KiB aligned, with URL, expiry, digest and missing ranges durably stored for restart. These URLs are temporary credentials: logout/disconnect clears them, and they never enter learning backups or logs.

The BFF CSP permits `https://graph.microsoft.com`, `https://*.files.1drv.com`, `https://*.1drv.com`, and `https://*.sharepoint.com`. If the selected OneDrive deployment returns another transfer origin, add its exact HTTPS origin to server `EXTRA_CONNECT_SRC`. Paths, credentials and wildcards are rejected for this extension; do not weaken the whole policy. See Microsoft's [JavaScript download guidance](https://learn.microsoft.com/en-us/graph/api/driveitem-get-content) and [upload session contract](https://learn.microsoft.com/en-us/graph/api/driveitem-createuploadsession).

The #290 automation uses actual Edge, IndexedDB, shared WASM and production BFF/CSP, with simulated Graph and OIDC boundaries. It verifies native-format roundtrip, two Web replicas, same-card conflicts, explicit cross-cloud history preservation, refresh rotation, network failures, missing ranges and actual browser crash/resume. These checks unlock #291 code development. Real Microsoft authorization, same-ID desktop↔Web approot convergence, physical Windows UI and real cross-cloud accounts remain pending #294; see [verification](verification.md). Neither compilation nor these simulations provide that acceptance.
