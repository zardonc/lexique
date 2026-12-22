import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setup, microsoftSetup, login, callback, post } from './fixture.mjs';

for (const [provider, initialize] of [['google_drive', setup], ['onedrive', microsoftSetup]]) {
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
