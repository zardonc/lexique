import assert from 'node:assert/strict';
import { test } from 'node:test';
import { microsoftSetup, login, callback, post, publicOrigin } from './fixture.mjs';

test('personal Microsoft account uses confidential PKCE, rotates sealed refresh tokens and logs out', async (t) => {
  const fixture = await microsoftSetup(t);
  const started = await login(fixture);
  assert.equal(started.status, 302);
  const url = new URL(started.headers.get('location'));
  assert.equal(url.searchParams.get('redirect_uri'), `${publicOrigin}/api/auth/onedrive/callback`);
  assert.equal(url.searchParams.get('scope'), 'openid profile email offline_access https://graph.microsoft.com/Files.ReadWrite.AppFolder');
  assert.equal(url.searchParams.get('code_challenge_method'), 'S256');
  assert.equal((await callback(fixture, started)).status, 302);
  const sealed = fixture.jar.values.get('__Host-lexique_session');
  assert.ok(sealed && !sealed.includes('refresh-'));
  const renewed = await post(fixture); assert.equal(renewed.status, 200);
  assert.equal((await renewed.json()).sub, fixture.subject);
  assert.equal(fixture.jar.values.get('__Host-lexique_session') === sealed, true);
  const rotated = fixture.jar.values.get('__Host-lexique_refresh');
  assert.ok(rotated);
  assert.equal((await post(fixture)).status, 200);
  assert.equal(fixture.jar.values.get('__Host-lexique_refresh') !== rotated, true);
  assert.equal((await post(fixture, 'logout')).status, 204);
  assert.equal(fixture.jar.values.size, 0);
  assert.equal((await post(fixture)).status, 401);
});

test('Microsoft denies unconfigured admission and unverified email-only identities', async (t) => {
  const empty = await microsoftSetup(t, { env: { ALLOWED_MICROSOFT_SUBS: '' } });
  assert.equal((await login(empty)).status, 503);
  const email = await microsoftSetup(t, { env: { ALLOWED_MICROSOFT_SUBS: '', ALLOWED_MICROSOFT_EMAILS: 'learner@example.com' } });
  assert.equal((await callback(email, await login(email))).status, 403);
  const admitted = await microsoftSetup(t, { claims: { email_verified: true },
    env: { ALLOWED_MICROSOFT_SUBS: '', ALLOWED_MICROSOFT_EMAILS: 'LEARNER@example.com' } });
  assert.equal((await callback(admitted, await login(admitted))).status, 302);
});

test('Microsoft checks tenant issuer, signature, nonce and audience before sub admission', async (t) => {
  for (const claims of [{ tid: '../common' }, { iss: 'https://attacker.example/tenant/v2.0' },
    { aud: 'different-application' }, { nonce: 'different-session' }, { exp: 1 }]) {
    const fixture = await microsoftSetup(t, { claims });
    assert.equal((await callback(fixture, await login(fixture))).status, 403);
  }
  const bad = await microsoftSetup(t); bad.idp.state.fault = 'signature';
  assert.equal((await callback(bad, await login(bad))).status, 403);
});

test('Microsoft refresh cannot move accounts and shares CSRF, rate and outage handling', async (t) => {
  const fixture = await microsoftSetup(t);
  assert.equal((await callback(fixture, await login(fixture))).status, 302);
  assert.equal((await post(fixture, 'token', { origin: 'https://other.example' })).status, 403);
  fixture.idp.state.unavailable = true;
  assert.equal((await post(fixture)).status, 503);
  assert.ok(fixture.jar.values.has('__Host-lexique_session'));
  fixture.idp.state.unavailable = false;
  fixture.idp.state.refreshClaims = { tid: fixture.idp.state.claims.tid, sub: 'other-learner' };
  assert.equal((await post(fixture)).status, 403);
  assert.equal(fixture.jar.values.size, 0);
  const limited = await microsoftSetup(t, { dependencies: { rateLimit: async () => false } });
  assert.equal((await login(limited)).status, 429);
});

test('Microsoft session is isolated from Google and provider hints disclose no secret', async (t) => {
  const fixture = await microsoftSetup(t);
  assert.equal((await callback(fixture, await login(fixture))).status, 302);
  const google = await fetch(`${fixture.app.url}/api/auth/google_drive/session`, { headers: { cookie: fixture.jar.header() } });
  assert.equal(google.status, 401);
  const response = await fetch(`${fixture.app.url}/api/auth/providers`);
  const body = await response.text(); assert.ok(!body.includes('synthetic-secret'));
  assert.ok(!body.includes(fixture.idp.state.clientId));
  assert.ok(body.includes('onedrive'));
  for (const host of ['*.files.1drv.com', '*.1drv.com', '*.sharepoint.com']) assert.ok(response.headers.get('content-security-policy').includes(host));
});

test('Microsoft subject admission and signing keys are scoped to their tenant issuer', async (t) => {
  const unscoped = await microsoftSetup(t, { env: { ALLOWED_MICROSOFT_SUBS: 'learner-1' } });
  assert.equal((await callback(unscoped, await login(unscoped))).status, 403);
  const foreignKey = await microsoftSetup(t); foreignKey.idp.state.jwkIssuer = 'https://login.microsoftonline.com/other/v2.0';
  assert.equal((await callback(foreignKey, await login(foreignKey))).status, 403);
});
