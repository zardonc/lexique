import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setup, login, callback, post } from './fixture.mjs';

for (const [name, claims, fault] of [
  ['untrusted signature', {}, 'signature'],
  ['different issuer', { iss: 'https://attacker.example' }],
  ['different audience', { aud: 'other-client' }],
  ['expired token', { exp: 1 }],
  ['different nonce', { nonce: 'other-authorization' }],
  ['missing subject', { sub: '' }],
]) {
  test(`login rejects ${name} and revokes issued credentials`, async (t) => {
    const fixture = await setup(t);
    fixture.idp.state.claims = claims;
    fixture.idp.state.fault = fault;
    const started = await login(fixture), cookies = fixture.jar.header();
    const response = await callback(fixture, started);
    assert.equal(response.status, 403);
    assert.deepEqual(await response.json(), { error: 'invalid_identity_or_authorization' });
    assert.equal(fixture.jar.header(), cookies);
    assert.equal(response.headers.getSetCookie().length, 0);
    assert.equal(fixture.idp.state.revoked.length, 1);
  });
}

test('non-allowlisted account is denied and its refresh credential is revoked', async (t) => {
  const fixture = await setup(t);
  fixture.idp.state.claims = { sub: 'stranger' };
  const started = await login(fixture), cookies = fixture.jar.header();
  const response = await callback(fixture, started);
  assert.equal(response.status, 403);
  assert.deepEqual(await response.json(), { error: 'account_not_allowed' });
  assert.equal(fixture.jar.header(), cookies);
  assert.equal(response.headers.getSetCookie().length, 0);
  assert.equal(fixture.idp.state.revoked.length, 1);
});

for (const verified of [false, true, 'true']) {
  test(`email admission requires boolean verified claim (${verified})`, async (t) => {
    const fixture = await setup(t, { env: { ALLOWED_GOOGLE_SUBS: '', ALLOWED_GOOGLE_EMAILS: 'LEARNER@example.com' } });
    fixture.idp.state.claims = { email_verified: verified };
    const response = await callback(fixture, await login(fixture));
    assert.equal(response.status, verified === true ? 302 : 403);
  });
}

test('callback rejects substituted state without changing authorization cookies', async (t) => {
  const fixture = await setup(t);
  await login(fixture);
  const cookies = fixture.jar.header();
  const response = await fetch(`${fixture.app.url}/api/auth/google_drive/callback?code=bogus&state=wrong`, {
    headers: { cookie: fixture.jar.header() }, redirect: 'manual',
  });
  fixture.jar.apply(response);
  assert.equal(response.status, 403);
  assert.deepEqual(await response.json(), { error: 'state_rejected' });
  assert.equal(fixture.jar.header(), cookies);
  assert.equal(response.headers.getSetCookie().length, 0);
  assert.equal(fixture.idp.state.codes.size, 0);
});

test('Google consent retry happens once and reports a real missing-refresh-token error', async (t) => {
  const fixture = await setup(t);
  fixture.idp.state.omitRefresh = true;
  const retried = await callback(fixture, await login(fixture));
  assert.equal(retried.status, 302);
  assert.equal(new URL(retried.headers.get('location')).searchParams.get('prompt'), 'consent');
  const cookies = fixture.jar.header();
  const rejected = await callback(fixture, retried);
  assert.equal(rejected.status, 502);
  assert.deepEqual(await rejected.json(), { error: 'refresh_token_missing' });
  assert.equal(fixture.jar.header(), cookies);
  assert.equal(rejected.headers.getSetCookie().length, 0);
});

test('existing same-account session supplies an omitted refresh token without another consent prompt', async (t) => {
  const fixture = await setup(t);
  assert.equal((await callback(fixture, await login(fixture))).status, 302);
  fixture.idp.state.omitRefresh = true;
  const response = await callback(fixture, await login(fixture));
  assert.equal(response.status, 302);
  assert.ok(!new URL(response.headers.get('location')).searchParams.has('prompt'));
  assert.equal((await post(fixture)).status, 200);
});

test('an existing session cannot lend its refresh credential to a different account', async (t) => {
  const fixture = await setup(t, { env: { ALLOWED_GOOGLE_SUBS: 'learner-1 learner-2' } });
  assert.equal((await callback(fixture, await login(fixture))).status, 302);
  fixture.idp.state.omitRefresh = true;
  fixture.idp.state.claims = { sub: 'learner-2' };
  const response = await callback(fixture, await login(fixture));
  assert.equal(new URL(response.headers.get('location')).searchParams.get('prompt'), 'consent');
});

test('Google signed legacy issuer is accepted while all other issuer checks remain enforced', async (t) => {
  const fixture = await setup(t, { metadata: { issuer: 'https://accounts.google.com' } });
  fixture.idp.state.claims = { iss: 'accounts.google.com' };
  const response = await callback(fixture, await login(fixture));
  assert.equal(response.status, 302);
  assert.equal((await post(fixture)).status, 200);
});
