import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';

test('automatic source speech waits for the detected English language', async ({ page }) => {
  await nativeFixture(page, {
    translation_settings: [{ value: { preferences: { active_provider: 'openai_compatible', source_language: 'auto', target_language: 'fr',
      deepl: { tier: 'free' }, openai_compatible: { base_url: 'https://example.com/v1', model: 'test' } },
      keys: { deepl: 'missing', openai_compatible: 'configured' } } }],
    translation_execute: [{ value: { text: 'Bonjour', source: 'en', target: 'fr' } }],
    speech_preview: [{ error: 'Local speech resources are unavailable' }],
  });
  await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Hello');
  await expect(page.locator('.translation-source').getByRole('button', { name: /朗读文本|播放例句/ })).toHaveCount(0);
  await page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true }).click();
  await page.locator('.translation-source').getByRole('button', { name: /播放例句: Hello/ }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preview').map((call) => call.args)))
    .toEqual([{ text: 'Hello', language: 'en' }]);
});

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  for (const language of ['fr', 'en']) {
    test(`${theme} ${language} source and translation use model speech`, async ({ page }) => {
      const value = language === 'en' ? 'Hello world' : 'Bonjour';
      const target = language === 'en' ? 'fr' : 'en', translated = target === 'en' ? 'Hello world' : 'Bonjour';
      await nativeFixture(page, {
        interface_preferences: [{ value: { locale: 'zh', theme } }],
        translation_settings: [{ value: { preferences: { active_provider: 'openai_compatible', source_language: language, target_language: target,
          deepl: { tier: 'free' }, openai_compatible: { base_url: 'https://example.com/v1', model: 'test' } },
          keys: { deepl: 'missing', openai_compatible: 'configured' } } }],
        translation_execute: [{ value: { text: translated, source: language, target } }],
        speech_preview: [{ error: 'Local speech resources are unavailable' }],
      });
      await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
      await page.getByLabel('原文', { exact: true }).fill(value);
      await page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true }).click();
      await expect(page.locator('.translation-output pre')).toHaveText(translated);
      for (const side of ['source', 'output']) {
        await page.locator(`.translation-${side}`).getByRole('button', { name: /播放例句|朗读文本/ }).click();
        await expect(page.locator(`.translation-${side} [role="alert"]`)).toContainText('Local speech resources are unavailable');
      }
      const calls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preview'));
      expect(calls).toHaveLength(2);
      expect(calls[0]?.args).toEqual({ text: value, ...(language === 'en' ? { language } : {}) });
      expect(calls[1]?.args).toEqual({ text: translated, ...(target === 'en' ? { language: target } : {}) });
    });
  }

  test(`${theme} dictionary file selectors use theme colors and retain import`, async ({ page }, testInfo) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }],
      dictionary_settings: [{ value: ['builtin-core', 'mdx-1'].map((id) => ({ id, title: id === 'builtin-core' ? 'Lexique FR–EN–ZH' : id, content_hash: null, availability: id === 'mdx-1' ? 'missing' : 'available' })) }],
      dictionary_import: [{ error: { code: 'corrupt', message: 'Test import reached' } }],
    });
    await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click();
    await page.getByRole('tab', { name: '词典与资源', exact: true }).click();
    const inputs = page.locator('.dictionary-settings input[type="file"]');
    await expect(inputs).toHaveCount(2);
    for (const input of await inputs.all()) {
      const colors = await input.evaluate((element) => {
        const style = getComputedStyle(element, '::file-selector-button');
        const app = getComputedStyle(document.querySelector('.app')!);
        return { background: style.backgroundColor, color: style.color, primary: app.getPropertyValue('--lx-primary').trim(),
          height: parseFloat(style.minHeight), radius: parseFloat(style.borderRadius) };
      });
      expect(colors.background).toBe(colors.primary.startsWith('#') ? await page.locator('.settings-pane .lx-button').first().evaluate((element) => getComputedStyle(element).backgroundColor) : colors.primary);
      expect(colors.height).toBeGreaterThanOrEqual(44);
      expect(colors.radius).toBeGreaterThan(0);
    }
    await page.screenshot({ path: testInfo.outputPath('dictionary-files.png'), fullPage: true });
    await page.locator('#dictionary-import').setInputFiles({ name: 'test.mdx', mimeType: 'application/octet-stream', buffer: Buffer.from('test') });
    await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_import').length)).toBe(1);
    await expect(page.locator('#dictionary-import')).toHaveValue('');
    await page.setViewportSize({ width: 720, height: 900 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.screenshot({ path: testInfo.outputPath('dictionary-files-compact.png'), fullPage: true });
  });
}
