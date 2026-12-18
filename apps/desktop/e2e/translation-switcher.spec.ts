import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { chooseInterface } from './interface-controls';

const preferences = { active_provider: 'google', source_language: 'fr', target_language: 'en', deepl: { tier: 'pro' }, openai_compatible: { base_url: 'https://example.com/v1', model: 'saved-model' } };
const settings = { preferences, keys: { deepl: 'unreadable', openai_compatible: 'unreadable' } };
const disabled = { ...settings, preferences: { ...preferences, active_provider: 'disabled' } };

test('quick switching persists the provider immediately and makes keyless translation ready', async ({ page }) => {
  await nativeFixture(page, { translation_execute: [{ value: { text: '你好', source: 'fr', target: 'zh-CN' } }] });
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  const provider = page.getByLabel('当前翻译服务', { exact: true });
  await expect(provider).toHaveValue('disabled');
  await expect(provider.locator('option')).toHaveText(['未启用', '微软翻译', 'Google 翻译', 'DeepL', 'OpenAI 兼容服务']);
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  const translate = page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true });
  await expect(translate).toBeDisabled();
  await provider.selectOption('microsoft');
  await expect(provider).toHaveValue('microsoft');
  await expect(page.getByText('微软翻译 · edge.microsoft.com', { exact: true })).toBeVisible();
  await expect(translate).toBeEnabled();
  const saved = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && call.args?.preferences).map((call) => call.args));
  expect(saved).toEqual([{ locale: 'zh', preferences: { active_provider: 'microsoft', source_language: 'auto', target_language: 'zh-CN', deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' } }, replacement: null }]);
  await translate.click();
  await expect(page.locator('.translation-output pre')).toHaveText('你好');
  await provider.selectOption('google');
  await expect(provider).toHaveValue('google');
  await expect(page.getByText('Google 翻译 · translate.googleapis.com', { exact: true })).toBeVisible();
  await expect(page.locator('.translation-output pre')).toHaveCount(0);
  await expect(translate).toBeEnabled();
  await page.locator('.sidebar [data-page="0"]').click();
  await page.locator('.sidebar [data-page="5"]').click();
  await expect(provider).toHaveValue('google');
});

test('returning from Settings waits for authoritative readiness and keeps read failures visible', async ({ page }) => {
  await nativeFixture(page, {
    translation_settings: [{ value: settings }, { value: settings }, { value: disabled }, { value: disabled }, { gate: 'refresh', error: 'settings_error' }],
  });
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  const translate = page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true });
  await expect(translate).toBeEnabled();
  await page.locator('.sidebar [data-page="7"]').click();
  await page.locator('[data-settings-group="services"]').click();
  await expect(page.locator('.settings-pane').getByRole('combobox', { name: '当前翻译服务', exact: true })).toHaveValue('disabled');
  await page.locator('.sidebar [data-page="5"]').click();
  await expect(translate).toHaveCount(0);
  await expect(page.getByLabel('当前翻译服务', { exact: true })).toHaveCount(0);
  await page.evaluate(() => window.testNative.release('refresh'));
  await expect(page.getByRole('alert')).toContainText('无法读取或保存翻译设置。');
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Bonjour');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(0);
});

for (const item of [
  { provider: 'deepl', name: 'DeepL', reason: '密钥未配置' },
  { provider: 'openai_compatible', name: 'OpenAI 兼容服务', reason: '服务未配置' },
] as const) {
  test(`${item.provider} stays selected without configuration and refreshes credentials after Settings`, async ({ page }) => {
    const before = { preferences: { ...preferences, openai_compatible: { base_url: '', model: '' } }, keys: { deepl: 'missing', openai_compatible: 'missing' } };
    const selected = { ...before, preferences: { ...before.preferences, active_provider: item.provider } };
    const ready = { preferences: { ...selected.preferences, openai_compatible: item.provider === 'openai_compatible' ? preferences.openai_compatible : selected.preferences.openai_compatible }, keys: { ...before.keys, [item.provider]: 'configured' } };
    await nativeFixture(page, {
      translation_settings: [{ value: before }, { value: before }, { value: selected }, { value: selected }, { value: selected }, { value: ready }],
      translation_execute: [{ value: { text: 'Hello', source: 'fr', target: 'en' } }],
    });
    await page.goto('/');
    await page.locator('.sidebar [data-page="5"]').click();
    await page.getByLabel('原文', { exact: true }).fill('Bonjour');
    const provider = page.locator('.translation-service').getByRole('combobox');
    const translate = page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true });
    await provider.selectOption(item.provider);
    await expect(provider).toHaveValue(item.provider);
    await expect(page.locator('.service-destination')).toContainText(item.reason);
    await expect(translate).toBeDisabled();
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(0);
    await page.locator('.service-destination').getByRole('button', { name: '前往设置', exact: true }).click();
    const settingsCardName = item.provider === 'openai_compatible' ? 'AI 模型翻译' : item.name;
    const card = page.locator('.settings-pane').getByRole('group', { name: settingsCardName, exact: true });
    await expect(card).toBeVisible();
    await expect(page.locator('.settings-pane').getByRole('combobox', { name: '当前翻译服务', exact: true })).toHaveValue(item.provider);
    if (item.provider === 'openai_compatible') {
      await page.getByRole('tab', { name: 'AI 配置', exact: true }).click();
      await page.locator('.settings-pane').getByRole('button', { name: '新增 AI 配置', exact: true }).click();
      const aiCard = page.locator('[data-testid="ai-provider-profiles"] fieldset').first();
      await aiCard.getByLabel('服务地址 (Base URL)', { exact: true }).fill('https://example.com/v1');
      await aiCard.getByLabel('默认模型', { exact: true }).fill('saved-model');
      await aiCard.getByLabel('替换 API 密钥', { exact: true }).fill('fixture-key');
      await aiCard.getByRole('button', { name: '保存配置', exact: true }).click();
      await expect(aiCard.getByText('密钥状态: 已配置', { exact: true })).toBeVisible();
      await page.getByRole('tab', { name: 'AI 翻译', exact: true }).click();
      await card.getByRole('button', { name: '保存服务设置', exact: true }).click();
    } else {
      await card.getByLabel('替换 API 密钥', { exact: true }).fill('fixture-key');
      await card.getByRole('button', { name: '保存服务设置', exact: true }).click();
      await expect(card.getByText('已保存的密钥状态: 已配置', { exact: true })).toBeVisible();
    }
    await page.locator('.sidebar [data-page="5"]').click();
    await expect(provider).toHaveValue(item.provider);
    await expect(translate).toBeEnabled();
    await expect(page.locator('.service-destination')).toContainText(item.name);
    await expect(page.locator('.service-destination').getByRole('button')).toHaveCount(0);
    await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Bonjour');
    await translate.click();
    await expect(page.locator('.translation-output pre')).toHaveText('Hello');
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(1);
  });
}

test('switching cancels immediately, preserves other preferences and discards stale chunks and completion', async ({ page }) => {
  await nativeFixture(page, {
    interface_preferences: [{ value: { locale: 'en', theme: 'neo_ink' } }],
    translation_settings: [{ value: settings }, { value: settings }, { gate: 'save-provider', value: { ...settings, preferences: { ...preferences, active_provider: 'microsoft' } } }],
    translation_execute: [{ gate: 'old-request', value: { text: 'Old completion', source: 'fr', target: 'en' } }, { value: { text: 'New translation', source: 'fr', target: 'en' } }],
  });
  await page.goto('/');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('Source text', { exact: true }).fill('Bonjour');
  const provider = page.getByLabel('Translation service', { exact: true });
  const translate = page.locator('.translation-toolbar').getByRole('button', { name: 'Translate', exact: true });
  await translate.click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
  const id = await page.evaluate(() => window.testNative.calls.find((call) => call.command === 'translation_execute')?.args?.id);
  await page.evaluate((id) => window.testNative.emit('translation-progress', { id, kind: 'delta', text: 'Old partial', source: 'fr', target: 'en' }), id);
  await expect(page.locator('.translation-output pre')).toHaveText('Old partial');
  await provider.selectOption('microsoft');
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_cancel').map((call) => call.args))).toEqual([{ id }]);
  await expect(provider).toBeDisabled();
  await expect(translate).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Cancel', exact: true })).toHaveCount(0);
  await page.evaluate((id) => window.testNative.emit('translation-progress', { id, kind: 'delta', text: 'Late chunk', source: 'fr', target: 'en' }), id);
  await expect(page.locator('.translation-output pre')).toHaveCount(0);
  const saved = await page.evaluate(() => window.testNative.calls.find((call) => call.command === 'translation_settings' && call.args?.preferences)?.args);
  expect(saved).toEqual({ locale: 'en', preferences: { ...preferences, active_provider: 'microsoft' }, replacement: null });
  await page.evaluate(() => window.testNative.release('save-provider'));
  await expect(provider).toHaveValue('microsoft');
  await expect(translate).toBeEnabled();
  await translate.click();
  await expect(page.locator('.translation-output pre')).toHaveText('New translation');
  await page.evaluate((id) => {
    window.testNative.emit('translation-progress', { id, kind: 'delta', text: 'Late chunk', source: 'fr', target: 'en' });
    window.testNative.release('old-request');
  }, id);
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'plugin:event|unlisten').length)).toBeGreaterThanOrEqual(2);
  await expect(page.locator('.translation-output pre')).toHaveText('New translation');
});

test('failed quick saves keep the persisted service truthful and never translate with a fallback', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: disabled }, { value: disabled }, { error: 'settings_error' }, { value: disabled }] });
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  const provider = page.getByLabel('当前翻译服务', { exact: true });
  await provider.selectOption('google');
  await expect(page.getByRole('status').filter({ hasText: '无法读取或保存翻译设置。' })).toBeVisible();
  await expect(provider).toHaveValue('disabled');
  await expect(provider).toBeEnabled();
  await expect(page.locator('.service-destination')).toContainText('在线翻译未启用');
  await expect(page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true })).toBeDisabled();
  const saved = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && call.args?.preferences).map((call) => call.args));
  expect(saved).toEqual([{ locale: 'zh', preferences: { ...preferences, active_provider: 'google' }, replacement: null }]);
  await page.locator('.sidebar [data-page="0"]').click();
  await page.locator('.sidebar [data-page="5"]').click();
  await expect(provider).toHaveValue('disabled');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(0);
});

test('returning from Settings reflects a different saved active provider', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  const provider = page.locator('.translation-service').getByRole('combobox');
  await provider.selectOption('deepl');
  await expect(provider).toHaveValue('deepl');
  await page.locator('.service-destination').getByRole('button', { name: '前往设置', exact: true }).click();
  const saved = page.locator('.settings-pane').getByRole('combobox', { name: '当前翻译服务', exact: true });
  await expect(saved).toHaveValue('deepl');
  await saved.selectOption('microsoft');
  await page.getByRole('button', { name: '保存当前翻译服务', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && (call.args?.preferences as { active_provider?: string } | undefined)?.active_provider === 'microsoft').length)).toBe(1);
  await page.locator('.sidebar [data-page="5"]').click();
  await expect(provider).toHaveValue('microsoft');
  await expect(page.locator('.service-destination')).toHaveText('微软翻译 · edge.microsoft.com');
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await expect(page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true })).toBeEnabled();
});

const locales = [
  { locale: 'zh', provider: '当前翻译服务', options: ['未启用', '微软翻译', 'Google 翻译', 'DeepL', 'OpenAI 兼容服务'], source: '原文', translate: '翻译', missing: '密钥未配置', unconfigured: '服务未配置', disabled: '在线翻译未启用', settings: '前往设置', preview: '在线翻译仅在桌面应用中可用' },
  { locale: 'en', provider: 'Translation service', options: ['Disabled', 'Microsoft Translate', 'Google Translate', 'DeepL', 'OpenAI-compatible'], source: 'Source text', translate: 'Translate', missing: 'API key is missing', unconfigured: 'Service is not configured', disabled: 'Online translation is disabled', settings: 'Open settings', preview: 'Online translation is available in the desktop app' },
  { locale: 'fr', provider: 'Service de traduction', options: ['Désactivé', 'Microsoft Traducteur', 'Google Traduction', 'DeepL', 'Service compatible OpenAI'], source: 'Texte source', translate: 'Traduire', missing: 'Clé API absente', unconfigured: 'Service non configuré', disabled: 'La traduction en ligne est désactivée', settings: 'Ouvrir les paramètres', preview: 'La traduction en ligne est disponible dans l’application de bureau' },
] as const;

for (const item of locales) {
  for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
    for (const width of [360, 1366]) {
      test(`quick service layout ${item.locale} ${theme} ${width}px`, async ({ page }, testInfo) => {
        await page.setViewportSize({ width, height: 768 });
        await nativeFixture(page, {
          interface_preferences: [{ value: { locale: item.locale, theme } }],
          translation_execute: [{ value: { text: 'Bonjour', source: 'en', target: 'fr' } }],
        });
        await page.goto('/');
        await expect(page.locator('html')).toHaveAttribute('lang', item.locale === 'zh' ? 'zh-CN' : item.locale);
        await page.locator('.sidebar [data-page="5"]').click();
        const provider = page.getByLabel(item.provider, { exact: true });
        const translate = page.locator('.translation-toolbar').getByRole('button', { name: item.translate, exact: true });
        const destination = page.locator('.service-destination');
        await expect(provider.locator('option')).toHaveText(item.options);
        await page.getByLabel(item.source, { exact: true }).fill('Hello');
        await expect(translate).toBeDisabled();
        for (const value of ['microsoft', 'google']) {
          await provider.selectOption(value);
          await expect(provider).toHaveValue(value);
          await expect(destination).toContainText(value === 'microsoft' ? `${item.options[1]} · edge.microsoft.com` : `${item.options[2]} · translate.googleapis.com`);
          await expect(translate).toBeEnabled();
          await translate.click();
          await expect(page.locator('.translation-output pre')).toHaveText('Bonjour');
        }
        await page.screenshot({ path: testInfo.outputPath('switcher-keyless.png'), fullPage: true });
        await provider.selectOption('deepl');
        await expect(provider).toHaveValue('deepl');
        await expect(destination).toContainText(item.missing);
        await expect(translate).toBeDisabled();
        await provider.selectOption('openai_compatible');
        await expect(provider).toHaveValue('openai_compatible');
        await expect(destination).toContainText(item.unconfigured);
        await expect(translate).toBeDisabled();
        await expect(destination.getByRole('button', { name: item.settings, exact: true })).toBeInViewport();
        const box = (await provider.boundingBox())!;
        expect(box.height).toBeGreaterThanOrEqual(40);
        expect(box.x).toBeGreaterThanOrEqual(0);
        expect(box.x + box.width).toBeLessThanOrEqual(width);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
        await expect(page.locator('.app')).toHaveAttribute('data-theme', theme);
        await page.screenshot({ path: testInfo.outputPath('switcher-unconfigured.png'), fullPage: true });
        await provider.selectOption('disabled');
        await expect(provider).toHaveValue('disabled');
        await expect(destination).toContainText(item.disabled);
        await expect(translate).toBeDisabled();
        expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(2);
      });
    }
  }
  test(`browser preview preserves the desktop translation boundary in ${item.locale}`, async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 768 });
    await page.goto('/');
    await chooseInterface(page, 'locale', item.locale);
    await chooseInterface(page, 'theme', 'gray_eink');
    await page.locator('.sidebar [data-page="5"]').click();
    await expect(page.getByText(item.preview, { exact: true })).toBeVisible();
    await expect(page.getByLabel(item.provider, { exact: true })).toHaveCount(0);
    await expect(page.locator('.translation-submit')).toHaveCount(0);
    await page.getByLabel(item.source, { exact: true }).fill('Bonjour');
    await expect(page.getByLabel(item.source, { exact: true })).toHaveValue('Bonjour');
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  });
}
