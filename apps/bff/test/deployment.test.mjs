import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { createNodeServer } from '../src/node.ts';
import { createWorker } from '../src/worker.ts';
import { staticAssets } from '../src/static.ts';
import { memoryRateLimit } from '../src/rate-limit.ts';
import { identityProvider, listen, serve, environment, CookieJar, login, callback, post } from './fixture.mjs';

const directory = fileURLToPath(new URL('../public/', import.meta.url));

async function deployed(t, runtime, staticDirectory = directory) {
  const idp = await identityProvider();
  t.after(idp.close);
  const dependencies = { google: idp.metadata, insecureLoopback: true };
  const env = { ...environment, EXTRA_CONNECT_SRC: 'https://tenant.example.com' };
  if (runtime === 'node') {
    const app = await listen(createNodeServer(env, { staticDirectory, dependencies }));
    t.after(app.close);
    return { app, idp, jar: new CookieJar() };
  }
  const limiter = memoryRateLimit();
  const workerEnv = { ...env, ASSETS: { fetch: staticAssets(staticDirectory) },
    AUTH_LIMIT: { limit: async ({ key }) => ({ success: await limiter(key, 'authorization') }) },
    TOKEN_LIMIT: { limit: async ({ key }) => ({ success: await limiter(key, 'token') }) } };
  const worker = createWorker(dependencies);
  const app = await serve((request) => worker.fetch(request, workerEnv));
  t.after(app.close);
  return { app, idp, jar: new CookieJar() };
}

for (const runtime of ['node', 'worker']) {
  test(`${runtime} serves the production learning app, worker and actual core from one origin`, async (t) => {
    const fixture = await deployed(t, runtime, fileURLToPath(new URL('../../desktop/dist-web/', import.meta.url)));
    const html = await fetch(fixture.app.url); const body = await html.text();
    assert.equal(html.status, 200); assert.match(body, /assets\/web-.*\.js/u);
    const sw = await fetch(`${fixture.app.url}/sw.js`);
    assert.equal(sw.status, 200); assert.match(await sw.text(), /lexique-static/u);
    assert.match(sw.headers.get('content-type'), /javascript/u);
    const assets = await import('node:fs/promises').then((fs) => fs.readdir(new URL('../../desktop/dist-web/assets/', import.meta.url)));
    const name = assets.find((name) => name.endsWith('.wasm'));
    const wasm = await fetch(`${fixture.app.url}/assets/${name}`);
    assert.equal(wasm.headers.get('content-type'), 'application/wasm');
    const module = await WebAssembly.compile(await wasm.arrayBuffer());
    assert.equal(WebAssembly.Module.imports(module).length, 0);
    assert.ok(WebAssembly.Module.exports(module).some((entry) => entry.name === 'abi_execute'));
  });
  test(`${runtime} wrapper serves HTML and actual WebAssembly with the same strict policy`, async (t) => {
    const fixture = await deployed(t, runtime);
    const page = await fetch(fixture.app.url);
    assert.equal(page.status, 200);
    assert.match(await page.text(), /Lexique private deployment/u);
    assert.equal(page.headers.get('x-content-type-options'), 'nosniff');
    const csp = page.headers.get('content-security-policy');
    for (const source of ["default-src 'none'", "script-src 'self' 'wasm-unsafe-eval'", 'https://www.googleapis.com',
      'https://graph.microsoft.com', 'https://*.files.1drv.com', 'https://*.1drv.com', 'https://*.sharepoint.com', 'https://tenant.example.com']) {
      assert.ok(csp.includes(source));
    }
    const wasm = await fetch(`${fixture.app.url}/fixture.wasm`);
    assert.equal(wasm.headers.get('content-type'), 'application/wasm');
    const result = await WebAssembly.instantiateStreaming(Promise.resolve(wasm));
    assert.ok(result.instance instanceof WebAssembly.Instance);
    const forbidden = await fetch(`${fixture.app.url}/api/sync/files`, { redirect: 'manual' });
    assert.equal(forbidden.status, 404);
    assert.equal(forbidden.headers.get('cache-control'), 'no-store');
  });

  test(`${runtime} wrapper completes login, refresh and logout over real HTTP`, async (t) => {
    const fixture = await deployed(t, runtime);
    const providers = await fetch(`${fixture.app.url}/api/auth/providers`);
    assert.equal((await providers.json()).providers[0].provider, 'google_drive');
    assert.equal((await callback(fixture, await login(fixture))).status, 302);
    const session = await fetch(`${fixture.app.url}/api/auth/google_drive/session`, { headers: { cookie: fixture.jar.header() } });
    assert.equal(session.status, 200);
    assert.equal(session.headers.get('cache-control'), 'no-store');
    assert.deepEqual(await session.json(), { provider: 'google_drive', sub: 'learner-1', email: 'learner@example.com' });
    assert.equal((await post(fixture)).status, 200);
    assert.equal((await post(fixture)).status, 200);
    assert.equal((await post(fixture, 'logout')).status, 204);
    assert.equal(fixture.jar.values.size, 0);
    const missing = await fetch(`${fixture.app.url}/api/auth/google_drive/session`);
    assert.equal(missing.status, 401); assert.equal(missing.headers.get('cache-control'), 'no-store');
    assert.deepEqual(missing.headers.getSetCookie(), []);
  });
}

test('worker refuses deployment when its required rate-limit bindings are absent', async (t) => {
  const worker = createWorker();
  const app = await serve((request) => worker.fetch(request, { ...environment, ASSETS: { fetch: staticAssets(directory) } }));
  t.after(app.close);
  const response = await fetch(`${app.url}/api/auth/providers`);
  assert.equal(response.status, 503);
  assert.deepEqual(await response.json(), { error: 'deployment_not_configured' });
});

for (const config of [
  { PUBLIC_ORIGIN: 'http://lexique.example' },
  { EXTRA_CONNECT_SRC: 'https://good.example;script-src https://evil.example' },
  { EXTRA_CONNECT_SRC: 'https://good.example/path' },
  { COOKIE_SEALING_KEY: 'synthetic-key-too-short' },
  { PREVIOUS_COOKIE_SEALING_KEYS: 'synthetic-malformed-private-config' },
]) {
  test(`worker deployment rejects invalid configuration ${Object.keys(config)[0]} without disclosing it`, async (t) => {
    const worker = createWorker();
    const allow = { limit: async () => ({ success: true }) };
    const env = { ...environment, ...config, ASSETS: { fetch: staticAssets(directory) }, AUTH_LIMIT: allow, TOKEN_LIMIT: allow };
    const app = await serve((request) => worker.fetch(request, env));
    t.after(app.close);
    const response = await fetch(`${app.url}/api/auth/providers`);
    assert.equal(response.status, 503);
    assert.deepEqual(await response.json(), { error: 'deployment_not_configured' });
    assert.equal(response.headers.get('cache-control'), 'no-store');
  });
}
