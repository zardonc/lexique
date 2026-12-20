import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { test } from 'node:test';
import { setTimeout } from 'node:timers/promises';

const exec = promisify(execFile);

async function ready(url) {
  for (let attempt = 0; attempt < 30; attempt++) {
    try { return await fetch(url); }
    catch { await setTimeout(200); }
  }
  throw new Error('Container did not start');
}

test('Node 24 Docker image serves static WASM and fails closed at the API', async (t) => {
  const result = await exec('docker', ['run', '--detach', '--publish', '127.0.0.1::8080',
    '--env', 'PUBLIC_ORIGIN=https://lexique.example',
    '--env', `COOKIE_SEALING_KEY=${Buffer.alloc(32, 1).toString('base64url')}`,
    '--env', 'GOOGLE_CLIENT_ID=fixture.apps.googleusercontent.com',
    '--env', 'GOOGLE_CLIENT_SECRET=synthetic-fixture', process.env.BFF_DOCKER_IMAGE ?? 'lexique-bff-ci']);
  const container = result.stdout.trim();
  t.after(async () => { await exec('docker', ['rm', '--force', container]); });
  const port = (await exec('docker', ['port', container, '8080'])).stdout.trim().split(':').at(-1);
  const url = `http://127.0.0.1:${port}`;
  assert.equal((await ready(url)).status, 200);
  const wasm = await fetch(`${url}/fixture.wasm`);
  assert.equal(wasm.headers.get('content-type'), 'application/wasm');
  const instance = await WebAssembly.instantiateStreaming(Promise.resolve(wasm));
  assert.ok(instance.instance instanceof WebAssembly.Instance);
  const api = await fetch(`${url}/api/auth/providers`);
  assert.equal(api.headers.get('cache-control'), 'no-store');
  assert.equal((await api.json()).providers[0].login_enabled, false);
  const login = await fetch(`${url}/api/auth/google_drive/login`, { redirect: 'manual' });
  assert.equal(login.status, 503);
  assert.deepEqual(await login.json(), { error: 'allowlist_not_configured' });
  assert.ok(login.headers.get('content-security-policy').includes("default-src 'none'"));
});
