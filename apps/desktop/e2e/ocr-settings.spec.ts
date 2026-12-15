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
  await expect(pane.locator('.ocr-apple-vision-settings')).toHaveCount(0);

  const fallbackToggle = pane.getByLabel('失败时自动回退到本机默认离线引擎', { exact: true });
  await expect(fallbackToggle).not.toBeChecked();
  await fallbackToggle.check();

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
    auto_fallback_to_local: true,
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

test('Settings OCR tab shows Apple Vision controls on macOS 13+ and invokes Screen Recording settings', async ({ page }) => {
  await nativeFixture(page, {
    ocr_available_engines: [{
      value: [
        { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
        { engine_id: 'apple_vision', supported: true, status: 'permission_denied', reason: 'Screen Recording required', supports_auto_language_detection: true },
        { engine_id: 'onnx_local', supported: true, status: 'need_download', reason: null },
        { engine_id: 'tencent_cloud', supported: true, status: 'need_config', reason: null },
        { engine_id: 'ai_vision', supported: true, status: 'need_config', reason: null },
      ],
    }],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');
  const pane = page.locator('.settings-pane[data-state="active"]');
  const appleSection = pane.locator('.ocr-apple-vision-settings');
  await expect(appleSection).toBeVisible();
  await expect(appleSection).toContainText('未授权');
  await expect(appleSection.getByLabel('自动检测语种（macOS 13+）', { exact: true })).toBeChecked();

  await appleSection.getByRole('button', { name: '打开系统设置 → 屏幕录制', exact: true }).click();
  const opened = await page.evaluate(() =>
    window.testNative.calls.some((call) => call.command === 'ocr_open_screen_recording_settings'));
  expect(opened).toBe(true);

  await appleSection.getByRole('combobox', { name: '识别模式', exact: true }).selectOption('fast');
  await appleSection.getByLabel('启用语言纠正', { exact: true }).uncheck();
  await appleSection.getByLabel('自动检测语种（macOS 13+）', { exact: true }).uncheck();
  await appleSection.getByLabel('优先语种列表（逗号分隔）', { exact: true }).fill('fr-FR, en-US');
  await pane.getByRole('button', { name: '保存 OCR 设置', exact: true }).click();

  const updateCall = await page.evaluate(() =>
    window.testNative.calls.find((call) => call.command === 'ocr_settings' && call.args?.update));
  expect(updateCall?.args?.update).toMatchObject({
    apple_vision: {
      recognition_level: 'fast',
      uses_language_correction: false,
      automatically_detects_language: false,
      recognition_languages: ['fr-FR', 'en-US'],
    },
  });
});

test('Settings OCR tab hides macOS 13+ auto language detection toggle on macOS 12', async ({ page }) => {
  await nativeFixture(page, {
    ocr_available_engines: [{
      value: [
        { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
        { engine_id: 'apple_vision', supported: true, status: 'ready', reason: null, supports_auto_language_detection: false },
      ],
    }],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');
  const appleSection = page.locator('.settings-pane[data-state="active"] .ocr-apple-vision-settings');
  await expect(appleSection).toBeVisible();
  await expect(appleSection.getByLabel('自动检测语种（macOS 13+）', { exact: true })).toHaveCount(0);
  await expect(appleSection.getByLabel('优先语种列表（逗号分隔）', { exact: true })).toHaveValue('fr-FR, en-US, zh-Hans');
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
