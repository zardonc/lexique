import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createBff } from '../src/handler.ts';
import { setup, login, callback, post, serve, environment, sealedFixtureCookie } from './fixture.mjs';

for (const headers of [
  { origin: 'https://attacker.example' }, { origin: 'null' },
  { 'sec-fetch-site': 'cross-site' }, { 'sec-fetch-site': 'same-site' },
  { 'sec-fetch-site': '' }, { 'x-lexique-csrf': '' }, { 'x-lexique-csrf': '2' },
]) {
  test(`side-effecting POST rejects CSRF headers ${JSON.stringify(headers)}`, async (t) => {
    const fixture = await setup(t);
    assert.equal((await callback(fixture, await login(fixture))).status, 302);
    const session = fixture.jar.values.get('__Host-lexique_session');
    for (const action of ['token', 'logout']) {
      const response = await post(fixture, action, headers);
      assert.equal(response.status, 403);
      assert.deepEqual(await response.json(), { error: 'csrf_rejected' });
      assert.equal(fixture.jar.values.get('__Host-lexique_session'), session);
    }
    assert.equal(fixture.idp.state.revoked.length, 0);
  });
}

test('session cookies satisfy host-prefix constraints, stay sealed, and reject tampering', async (t) => {
  const fixture = await setup(t);
  const response = await callback(fixture, await login(fixture));
  const cookies = response.headers.getSetCookie();
  for (const cookie of cookies) {
    for (const attribute of ['HttpOnly', 'Secure', 'Path=/', 'SameSite=Lax']) assert.ok(cookie.includes(attribute));
    assert.ok(!cookie.includes('Domain='));
    assert.ok(cookie.length < 4096);
  }
  const session = fixture.jar.values.get('__Host-lexique_session');
  fixture.jar.values.set('__Host-lexique_session', `${session.slice(0, -3)}XXX`);
  const denied = await post(fixture);
  assert.equal(denied.status, 401);
  assert.equal(denied.headers.getSetCookie().length, 0);
});

test('sealed OAuth cookie cannot be transplanted under the session cookie name', async (t) => {
  const fixture = await setup(t);
  await login(fixture);
  const oauth = [...fixture.jar.values].find(([name]) => name.startsWith('__Host-lexique_oauth-'));
  assert.ok(oauth);
  fixture.jar.values.set('__Host-lexique_session', oauth[1]);
  const response = await post(fixture);
  assert.equal(response.status, 401);
  assert.deepEqual(await response.json(), { error: 'invalid_cookie' });
});

test('duplicate host session cookies are rejected', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  const response = await post(fixture, 'token', { cookie: `${fixture.jar.header()}; ${fixture.jar.header()}` });
  assert.equal(response.status, 401);
});

test('a renewal cookie cannot be transplanted to another login session name', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  assert.equal((await post(fixture)).status, 200);
  const prior = fixture.jar.renewal();
  await callback(fixture, await login(fixture));
  assert.equal((await post(fixture)).status, 200);
  const name = [...fixture.jar.values.keys()].findLast((key) => key.startsWith('__Host-lexique_refresh-'));
  fixture.jar.values.set(name, prior);
  const response = await post(fixture);
  assert.equal(response.status, 401);
  assert.equal(response.headers.getSetCookie().length, 0);
});

async function restart(t, fixture, overrides) {
  const app = await serve(createBff({ ...environment, ...overrides }, {
    google: fixture.idp.metadata, insecureLoopback: true,
  }));
  t.after(app.close);
  fixture.app = app;
}

test('retained previous sealing key accepts the login anchor and seals renewals under the current kid', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  const original = fixture.jar.values.get('__Host-lexique_session');
  assert.ok(original.startsWith('v1.first.'));
  await restart(t, fixture, { COOKIE_SEALING_KID: 'second', COOKIE_SEALING_KEY: Buffer.alloc(32, 2).toString('base64url'),
    PREVIOUS_COOKIE_SEALING_KEYS: JSON.stringify({ first: environment.COOKIE_SEALING_KEY }) });
  assert.equal((await post(fixture)).status, 200);
  assert.equal(fixture.jar.values.get('__Host-lexique_session') === original, true);
  assert.ok(fixture.jar.renewal().startsWith('v1.second.'));
});

test('removing a sealing key invalidates sessions from the previous generation', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  await restart(t, fixture, { COOKIE_SEALING_KID: 'second', COOKIE_SEALING_KEY: Buffer.alloc(32, 2).toString('base64url') });
  const response = await post(fixture);
  assert.equal(response.status, 401);
  assert.equal(response.headers.getSetCookie().length, 0);
});

test('a legacy credential-bearing anchor requires a new login', async (t) => {
  const fixture = await setup(t), now = Math.floor(Date.now() / 1000);
  fixture.jar.values.set('__Host-lexique_session', await sealedFixtureCookie('__Host-lexique_session', {
    provider: 'google_drive', sub: 'learner-1', email_verified: true, refresh_token: 'legacy-refresh',
    session_id: 'legacy-session', iat: now, exp: now + 600,
  }));
  const rejected = await post(fixture);
  assert.equal(rejected.status, 401);
  assert.equal(rejected.headers.getSetCookie().length, 0);
  assert.equal((await callback(fixture, await login(fixture))).status, 302);
  assert.equal((await post(fixture)).status, 200);
});

for (const allowlist of ['', 'other-account']) {
  test(`refresh rechecks changed operator admission (${allowlist || 'missing'})`, async (t) => {
    const fixture = await setup(t);
    await callback(fixture, await login(fixture));
    await restart(t, fixture, { ALLOWED_GOOGLE_SUBS: allowlist });
    const cookies = fixture.jar.header();
    assert.equal((await post(fixture)).status, allowlist ? 403 : 503);
    assert.equal(fixture.jar.header(), cookies);
    assert.equal(fixture.idp.state.revoked.length, 1);
  });
}

test('authorization and token traffic exceed limits with 429 and retry headers', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  for (let i = 0; i < 12; i++) assert.equal((await post(fixture)).status, 200);
  const blocked = await post(fixture);
  assert.equal(blocked.status, 429);
  assert.equal(blocked.headers.get('retry-after'), '60');
  for (let i = 0; i < 8; i++) assert.equal((await login(fixture)).status, 302);
  assert.equal((await login(fixture)).status, 429);
});

test('Host and forwarded Host cannot alter a callback or same-origin CSRF decision', async (t) => {
  const fixture = await setup(t);
  const response = await fetch(`${fixture.app.url}/api/auth/google_drive/login`, {
    redirect: 'manual', headers: { host: 'attacker.example', 'x-forwarded-host': 'attacker.example' },
  });
  assert.equal(new URL(response.headers.get('location')).searchParams.get('redirect_uri'),
    'https://lexique.example/api/auth/google_drive/callback');
  const forged = await post(fixture, 'logout', { origin: 'https://attacker.example', 'x-forwarded-host': 'attacker.example' });
  assert.equal(forged.status, 403);
});

test('expired sealed session is rejected before refresh and cannot extend its lifetime', async (t) => {
  const fixture = await setup(t);
  fixture.jar.values.set('__Host-lexique_session', await sealedFixtureCookie('__Host-lexique_session', {
    provider: 'google_drive', sub: 'learner-1', email_verified: true, refresh_token: 'expired-refresh', iat: 0, exp: 1,
  }));
  const response = await post(fixture);
  assert.equal(response.status, 401);
  assert.equal(response.headers.getSetCookie().length, 0);
  assert.equal(fixture.idp.state.revoked.length, 0);
});

test('temporary OAuth cookies have an enforced ten-minute expiry', async (t) => {
  const fixture = await setup(t);
  const started = await login(fixture);
  assert.ok(started.headers.get('set-cookie').includes('Max-Age=600'));
  const name = [...fixture.jar.values.keys()].find((key) => key.startsWith('__Host-lexique_oauth-'));
  assert.ok(name);
  fixture.jar.values.set(name, await sealedFixtureCookie(name, {
    provider: 'google_drive', state: 'expired-state', code_verifier: 'expired-code', nonce: 'expired-nonce', exp: 1, consent_retry: false,
  }));
  const response = await fetch(`${fixture.app.url}/api/auth/google_drive/callback?code=fixture&state=expired-state`, {
    headers: { cookie: fixture.jar.header() }, redirect: 'manual',
  });
  assert.equal(response.status, 401);
});
