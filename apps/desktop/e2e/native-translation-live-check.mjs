/* global process, window */
import assert from 'node:assert/strict';
import { stat, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { expect } from '@playwright/test';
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
  const cases = [{ name: 'explicit-french', text: 'Bonjour', source: 'fr', target: 'zh-CN', expectedSource: 'fr', expectedTarget: 'zh-CN' }];
  if (provider === 'microsoft') cases.push(
    { name: 'auto-french', text: 'Bonjour le monde.', source: 'auto', target: 'zh-CN', expectedSource: 'fr', expectedTarget: 'zh-CN' },
    { name: 'auto-chinese-french-fallback', text: '你好，世界。', source: 'auto', target: 'zh-CN', expectedSource: 'zh-CN', expectedTarget: 'fr' },
    { name: 'long-chinese-sentence-boundaries', text: '你好。'.repeat(1500), source: 'auto', target: 'fr', expectedSource: 'zh-CN', expectedTarget: 'fr' },
  );
  const translations = [];
  if (connection.ok) for (const item of cases) {
    await invoke('translation_settings', { locale: 'zh', preferences: { ...preferences, source_language: item.source, target_language: item.target } });
    const started = Date.now();
    const result = await outcome('translation_execute', { id: 'native259-live-' + provider + '-' + item.name, text: item.text, locale: 'zh' });
    translations.push({ name: item.name, inputCharacters: [...item.text].length, elapsedMs: Date.now() - started, expectedSource: item.expectedSource, expectedTarget: item.expectedTarget, ...result });
  }
  await writeFile(join(destination, 'live-native-result.json'), JSON.stringify({ provider, productionNativeIpc: true, fixedOfficialEndpoint: true, connection, translations, privateProxyValuesRecorded: false }, null, 2));
  assert.equal(connection.ok, true, JSON.stringify(connection));
  assert.equal(translations.length, cases.length);
  for (const result of translations) {
    assert.equal(result.ok, true, JSON.stringify(result));
    assert.ok(result.value.text.trim().length > 0);
    assert.equal(result.value.source, result.expectedSource);
    assert.equal(result.value.target, result.expectedTarget);
  }
  await invoke('translation_settings', { locale: 'zh', preferences });
  await page.locator('.sidebar [data-page="5"]').click();
  await expect(page.getByLabel('当前翻译服务', { exact: true })).toHaveValue(provider);
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.locator('.translation-output pre')).toContainText(/[\u3400-\u9fff]/);
  const uiTranslation = await page.locator('.translation-output pre').innerText();
  await assert.rejects(stat(join(destination, 'Lexique-data/config/service-credentials.json')), { code: 'ENOENT' });
  await invoke('translation_settings', { locale: 'zh', preferences: initial.preferences });
  await writeFile(join(destination, 'live-native-result.json'), JSON.stringify({ provider, productionNativeIpc: true, liveUiTranslation: uiTranslation, fixedOfficialEndpoint: true, connection, translations, zeroCredentialSlots: true, privateProxyValuesRecorded: false }, null, 2));
  await fixture.stop(true);
} finally {
  if (fixture) await fixture.finish();
}
