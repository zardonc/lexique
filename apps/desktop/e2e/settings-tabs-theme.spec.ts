import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { openSettings } from './interface-controls';

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) for (const width of [1180, 360]) {
  test(`${theme} categorized settings and scrollbars fit ${width}px`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: 800 });
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }] });
    await page.goto('/');
    for (const group of ['dictionaries', 'ocr', 'services']) {
      await openSettings(page, group);
      const pane = page.locator('.settings-pane[data-state="active"]');
      const tabs = pane.locator('.settings-tab-strip').getByRole('tab');
      for (let index = 0; index < await tabs.count(); index++) {
        const tab = tabs.nth(index);
        await tab.click();
        await expect(tab).toHaveAttribute('aria-selected', 'true');
        await expect(pane.locator('.settings-tab-panel:not([hidden])')).toHaveCount(1);
        await tab.hover();
        expect(await tab.evaluate((node) => {
          const style = getComputedStyle(node);
          return style.color !== style.backgroundColor && style.borderBottomColor !== 'rgba(0, 0, 0, 0)';
        })).toBe(true);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
        await page.screenshot({ path: testInfo.outputPath(`${group}-${index}.png`), animations: 'disabled' });
      }
    }
    const scrollbar = await page.locator('.workspace').evaluate((node) => {
      const thumb = getComputedStyle(node, '::-webkit-scrollbar-thumb');
      const track = getComputedStyle(node, '::-webkit-scrollbar-track');
      const style = getComputedStyle(node);
      return { thumb: thumb.backgroundColor, track: track.backgroundColor, width: getComputedStyle(node, '::-webkit-scrollbar').width, radius: thumb.borderRadius, expectedThumb: style.getPropertyValue('--lx-scrollbar-thumb').trim() };
    });
    expect(scrollbar.width).toBe('12px');
    expect(scrollbar.thumb).not.toBe(scrollbar.track);
    expect(scrollbar.radius).toBe('9999px');
  });
}

test('settings tabs preserve ordinary drafts, clear keys, and support keyboard navigation', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await openSettings(page, 'services');
  const pane = page.locator('.settings-pane[data-state="active"]');
  await pane.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await pane.getByLabel('替换 API 密钥', { exact: true }).fill('unsaved-fixture-key');
  await pane.getByRole('tab', { name: 'AI 翻译', exact: true }).click();
  await pane.getByLabel('翻译模型覆写（可选）').fill('draft-model');
  await pane.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await expect(pane.getByLabel('替换 API 密钥', { exact: true })).toHaveValue('');
  await page.keyboard.press('ArrowRight');
  await expect(pane.getByRole('tab', { name: 'AI 翻译', exact: true })).toBeFocused();
  await expect(pane.getByLabel('翻译模型覆写（可选）')).toHaveValue('draft-model');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && call.args?.preferences))).toHaveLength(0);
  await openSettings(page, 'ocr');
  const ocrPane = page.locator('.settings-pane[data-state="active"]');
  await ocrPane.getByRole('tab', { name: '腾讯云 OCR', exact: true }).click();
  await ocrPane.getByLabel('SecretKey', { exact: true }).fill('unsaved-tencent-key');
  await ocrPane.getByRole('tab', { name: '内置识别', exact: true }).click();
  await ocrPane.getByRole('combobox', { name: '识别语种', exact: true }).selectOption('fra');
  await ocrPane.getByRole('tab', { name: '腾讯云 OCR', exact: true }).click();
  await expect(ocrPane.getByLabel('SecretKey', { exact: true })).toHaveValue('');
  await ocrPane.getByRole('tab', { name: '内置识别', exact: true }).click();
  await expect(ocrPane.getByRole('combobox', { name: '识别语种', exact: true })).toHaveValue('fra');
});
