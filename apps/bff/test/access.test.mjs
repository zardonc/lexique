import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { test } from 'node:test';
import { createBff } from '../src/handler.ts';

const env = {
  PUBLIC_ORIGIN: 'https://lexique.example',
  GOOGLE_CLIENT_ID: 'fixture-client.apps.googleusercontent.com',
  GOOGLE_CLIENT_SECRET: 'synthetic-secret',
  COOKIE_SEALING_KEY: Buffer.alloc(32, 1).toString('base64url'),
};

async function serve(handler) {
  const server = createServer(async (req, res) => {
    const response = await handler(new Request(`https://lexique.example${req.url}`, {
      method: req.method, headers: req.headers,
    }), { ip: req.socket.remoteAddress });
    res.writeHead(response.status, Object.fromEntries(response.headers));
    res.end(await response.text());
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  return { url: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}

test('private instance lists a redacted provider and refuses login without an allowlist', async (t) => {
  const app = await serve(createBff(env));
  t.after(app.close);
  const response = await fetch(`${app.url}/api/auth/providers`);
  assert.equal(response.status, 200);
  const body = await response.json();
  assert.equal(body.providers[0].provider, 'google_drive');
  assert.equal(body.providers[0].login_enabled, false);
  assert.ok(!JSON.stringify(body).includes(env.GOOGLE_CLIENT_SECRET));
  assert.ok(!JSON.stringify(body).includes(env.GOOGLE_CLIENT_ID));
  const login = await fetch(`${app.url}/api/auth/google_drive/login`, { redirect: 'manual' });
  assert.equal(login.status, 503);
  assert.deepEqual(await login.json(), { error: 'allowlist_not_configured' });
  assert.equal(login.headers.get('cache-control'), 'no-store');
});

test('instance with no Google client can serve provider discovery and reports configuration failure at login', async (t) => {
  const app = await serve(createBff({ ...env, GOOGLE_CLIENT_ID: undefined, GOOGLE_CLIENT_SECRET: undefined }));
  t.after(app.close);
  const response = await fetch(`${app.url}/api/auth/providers`);
  assert.deepEqual(await response.json(), { providers: [] });
  const login = await fetch(`${app.url}/api/auth/google_drive/login`, { redirect: 'manual' });
  assert.equal(login.status, 503);
  assert.deepEqual(await login.json(), { error: 'provider_not_configured' });
});
