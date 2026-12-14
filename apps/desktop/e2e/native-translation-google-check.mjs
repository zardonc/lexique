/* global process, window, setTimeout */
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { stat, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { URLSearchParams } from 'node:url';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';

assert.equal(process.argv.length, 5, 'Expected resources, native test host and new destination');
const [resources, binary, destination] = process.argv.slice(2).map((path) => resolve(path));
let mode = 'normal';
const requests = [];
const server = createServer((request, response) => {
  assert.equal(request.method, 'POST');
  assert.equal(request.url, '/translate_a/single');
  assert.equal(request.headers.authorization, undefined);
  assert.equal(request.headers['content-type'], 'application/x-www-form-urlencoded');
  let body = '';
  request.on('data', (chunk) => { body += chunk; });
  request.on('end', () => {
    const form = Object.fromEntries(new URLSearchParams(body));
    assert.equal(form.client, 'gtx'); assert.equal(form.dt, 't');
    requests.push(form);
    if (mode === 'slow') { response.writeHead(200); response.flushHeaders(); return; }
    if (mode === 'blocked') { response.writeHead(403); response.end(); return; }
    if (mode === 'limited') { response.writeHead(429); response.end(); return; }
    response.writeHead(200, { 'Content-Type': 'application/json' });
    if (mode === 'malformed') { response.end('[]'); return; }
    const detected = form.q === 'Bonjour' ? 'fr' : 'zh-CN';
    const text = form.q === 'Bonjour' ? '你好' : form.tl === 'zh-CN' ? 'wrong target' : form.q.startsWith('学') ? 'Premier' : 'Suite';
    response.end(JSON.stringify([[[text, form.q, null]], ['dictionary extra'], detected, ['transliteration extra']]));
  });
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const previous = process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT;
process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT = `http://127.0.0.1:${server.address().port}/translate_a/single`;
let fixture, page;
const invoke = (command, args = {}) => page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
const failure = (command, args = {}) => page.evaluate(async ({ command, args }) => {
  try { await window.__TAURI_INTERNALS__.invoke(command, args); return 'unexpected_success'; }
  catch (error) { return String(error); }
}, { command, args });
async function noCredentialFile() {
  try { await stat(join(destination, 'Lexique-data/config/service-credentials.json')); assert.fail('Google created a credential file'); }
  catch (error) { assert.equal(error.code, 'ENOENT'); }
}
try {
  fixture = await native24Fixture(resources, binary, destination, ['translation_google::tests::native_translation_host', '--exact', '--ignored', '--nocapture']);
  page = await fixture.start();
  const initial = await invoke('translation_settings', { locale: 'zh' });
  assert.equal(initial.preferences.active_provider, 'disabled');
  const preferences = { ...initial.preferences, active_provider: 'google' };
  const connection = await invoke('translation_test_connection', { preferences });
  assert.equal(connection.host, 'translate.googleapis.com');
  assert.ok(connection.elapsed_ms >= 0);
  assert.equal((await invoke('translation_settings', { locale: 'zh' })).preferences.active_provider, 'disabled');
  assert.equal(requests[0].q, 'Bonjour'); assert.equal(requests[0].tl, 'zh-CN');
  await noCredentialFile();
  await invoke('translation_settings', { locale: 'zh', preferences });
  await page.locator('.sidebar [data-page="5"]').click();
  await expect(page.getByText('Google 翻译 · translate.googleapis.com', { exact: true })).toBeVisible();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.locator('.translation-output pre')).toHaveText('你好');
  await page.screenshot({ path: join(destination, 'google-ui.png'), fullPage: true });
  const translated = await page.evaluate(async () => {
    const native = window.__TAURI_INTERNALS__, progress = [];
    const handler = native.transformCallback((event) => { if (event.payload.id === 'google-chunks') progress.push(event.payload); });
    const eventId = await native.invoke('plugin:event|listen', { event: 'translation-progress', target: { kind: 'Any' }, handler });
    const result = await native.invoke('translation_execute', { id: 'google-chunks', text: '学'.repeat(3990) + '\n\n' + '文'.repeat(1008), locale: 'zh' });
    for (let index = 0; index < 40 && !progress.some((event) => event.kind === 'completed'); index++) await new Promise((done) => setTimeout(done, 25));
    await native.invoke('plugin:event|unlisten', { event: 'translation-progress', eventId });
    return { result, progress };
  });
  assert.deepEqual(translated.result, { text: 'Premier\n\nSuite', source: 'zh-CN', target: 'fr' });
  assert.deepEqual(translated.progress.filter((event) => event.kind === 'delta').map((event) => [event.text, event.source, event.target]), [['Premier\n\n', 'zh-CN', 'fr'], ['Suite', 'zh-CN', 'fr']]);
  assert.deepEqual(requests.slice(2).map((form) => [Array.from(form.q).length, form.sl, form.tl]), [[3990, 'auto', 'zh-CN'], [3990, 'zh-CN', 'fr'], [1008, 'zh-CN', 'fr']]);
  const errors = [];
  for (const [next, expected] of [['blocked', 'service_blocked_or_unavailable'], ['limited', 'quota_or_rate_limited'], ['malformed', 'invalid_response']]) {
    mode = next;
    const error = await failure('translation_execute', { id: `google-${next}`, text: 'Bonjour', locale: 'zh' });
    assert.equal(error, expected); errors.push({ mode, error });
  }
  mode = 'slow';
  const before = requests.length;
  await page.evaluate(() => { window.googlePending = window.__TAURI_INTERNALS__.invoke('translation_execute', { id: 'google-cancel', text: 'Bonjour', locale: 'zh' }).then(() => 'unexpected_success', String); });
  await expect.poll(() => requests.length).toBe(before + 1);
  await invoke('translation_cancel', { id: 'google-cancel' });
  assert.equal(await page.evaluate(() => window.googlePending), 'cancelled');
  const started = Date.now();
  const timeout = await failure('translation_test_connection', { preferences });
  const elapsedMs = Date.now() - started;
  assert.equal(timeout, 'network_or_timeout');
  assert.ok(elapsedMs >= 14_500 && elapsedMs < 19_000);
  mode = 'normal';
  await fixture.stop(true);
  page = await fixture.start();
  assert.deepEqual((await invoke('translation_settings', { locale: 'en' })).preferences, preferences);
  await noCredentialFile();
  await writeFile(join(destination, 'google-native-result.json'), JSON.stringify({ nativeIpc: true, restartPersistence: true, zeroCredentialSlots: true, translated, connection, errors, cancellation: true, timeout: { error: timeout, elapsedMs } }, null, 2));
  await fixture.stop(true);
} finally {
  if (fixture) await fixture.finish();
  if (previous === undefined) delete process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT;
  else process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT = previous;
  server.closeAllConnections();
  await new Promise((done) => server.close(done));
}
