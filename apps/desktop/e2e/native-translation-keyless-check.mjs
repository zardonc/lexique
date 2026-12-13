/* global process, window */
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { stat, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { URL, URLSearchParams } from 'node:url';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { openSettings } from './interface-controls.mjs';

assert.equal(process.argv.length, 5, 'Expected resources, native test host and new destination');
const [resources, binary, destination] = process.argv.slice(2).map((path) => resolve(path));
const requests = [];
let slowProvider;
let htmlPadding = 600 * 1024;
const server = createServer((request, response) => {
  let body = '';
  request.on('data', (chunk) => { body += chunk; });
  request.on('end', () => {
    const form = Object.fromEntries(new URLSearchParams(body));
    const url = new URL(request.url, 'http://127.0.0.1');
    const google = url.pathname === '/translate_a/single';
    requests.push({ provider: google ? 'google' : 'microsoft', method: request.method, path: url.pathname, form });
    if (url.pathname === '/translator') {
      assert.equal(request.method, 'GET');
      assert.equal(request.headers.host, 'www.bing.com');
      response.writeHead(200, { 'Set-Cookie': 'session=synthetic-cookie; Secure; HttpOnly; Path=/' });
      response.end(`<html><script>IG:"synthetic-ig"; params_AbusePreventionHelper = [${Date.now()},"synthetic-token",3600000];</script><div data-iid="translator.1"></div><!--${'x'.repeat(htmlPadding)}--></html>`);
      return;
    }
    assert.equal(request.method, 'POST');
    assert.equal(request.headers.authorization, undefined);
    assert.equal(request.headers['content-type'], 'application/x-www-form-urlencoded');
    if (google) {
      assert.equal(form.client, 'gtx'); assert.equal(form.dt, 't');
    } else {
      assert.equal(url.pathname, '/ttranslatev3');
      assert.equal(request.headers.host, 'www.bing.com');
      assert.match(request.headers.cookie, /session=synthetic-cookie/);
    }
    if (slowProvider === (google ? 'google' : 'microsoft')) { response.writeHead(200); response.flushHeaders(); return; }
    response.writeHead(200, { 'Content-Type': 'application/json' });
    response.end(JSON.stringify(google ? [[['谷歌你好', form.q, null]], ['ignored'], 'fr'] : [{ detectedLanguage: { language: 'fr' }, translations: [{ text: '微软你好', to: 'zh-Hans' }] }]));
  });
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const previous = { google: process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT, microsoft: process.env.LEXIQUE_TEST_MICROSOFT_ENDPOINT };
process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT = `http://127.0.0.1:${server.address().port}/translate_a/single`;
process.env.LEXIQUE_TEST_MICROSOFT_ENDPOINT = `http://127.0.0.1:${server.address().port}`;
let fixture, page;
const invoke = (command, args = {}) => page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
try {
  fixture = await native24Fixture(resources, binary, destination, ['translation_google::tests::native_translation_host', '--exact', '--ignored', '--nocapture']);
  page = await fixture.start(); page.setDefaultTimeout(8000);
  const initial = await invoke('translation_settings', { locale: 'zh' });
  assert.equal(initial.preferences.active_provider, 'disabled');
  await openSettings(page, 'services');
  const connections = [];
  for (const [provider, name, host] of [['google', 'Google 翻译', 'translate.googleapis.com'], ['microsoft', '微软翻译', 'www.bing.com']]) {
    const group = page.getByRole('group', { name, exact: true });
    assert.equal(await group.getByRole('textbox').count(), 0);
    await group.getByRole('button', { name: '测试连接', exact: true }).click();
    await expect(group.getByRole('status')).toContainText(`连接成功: ${host}`);
    await expect(group.getByRole('status')).toContainText('ms');
    assert.deepEqual((await invoke('translation_settings', { locale: 'zh' })).preferences, initial.preferences);
    const form = requests.filter((request) => request.provider === provider && request.method === 'POST').at(-1).form;
    assert.equal(provider === 'google' ? form.q : form.text, 'Bonjour');
    assert.equal(provider === 'google' ? form.tl : form.to, provider === 'google' ? 'zh-CN' : 'zh-Hans');
    connections.push({ provider, host, independent: true });
  }
  await page.locator('.sidebar [data-page="5"]').click();
  const provider = page.getByLabel('当前翻译服务', { exact: true });
  await expect(provider.locator('option')).toHaveText(['未启用', '微软翻译', 'Google 翻译', 'DeepL', 'OpenAI 兼容服务']);
  const translate = page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true });
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  for (const [value, output] of [['google', '谷歌你好'], ['microsoft', '微软你好']]) {
    await provider.selectOption(value);
    await expect(translate).toBeEnabled(); await translate.click();
    await expect(page.locator('.translation-output pre')).toHaveText(output);
    assert.deepEqual((await invoke('translation_settings', { locale: 'zh' })).preferences, { ...initial.preferences, active_provider: value });
  }
  for (const [active, next, output] of [['google', 'microsoft', '微软你好'], ['microsoft', 'google', '谷歌你好']]) {
    await provider.selectOption(active); slowProvider = active;
    const before = requests.length;
    await translate.click();
    await expect.poll(() => requests.length).toBe(before + 1);
    await expect(page.getByRole('button', { name: '取消', exact: true })).toBeVisible();
    await provider.selectOption(next);
    await expect(translate).toBeEnabled(); await translate.click();
    await expect(page.locator('.translation-output pre')).toHaveText(output);
    slowProvider = undefined;
  }
  const beforeMissing = requests.length;
  for (const [value, guidance] of [['deepl', '密钥未配置'], ['openai_compatible', '服务未配置']]) {
    await provider.selectOption(value);
    await expect(provider).toHaveValue(value); await expect(translate).toBeDisabled();
    await expect(page.locator('.translation-service .service-destination')).toContainText(guidance);
    assert.equal((await invoke('translation_settings', { locale: 'zh' })).preferences.active_provider, value);
  }
  assert.equal(requests.length, beforeMissing);
  await page.getByRole('button', { name: '前往设置', exact: true }).click();
  await expect(page.locator('[data-settings-group="services"]')).toHaveAttribute('data-state', 'active');
  await page.locator('.sidebar [data-page="5"]').click();
  await expect(provider).toHaveValue('openai_compatible');
  await provider.selectOption('disabled'); await expect(translate).toBeDisabled();
  await provider.selectOption('microsoft');
  const preferences = (await invoke('translation_settings', { locale: 'zh' })).preferences;
  await page.screenshot({ path: join(destination, 'keyless-switcher.png'), fullPage: true });
  await fixture.stop(true); page = await fixture.start();
  assert.deepEqual((await invoke('translation_settings', { locale: 'en' })).preferences, preferences);
  htmlPadding = 1024 * 1024;
  await openSettings(page, 'services');
  const microsoft = page.getByRole('group', { name: '微软翻译', exact: true });
  await microsoft.getByRole('button', { name: '测试连接', exact: true }).click();
  await expect(microsoft.getByRole('status')).toContainText('连接失败: 服务返回了无效响应。');
  assert.deepEqual((await invoke('translation_settings', { locale: 'en' })).preferences, preferences);
  await assert.rejects(stat(join(destination, 'Lexique-data/config/service-credentials.json')), { code: 'ENOENT' });
  await writeFile(join(destination, 'keyless-native-result.json'), JSON.stringify({ nativeIpc: true, connections, bingHtml: { acceptedPaddingBytes: 600 * 1024, rejectedPaddingBytes: 1024 * 1024 }, fiveOptions: true, bothUiTranslations: true, switchCancellation: ['google', 'microsoft'], missingCredentialGuidance: true, zeroFallback: true, restartProvider: 'microsoft', zeroCredentialSlots: true, requests }, null, 2));
  await fixture.stop(true);
} finally {
  if (fixture) await fixture.finish();
  for (const [provider, variable] of [['google', 'LEXIQUE_TEST_GOOGLE_ENDPOINT'], ['microsoft', 'LEXIQUE_TEST_MICROSOFT_ENDPOINT']]) {
    if (previous[provider] === undefined) delete process.env[variable]; else process.env[variable] = previous[provider];
  }
  server.closeAllConnections(); await new Promise((done) => server.close(done));
}
