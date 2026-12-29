import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setup, microsoftSetup, login, callback, post } from './fixture.mjs';

for (const [provider, initialize] of [['google_drive', setup], ['onedrive', microsoftSetup]]) {
  for (const nextLogin of ['none', 'pending', 'complete']) test(`late successful ${provider} callback cannot restore logout (${nextLogin} new login)`, async (t) => {
    const fixture = await initialize(t);
    const started = await login(fixture), cookies = fixture.jar.header();
    const completed = await callback({ ...fixture, jar: { header: () => cookies, apply: () => {} } }, started);
    assert.equal(completed.status, 302);
    assert.ok(completed.headers.getSetCookie().every((cookie) => cookie.startsWith('__Host-lexique_refresh-')
      || cookie.startsWith('__Host-lexique_oauth-') && cookie.includes('Max-Age=0')));
    assert.equal((await post(fixture, 'logout')).status, 204);
    const next = nextLogin === 'none' ? undefined : await login(fixture);
    if (nextLogin === 'complete') {
      assert.equal((await callback(fixture, next)).status, 302);
      assert.equal((await post(fixture)).status, 200);
    }
    const anchor = fixture.jar.values.get('__Host-lexique_session');
    fixture.jar.apply(completed);
    assert.equal(fixture.jar.values.get('__Host-lexique_session'), anchor);
    const session = await fetch(`${fixture.app.url}/api/auth/${provider}/session`, { headers: { cookie: fixture.jar.header() } });
    assert.equal(session.status, nextLogin === 'complete' ? 200 : 401, 'A successful callback delivered after logout must not restore the old session');
    if (nextLogin === 'pending') assert.equal((await callback(fixture, next)).status, 302);
    assert.equal((await post(fixture)).status, nextLogin === 'none' ? 401 : 200);
  });

  test(`${provider} preserves its current session during reauthorization`, async (t) => {
    const fixture = await initialize(t);
    assert.equal((await callback(fixture, await login(fixture))).status, 302);
    const next = await login(fixture);
    assert.equal((await post(fixture)).status, 200);
    assert.equal((await callback(fixture, next)).status, 302);
    assert.equal((await post(fixture)).status, 200);
  });

  test(`late failed ${provider} callback preserves an in-progress login`, async (t) => {
    const fixture = await initialize(t);
    const started = await login(fixture), cookies = fixture.jar.header();
    fixture.idp.state.fault = 'signature';
    const rejected = await callback({ ...fixture, jar: { header: () => cookies, apply: () => {} } }, started);
    assert.equal(rejected.status, 403);
    fixture.idp.state.fault = null;
    const next = await login(fixture);
    assert.equal(next.status, 302);
    fixture.jar.apply(rejected);
    const completed = await callback(fixture, next);
    assert.equal(completed.status, 302, 'An old failed response must not interrupt the pending login');
    assert.equal((await post(fixture)).status, 200);
  });

  test(`late failed ${provider} callback preserves a newer login`, async (t) => {
    const fixture = await initialize(t);
    const started = await login(fixture);
    const cookies = fixture.jar.header();
    fixture.idp.state.fault = 'signature';
    const rejected = await callback({ ...fixture, jar: { header: () => cookies, apply: () => {} } }, started);
    assert.equal(rejected.status, 403);
    assert.deepEqual(await rejected.clone().json(), { error: 'invalid_identity_or_authorization' });
    fixture.idp.state.fault = null;
    assert.equal((await callback(fixture, await login(fixture))).status, 302);
    assert.equal((await post(fixture)).status, 200);
    fixture.jar.apply(rejected);
    const session = await fetch(`${fixture.app.url}/api/auth/${provider}/session`, { headers: { cookie: fixture.jar.header() } });
    assert.equal(session.status, 200, 'An old failed callback response must not sign out the newer login');
    assert.equal((await post(fixture)).status, 200);
    assert.equal(rejected.headers.getSetCookie().length, 0);
  });

  test(`late failed ${provider} refresh preserves a newer login`, async (t) => {
    const fixture = await initialize(t);
    assert.equal((await callback(fixture, await login(fixture))).status, 302);
    let release, entered;
    const paused = new Promise((resolve) => { release = resolve; });
    const issued = new Promise((resolve) => { entered = resolve; });
    fixture.idp.state.rejectRefresh = true;
    fixture.idp.state.afterRefreshFailure = async () => { entered(); await paused; };
    const pending = post(fixture);
    t.after(release);
    await issued;
    fixture.idp.state.rejectRefresh = false;
    assert.equal((await callback(fixture, await login(fixture))).status, 302);
    assert.equal((await post(fixture)).status, 200);
    release();
    assert.equal((await pending).status, 401);
    const session = await fetch(`${fixture.app.url}/api/auth/${provider}/session`, { headers: { cookie: fixture.jar.header() } });
    assert.equal(session.status, 200, 'An old failed response must not sign out the newer login');
    assert.equal((await post(fixture)).status, 200);
  });

  for (const lateFailure of [false, true]) test(`concurrent ${provider} refresh failure preserves the successful renewal (${lateFailure ? 'late' : 'early'} failure)`, async (t) => {
    const fixture = await initialize(t);
    assert.equal((await callback(fixture, await login(fixture))).status, 302);
    let release, entered;
    const paused = new Promise((resolve) => { release = resolve; });
    const issued = new Promise((resolve) => { entered = resolve; });
    let releaseFailure, failed;
    const failurePaused = new Promise((resolve) => { releaseFailure = resolve; });
    const failureIssued = new Promise((resolve) => { failed = resolve; });
    fixture.idp.state.afterRefreshFailure = async () => { failed(); if (lateFailure) await failurePaused; };
    fixture.idp.state.afterRefresh = async () => { entered(); await paused; };
    const pending = post(fixture);
    t.after(release);
    t.after(releaseFailure);
    await issued;
    const rejected = post(fixture);
    await failureIssued;
    if (!lateFailure) assert.equal((await rejected).status, 401);
    release();
    assert.equal((await pending).status, 200);
    releaseFailure();
    assert.equal((await rejected).status, 401);
    const session = await fetch(`${fixture.app.url}/api/auth/${provider}/session`, { headers: { cookie: fixture.jar.header() } });
    assert.equal(session.status, 200, 'The rejected duplicate must not delete the login anchor');
    fixture.idp.state.afterRefresh = undefined;
    assert.equal((await post(fixture)).status, 200);
  });

  for (const signInAgain of [false, true]) {
    test(`late refresh cannot restore ${provider} logout${signInAgain ? ' or overwrite a new login' : ''}`, async (t) => {
      const fixture = await initialize(t);
      assert.equal((await callback(fixture, await login(fixture))).status, 302);
      let release;
      let entered;
      const paused = new Promise((resolve) => { release = resolve; });
      const issued = new Promise((resolve) => { entered = resolve; });
      fixture.idp.state.afterRefresh = async () => { entered(); await paused; };
      const pending = post(fixture);
      t.after(release);
      await issued;
      assert.equal((await post(fixture, 'logout')).status, 204);
      assert.equal(fixture.jar.values.size, 0);
      if (signInAgain) {
        assert.equal((await callback(fixture, await login(fixture))).status, 302);
        fixture.idp.state.afterRefresh = undefined;
        assert.equal((await post(fixture)).status, 200);
      }
      const loginCookie = fixture.jar.values.get('__Host-lexique_session');
      release();
      assert.equal((await pending).status, 200);
      assert.equal(fixture.jar.values.get('__Host-lexique_session') === loginCookie, true,
        'A refresh response must preserve the current login anchor');
      const session = await fetch(`${fixture.app.url}/api/auth/${provider}/session`, {
        headers: { cookie: fixture.jar.header() },
      });
      assert.equal(session.status, signInAgain ? 200 : 401);
      if (signInAgain) {
        fixture.idp.state.afterRefresh = undefined;
        assert.equal((await post(fixture)).status, 200);
      }
    });
  }
}
