/* global process, window */
import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { native24Fixture } from './native-24-harness.mjs';

assert.equal(process.argv.length, 6, 'Expected resources, production binary, new destination and provider');
const [resources, binary, destination] = process.argv.slice(2, 5).map((path) => resolve(path));
const provider = process.argv[5];
assert.ok(['google', 'microsoft'].includes(provider));
assert.equal(process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT, undefined);
assert.equal(process.env.LEXIQUE_TEST_MICROSOFT_ENDPOINT, undefined);
let fixture, page;
const invoke = (command, args = {}) => page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
const outcome = (command, args) => page.evaluate(async ({ command, args }) => {
  try { return { ok: true, value: await window.__TAURI_INTERNALS__.invoke(command, args) }; }
  catch (error) { return { ok: false, error: String(error) }; }
}, { command, args });
try {
  fixture = await native24Fixture(resources, binary, destination);
  page = await fixture.start();
  const initial = await invoke('translation_settings', { locale: 'zh' });
  assert.equal(initial.preferences.active_provider, 'disabled');
  const preferences = { ...initial.preferences, active_provider: provider, source_language: 'fr', target_language: 'zh-CN' };
  const connection = await outcome('translation_test_connection', { preferences });
  assert.deepEqual((await invoke('translation_settings', { locale: 'zh' })).preferences, initial.preferences);
  let translation = { attempted: false, reason: 'connection_failed' };
  if (connection.ok) {
    await invoke('translation_settings', { locale: 'zh', preferences });
    translation = { attempted: true, ...await outcome('translation_execute', { id: `native259-live-${provider}`, text: 'Bonjour', locale: 'zh' }) };
    await invoke('translation_settings', { locale: 'zh', preferences: initial.preferences });
  }
  await writeFile(join(destination, 'live-native-result.json'), JSON.stringify({ provider, productionNativeIpc: true, fixedOfficialEndpoint: true, connection, translation, privateProxyValuesRecorded: false, fallback: false }, null, 2));
  await fixture.stop(true);
} finally {
  if (fixture) await fixture.finish();
}
