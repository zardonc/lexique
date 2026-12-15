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

const aiProfilesFixture = [
  { id: 'local-ollama', name: 'Local Ollama', protocol: 'openai_compatible', base_url: 'http://localhost:11434/v1', default_model: 'qwen2.5-vl', api_key_state: 'missing' },
  { id: 'cloud-vlm', name: 'Cloud VLM', protocol: 'openai_compatible', base_url: 'https://api.example.com/v1', default_model: 'gpt-4o', api_key_state: 'configured' },
];

test('Settings AI Vision section distinguishes local vs remote privacy, saves options, and runs 64x32 vision test', async ({ page }) => {
  await nativeFixture(page, {
    ai_provider_settings: [{ value: { profiles: aiProfilesFixture } }],
    ocr_test_ai_vision: [
      { value: { host: 'localhost', model: 'qwen2.5-vl-7b', text: 'OK', elapsed_ms: 215 } },
      { error: { code: 'auth_failed', message: 'Invalid API key' } },
    ],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');

  const section = page.locator('.ocr-ai-vision-settings'), privacy = section.locator('.ocr-privacy-notice');
  await expect(privacy).toHaveAttribute('data-privacy', 'remote');

  await section.getByRole('combobox', { name: '绑定 AI 提供商配置', exact: true }).selectOption('local-ollama');
  await expect(privacy).toHaveAttribute('data-privacy', 'local');
  await expect(privacy).toContainText('本机回环地址');

  await section.getByLabel('视觉模型覆写（留空使用配置默认模型）', { exact: true }).fill('qwen2.5-vl-7b');
  await section.getByRole('combobox', { name: '默认视觉识别预设', exact: true }).selectOption('structured_markdown');
  await section.getByLabel('自定义 Prompt', { exact: true }).fill('Preserve French accents.');
  await section.getByLabel('图片最大边长（px）', { exact: true }).fill('1536');
  await section.getByLabel('JPEG 压缩质量（10–100）', { exact: true }).fill('80');
  await section.getByLabel('启用 SSE 流式输出到原文框', { exact: true }).uncheck();
  await section.getByLabel('超时时间（秒）', { exact: true }).fill('45');

  await section.getByRole('button', { name: '测试视觉能力', exact: true }).click();
  await expect(section.getByRole('status')).toContainText('视觉能力测试通过: localhost · qwen2.5-vl-7b · 215 ms (OK)');

  await section.getByRole('combobox', { name: '绑定 AI 提供商配置', exact: true }).selectOption('cloud-vlm');
  await expect(privacy).toHaveAttribute('data-privacy', 'remote');
  await section.getByRole('button', { name: '测试视觉能力', exact: true }).click();
  await expect(section.getByRole('status')).toContainText('OCR 凭据认证失败');

  await page.getByRole('button', { name: '保存 OCR 设置', exact: true }).click();
  const updateCall = await page.evaluate(() => window.testNative.calls.find((call) => call.command === 'ocr_settings' && call.args?.update));
  expect(updateCall?.args?.update).toMatchObject({
    ai_vision: {
      profile_id: 'cloud-vlm', model_override: 'qwen2.5-vl-7b', preset: 'structured_markdown',
      custom_prompt: 'Preserve French accents.', max_image_side: 1536, jpeg_quality: 80, stream: false, timeout_seconds: 45,
    },
  });
});
