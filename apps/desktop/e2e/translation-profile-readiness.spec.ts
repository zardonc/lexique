import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';

const preferences = {
  active_provider: 'openai_compatible', source_language: 'fr', target_language: 'en',
  deepl: { tier: 'free' },
  openai_compatible: { base_url: '', model: '', profile_id: 'shared-ai', model_override: '' },
};

test('keyless translation remains usable when an inactive AI binding cannot be read', async ({ page }) => {
  const settings = { preferences: { ...preferences, active_provider: 'google' }, keys: { deepl: 'missing', openai_compatible: 'unreadable' } };
  await nativeFixture(page, {
    translation_settings: [{ value: settings }, { value: settings }],
    ai_provider_settings: [{ error: 'Invalid saved AI provider profiles: invalid JSON' }],
  });
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await expect(page.locator('.service-destination')).toContainText('Google 翻译');
  await expect(page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true })).toBeEnabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ai_provider_settings'))).toHaveLength(0);
});

for (const failed of [false, true]) {
  test(`switching to bound AI ${failed ? 'keeps the saved selection and reports profile read failure' : 'loads its profile and enables translation'}`, async ({ page }) => {
    const aiSettings = { preferences, keys: { deepl: 'missing', openai_compatible: 'configured' } };
    const googleSettings = { ...aiSettings, preferences: { ...preferences, active_provider: 'google' } };
    const error = 'Invalid saved AI provider profiles: invalid JSON';
    await nativeFixture(page, {
      translation_settings: [{ value: googleSettings }, { value: googleSettings }, { value: aiSettings }, { value: googleSettings }],
      ai_provider_settings: [failed ? { error } : { value: { profiles: [{
        id: 'shared-ai', name: 'Shared AI', protocol: 'openai_compatible',
        base_url: 'https://example.com/v1', default_model: 'shared-model', api_key_state: 'configured',
      }] } }],
    });
    await page.goto('/');
    await page.locator('.sidebar [data-page="5"]').click();
    await page.getByLabel('原文', { exact: true }).fill('Bonjour');
    const provider = page.getByLabel('当前翻译服务', { exact: true });
    await expect(provider).toHaveValue('google');
    await provider.selectOption('openai_compatible');
    await expect(provider).toHaveValue('openai_compatible');
    const translate = page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true });
    if (failed) {
      await expect(page.locator('.translation-output [role="status"]')).toContainText(error);
      await expect(translate).toBeDisabled();
    } else {
      await expect(page.locator('.service-destination')).toContainText('example.com · shared-model');
      await expect(translate).toBeEnabled();
    }
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ai_provider_settings'))).toHaveLength(1);
    await provider.selectOption('google');
    await expect(provider).toHaveValue('google');
    await expect(translate).toBeEnabled();
    await expect(page.locator('.translation-output [role="status"]')).toHaveCount(0);
  });
}

test('bound AI translation uses the resolved profile when legacy fields are empty', async ({ page }) => {
  const settings = {
    preferences, keys: { deepl: 'missing', openai_compatible: 'missing' },
  };
  await nativeFixture(page, {
    translation_settings: [{ value: settings }, { value: settings }],
    ai_provider_settings: [{ value: { profiles: [{
      id: 'shared-ai', name: 'Shared AI', protocol: 'openai_compatible',
      base_url: 'https://example.com/v1', default_model: 'shared-model', api_key_state: 'configured',
    }] } }],
    translation_execute: [{ value: { text: 'Hello', source: 'fr', target: 'en' } }],
  });
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await expect(page.locator('.service-destination')).toContainText('example.com · shared-model');
  const translate = page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true });
  await expect(translate).toBeEnabled();
  await translate.click();
  await expect(page.locator('.translation-output pre')).toHaveText('Hello');
});

for (const item of [
  { name: 'model override', key: 'configured', url: 'https://example.com/v1', model: 'override-model', available: true, reason: 'override-model' },
  { name: 'remote missing key', key: 'missing', url: 'https://example.com/v1', model: '', available: false, reason: '密钥未配置' },
  { name: 'unreadable key', key: 'unreadable', url: 'https://example.com/v1', model: '', available: false, reason: '密钥无法读取' },
  { name: 'local without key', key: 'missing', url: 'http://127.0.0.1:11434/v1', model: '', available: true, reason: 'shared-model' },
  { name: 'deleted binding', key: 'configured', url: '', model: '', available: false, reason: '服务未配置' },
] as const) {
  test(`bound AI translation handles ${item.name}`, async ({ page }) => {
    const settings = { preferences: { ...preferences, openai_compatible: { ...preferences.openai_compatible, model_override: item.model } }, keys: { deepl: 'missing', openai_compatible: 'configured' } };
    await nativeFixture(page, {
      translation_settings: [{ value: settings }, { value: settings }],
      ai_provider_settings: [{ value: { profiles: item.url ? [{ id: 'shared-ai', name: 'Shared AI', protocol: 'openai_compatible', base_url: item.url, default_model: 'shared-model', api_key_state: item.key }] : [] } }],
    });
    await page.goto('/');
    await page.locator('.sidebar [data-page="5"]').click();
    await page.getByLabel('原文', { exact: true }).fill('Bonjour');
    await expect(page.locator('.service-destination')).toContainText(item.reason);
    const translate = page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true });
    if (item.available) await expect(translate).toBeEnabled();
    else await expect(translate).toBeDisabled();
  });
}
