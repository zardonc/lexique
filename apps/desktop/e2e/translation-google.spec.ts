import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { openSettings } from './interface-controls';

test('Google can be tested independently, saved and used without a key', async ({ page }) => {
  await nativeFixture(page, {
    translation_test_connection: [{ value: { host: 'translate.googleapis.com', elapsed_ms: 42 } }],
    translation_execute: [{ value: { text: '你好\n世界', source: 'fr', target: 'zh-CN' } }],
  });
  await page.goto('/');
  await openSettings(page, 'services');
  const google = page.getByRole('group', { name: 'Google 翻译', exact: true });
  await expect(google).toBeVisible();
  await expect(google.getByText('translate.googleapis.com', { exact: true })).toBeVisible();
  await expect(google.getByRole('textbox')).toHaveCount(0);
  await google.getByRole('button', { name: '测试连接', exact: true }).click();
  await expect(google.getByRole('status')).toContainText('42 ms');
  const tested = await page.evaluate(() => window.testNative.calls.find((call) => call.command === 'translation_test_connection')?.args);
  expect(tested).toMatchObject({ preferences: { active_provider: 'google' }, replacement: null });
  await expect(page.getByLabel('当前翻译服务')).toHaveValue('disabled');
  await page.getByLabel('当前翻译服务').selectOption('google');
  await page.getByRole('button', { name: '保存当前翻译服务', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && (call.args?.preferences as { active_provider?: string } | undefined)?.active_provider === 'google').length)).toBe(1);
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.getByText('Google 翻译 · translate.googleapis.com', { exact: true })).toBeVisible();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour\nmonde');
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.locator('.translation-output pre')).toHaveText('你好\n世界');
});

test('Google keeps partial output and reports a keyless block before retrying', async ({ page }) => {
  const google = { preferences: { active_provider: 'google', source_language: 'auto', target_language: 'zh-CN', deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' } }, keys: { deepl: 'unreadable', openai_compatible: 'unreadable' } };
  await nativeFixture(page, {
    interface_preferences: [{ value: { locale: 'en', theme: 'neo_ink' } }],
    translation_settings: [{ value: google }],
    translation_execute: [{ gate: 'chunks', error: 'service_blocked_or_unavailable' }, { value: { text: 'Bonjour\nmonde', source: 'zh-CN', target: 'fr' } }],
  });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: '你好\n世界' }));
  await page.locator('.lookup-input').getByRole('button', { name: 'Translate', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
  await page.evaluate(() => {
    const id = window.testNative.calls.find((call) => call.command === 'translation_execute')?.args?.id;
    window.testNative.emit('translation-progress', { id, kind: 'delta', text: 'Bonjour\n', source: 'zh-CN', target: 'fr' });
  });
  await expect(page.locator('.translation-output pre')).toHaveText('Bonjour\n');
  await page.evaluate(() => window.testNative.release('chunks'));
  await expect(page.getByText('Translation incomplete; retry.', { exact: true })).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: 'The translation service is temporarily unavailable or rate-blocked; retry later or switch providers.' })).toBeVisible();
  await page.getByRole('button', { name: 'Retry', exact: true }).click();
  await expect(page.locator('.translation-output pre')).toHaveText('Bonjour\nmonde');
  await expect(page.getByRole('button', { name: 'Copy translation', exact: true })).toBeEnabled();
});

for (const item of [
  { locale: 'zh', name: 'Google 翻译', source: '原文', test: '测试连接', blocked: '翻译服务暂时不可用或触发访问限制，请稍后重试或切换其他服务。', notice: '非官方公开网页接口' },
  { locale: 'en', name: 'Google Translate', source: 'Source text', test: 'Test connection', blocked: 'The translation service is temporarily unavailable or rate-blocked; retry later or switch providers.', notice: 'unofficial public web endpoint' },
  { locale: 'fr', name: 'Google Traduction', source: 'Texte source', test: 'Tester la connexion', blocked: 'Le service de traduction est temporairement indisponible ou bloqué ; réessayez plus tard ou changez de service.', notice: 'web public non officiel' },
] as const) {
  for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
    for (const width of [360, 1366]) {
      test(`Google Settings ${item.locale} ${theme} ${width}px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 768 });
        await nativeFixture(page, {
          interface_preferences: [{ value: { locale: item.locale, theme } }],
          translation_test_connection: [{ error: 'service_blocked_or_unavailable' }],
        });
        await page.goto('/');
        await openSettings(page, 'services');
        const google = page.getByRole('group', { name: item.name, exact: true });
        await expect(google).toBeVisible();
        await expect(google.getByText(item.notice, { exact: false })).toBeVisible();
        await google.getByRole('button', { name: item.test, exact: true }).click();
        await expect(google.getByRole('status')).toContainText(item.blocked);
        await expect(page.locator('.app')).toHaveAttribute('data-theme', theme);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
      });
    }
  }
}

for (const action of ['cancel', 'edit', 'navigate'] as const) {
  test(`Google discards late chunks after ${action}`, async ({ page }) => {
    const google = { preferences: { active_provider: 'google', source_language: 'fr', target_language: 'en', deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' } }, keys: { deepl: 'missing', openai_compatible: 'missing' } };
    await nativeFixture(page, { translation_settings: [{ value: google }], translation_execute: [{ gate: 'late-google', value: { text: 'Late output', source: 'fr', target: 'en' } }] });
    await page.goto('/');
    await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }));
    await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
    await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
    if (action === 'cancel') await page.getByRole('button', { name: '取消', exact: true }).click();
    else if (action === 'edit') await page.getByLabel('原文', { exact: true }).fill('Nouveau');
    else await page.locator('.sidebar [data-page="0"]').click();
    await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_cancel').length)).toBe(1);
    await page.evaluate(() => {
      const id = window.testNative.calls.find((call) => call.command === 'translation_execute')?.args?.id;
      window.testNative.emit('translation-progress', { id, kind: 'delta', text: 'Late chunk', source: 'fr', target: 'en' });
      window.testNative.release('late-google');
    });
    await expect(page.getByText('Late output', { exact: true })).toHaveCount(0);
    await expect(page.getByText('Late chunk', { exact: true })).toHaveCount(0);
  });
}
