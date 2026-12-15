import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { openSettings } from './interface-controls';

test('Settings splits shortcuts and adds OCR tab with platform-filtered engines and Web Worker controls', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await openSettings(page, 'shortcuts');
  await expect(page.locator('[data-settings-group="shortcuts"]')).toHaveText('取词与快捷键');
  await expect(page.locator('.settings-menu [role="tab"]')).toHaveCount(9);

  await openSettings(page, 'ocr');
  const pane = page.locator('.settings-pane[data-state="active"]');
  await expect(pane.getByRole('heading', { name: 'OCR', exact: true })).toBeVisible();

  const engineSelect = pane.getByRole('combobox', { name: '默认 OCR 引擎', exact: true });
  await expect(engineSelect.locator('option[value="web_worker"]')).toHaveCount(1);
  await expect(engineSelect.locator('option[value="apple_vision"]')).toHaveCount(0);
  await expect(engineSelect.locator('option[value="onnx_local"]')).toHaveCount(1);

  await pane.getByLabel('合并孤立断行', { exact: true }).check();
  await pane.getByRole('combobox', { name: '识别语种', exact: true }).selectOption('fra');
  await pane.getByLabel('小图 2× 放大', { exact: true }).uncheck();
  await pane.getByLabel('暗色自动反色', { exact: true }).uncheck();
  await pane.getByLabel('自适应二值化', { exact: true }).check();
  await pane.getByRole('combobox', { name: '页面分割模式（PSM）', exact: true }).selectOption('single_line');
  await pane.getByLabel('空闲释放时长（分钟）', { exact: true }).fill('15');
  await pane.getByRole('button', { name: '保存 OCR 设置', exact: true }).click();

  const updateCall = await page.evaluate(() =>
    window.testNative.calls.find((call) => call.command === 'ocr_settings' && call.args?.update));
  expect(updateCall?.args?.update).toMatchObject({
    active_engine: 'web_worker',
    merge_line_breaks: true,
    web_worker: {
      languages: 'fra',
      upscale_small_images: false,
      auto_invert_dark: false,
      adaptive_threshold: true,
      psm_mode: 'single_line',
      idle_timeout_minutes: 15,
    },
  });
});

test('Settings OCR tab shows explicit browser preview notice outside desktop runtime', async ({ page }) => {
  await page.goto('/');
  await openSettings(page, 'ocr');
  const pane = page.locator('.settings-pane[data-state="active"]');
  await expect(pane).toContainText('浏览器预览');
  await expect(pane.getByRole('button', { name: '保存 OCR 设置', exact: true })).toHaveCount(0);
});

for (const locale of [
  { code: 'zh', shortcuts: '取词与快捷键', heading: 'OCR', save: '保存 OCR 设置' },
  { code: 'en', shortcuts: 'Selection & shortcuts', heading: 'OCR', save: 'Save OCR settings' },
  { code: 'fr', shortcuts: 'Sélection et raccourcis', heading: 'OCR', save: 'Enregistrer les réglages OCR' },
]) {
  test(`Settings OCR tab localizes in ${locale.code}`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: locale.code, theme: 'neo_ink' } }] });
    await page.goto('/');
    await openSettings(page, 'ocr');
    await expect(page.locator('[data-settings-group="shortcuts"]')).toHaveText(locale.shortcuts);
    const pane = page.locator('.settings-pane[data-state="active"]');
    await expect(pane.getByRole('heading', { name: locale.heading, exact: true })).toBeVisible();
    await expect(pane.getByRole('button', { name: locale.save, exact: true })).toBeVisible();
  });
}

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) for (const width of [360, 1366]) {
  test(`OCR settings and translation quick switcher fit ${width}px in ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 768 });
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }] });
    await page.goto('/');
    await openSettings(page, 'ocr');
    await expect(page.locator('.settings-pane[data-state="active"]')).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.locator('.sidebar [data-page="5"]').click();
    await expect(page.getByRole('combobox', { name: 'OCR 引擎', exact: true })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  });
}
