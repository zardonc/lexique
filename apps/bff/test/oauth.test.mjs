import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setup, login, callback, post, publicOrigin } from './fixture.mjs';

test('authorized learner completes PKCE login, rotates refresh cookies, and logs out', async (t) => {
  const fixture = await setup(t);
  const started = await login(fixture);
  assert.equal(started.status, 302);
  const url = new URL(started.headers.get('location'));
  assert.equal(url.searchParams.get('redirect_uri'), `${publicOrigin}/api/auth/google_drive/callback`);
  assert.equal(url.searchParams.get('access_type'), 'offline');
  assert.equal(url.searchParams.get('code_challenge_method'), 'S256');
  assert.ok(url.searchParams.get('state').length >= 22);
  assert.ok(url.searchParams.get('nonce').length >= 22);
  const completed = await callback(fixture, started);
  assert.equal(completed.status, 302);
  assert.equal(completed.headers.get('location'), `${publicOrigin}/`);
  assert.equal([...fixture.jar.values.keys()].some((name) => name.startsWith('__Host-lexique_oauth')), false);
  const cookie = fixture.jar.values.get('__Host-lexique_session');
  assert.ok(cookie && !cookie.includes('refresh-'));
  const renewed = await post(fixture);
  assert.equal(renewed.status, 200);
  assert.equal(renewed.headers.get('cache-control'), 'no-store');
  assert.deepEqual(await renewed.json(), { access_token: 'renewed-fixture', expires_in: 3600, sub: 'learner-1', email: 'learner@example.com' });
  assert.equal(fixture.jar.values.get('__Host-lexique_session') === cookie, true);
  assert.ok(fixture.jar.renewal());
  assert.equal((await post(fixture)).status, 200);
  const logout = await post(fixture, 'logout');
  assert.equal(logout.status, 204);
  assert.equal(fixture.jar.values.size, 0);
  assert.equal((await post(fixture)).status, 401);
  assert.equal(fixture.idp.state.revoked.length, 1);
});

test('provider response without a usable access-token lifetime is rejected and revoked', async (t) => {
  const fixture = await setup(t);
  assert.equal((await callback(fixture, await login(fixture))).status, 302);
  fixture.idp.state.omitExpiry = true;
  const cookies = fixture.jar.header();
  const response = await post(fixture);
  assert.equal(response.status, 502);
  assert.deepEqual(await response.json(), { error: 'invalid_provider_response' });
  assert.equal(fixture.jar.header(), cookies);
  assert.equal(response.headers.getSetCookie().length, 0);
  assert.equal(fixture.idp.state.revoked.length, 1);
});

test('temporary provider outage remains visible and preserves the existing session for retry', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  const cookie = fixture.jar.values.get('__Host-lexique_session');
  fixture.idp.state.unavailable = true;
  const response = await post(fixture);
  assert.equal(response.status, 503);
  assert.deepEqual(await response.json(), { error: 'provider_unavailable' });
  assert.equal(fixture.jar.values.get('__Host-lexique_session'), cookie);
  fixture.idp.state.unavailable = false;
  assert.equal((await post(fixture)).status, 200);
  assert.equal(fixture.idp.state.revoked.length, 0);
});

test('interrupted provider response preserves the session and reports an unavailable provider', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  const cookie = fixture.jar.values.get('__Host-lexique_session');
  fixture.idp.state.truncatedResponse = true;
  const response = await post(fixture);
  assert.equal(response.status, 503);
  assert.deepEqual(await response.json(), { error: 'provider_unavailable' });
  assert.equal(fixture.jar.values.get('__Host-lexique_session'), cookie);
  fixture.idp.state.truncatedResponse = false;
  assert.equal((await post(fixture)).status, 200);
});

for (const [name, claims, fault, status] of [
  ['different refresh subject', { sub: 'other-account' }, null, 403],
  ['expired refresh identity', { exp: 1 }, null, 401],
  ['invalid refresh signature', {}, 'signature', 401],
]) {
  test(`refresh rejects ${name} and revokes the rotated credential`, async (t) => {
    const fixture = await setup(t);
    await callback(fixture, await login(fixture));
    fixture.idp.state.refreshClaims = claims;
    fixture.idp.state.fault = fault;
    const cookies = fixture.jar.header();
    const response = await post(fixture);
    assert.equal(response.status, status);
    assert.equal(fixture.jar.header(), cookies);
    assert.equal(response.headers.getSetCookie().length, 0);
    assert.equal(fixture.idp.state.revoked.length, 1);
  });
}

test('revoked refresh credential returns a real error without changing login cookies', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  fixture.idp.state.rejectRefresh = true;
  const cookies = fixture.jar.header();
  const response = await post(fixture);
  assert.equal(response.status, 401);
  assert.deepEqual(await response.json(), { error: 'refresh_failed' });
  assert.equal(fixture.jar.header(), cookies);
  assert.equal(response.headers.getSetCookie().length, 0);
});

test('logout clears cookies when remote revocation is temporarily unavailable', async (t) => {
  const fixture = await setup(t);
  await callback(fixture, await login(fixture));
  fixture.idp.state.unavailable = true;
  assert.equal((await post(fixture, 'logout')).status, 204);
  assert.equal(fixture.jar.values.size, 0);
});

for (const phase of ['login', 'refresh']) {
  test(`oversized ${phase} credential is refused and revoked before a session cookie is issued`, async (t) => {
    const fixture = await setup(t);
    if (phase === 'refresh') await callback(fixture, await login(fixture));
    fixture.idp.state.largeRefresh = true;
    const started = phase === 'login' ? await login(fixture) : undefined;
    const cookies = fixture.jar.header();
    const response = phase === 'login' ? await callback(fixture, started) : await post(fixture);
    assert.equal(response.status, 502);
    assert.deepEqual(await response.json(), { error: 'session_cookie_too_large' });
    assert.equal(fixture.jar.header(), cookies);
    assert.equal(response.headers.getSetCookie().length, 0);
    assert.equal(fixture.idp.state.revoked.length, 1);
  });
}
