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
  await pane.getByRole('tab', { name: '内置识别', exact: true }).click();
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
  await pane.getByRole('tab', { name: '内置识别', exact: true }).click();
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
  await page.getByRole('tab', { name: '内置识别', exact: true }).click();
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

test('Settings OCR Tencent Cloud section renders privacy notice, masked credentials, clear, and connection test', async ({ page }) => {
  await nativeFixture(page, {
    ocr_test_tencent_cloud: [
      { value: { host: 'ocr.tencentcloudapi.com', elapsed_ms: 112, detected_text: 'OK' } },
      { error: { code: 'auth_failed', message: 'AuthFailure.SignatureFailure' } },
    ],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');
  const pane = page.locator('.settings-pane[data-state="active"]');
  const tencent = pane.locator('.ocr-tencent-settings');
  await pane.getByRole('tab', { name: '腾讯云 OCR', exact: true }).click();
  await expect(tencent).toBeVisible();
  await expect(tencent.locator('.ocr-privacy-notice')).toContainText('上传至腾讯云服务器');

  await tencent.getByRole('combobox', { name: '接口版本', exact: true }).selectOption('general_accurate');
  await tencent.getByRole('combobox', { name: '服务地域', exact: true }).selectOption('ap-shanghai');
  await tencent.getByRole('combobox', { name: '识别语种（标准版）', exact: true }).selectOption('fre');
  await tencent.getByLabel('超时时长（秒）', { exact: true }).fill('20');

  const secretId = tencent.getByLabel('SecretId', { exact: true });
  const secretKey = tencent.getByLabel('SecretKey', { exact: true });
  await expect(secretId).toHaveAttribute('type', 'password');
  await expect(secretKey).toHaveAttribute('type', 'password');
  await expect(tencent).toContainText('已保存的凭据状态: 未配置');

  await secretId.fill('AKIDdemoSecretId');
  await secretKey.fill('DemoSecretKeyValue');
  await tencent.getByRole('button', { name: '测试连接', exact: true }).click();
  await expect(tencent.locator('[role="status"]')).toContainText('连接成功: ocr.tencentcloudapi.com · 112 ms (OK)');

  await pane.getByRole('button', { name: '保存 OCR 设置', exact: true }).click();
  await expect(tencent).toContainText('已保存的凭据状态: 已配置');
  await expect(secretId).toHaveValue('');
  await expect(secretKey).toHaveValue('');

  const engineSelect = pane.locator('.settings-tab-panel').first().locator('select').first();
  await expect(engineSelect.locator('option[value="tencent_cloud"]')).toHaveText('腾讯云 OCR (就绪)');

  const savedCredCall = await page.evaluate(() =>
    window.testNative.calls.find((call) => call.command === 'ocr_tencent_credentials' && call.args?.update));
  expect(savedCredCall?.args?.update).toEqual({ secret_id: 'AKIDdemoSecretId', secret_key: 'DemoSecretKeyValue' });

  await tencent.getByRole('button', { name: '测试连接', exact: true }).click();
  await expect(tencent.locator('[role="status"]')).toContainText('连接测试失败：OCR 凭据认证失败');

  await tencent.getByRole('button', { name: '清除凭据', exact: true }).click();
  await expect(tencent).toContainText('已保存的凭据状态: 未配置');
  await expect(engineSelect.locator('option[value="tencent_cloud"]')).toHaveText('腾讯云 OCR (待配置)');
});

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
  await page.getByRole('tab', { name: 'AI 视觉', exact: true }).click();
  await expect(privacy).toHaveAttribute('data-privacy', 'remote');

  await section.getByRole('combobox', { name: '绑定 AI 提供商配置', exact: true }).selectOption('local-ollama');
  await expect(privacy).toHaveAttribute('data-privacy', 'local');
  await expect(privacy).toContainText('截图仅发送到本机服务');
  await expect(privacy).toContainText('不上传外部服务器');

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

test('Settings tab switch refreshes AI profiles in OCR and clears secret drafts on both OCR and Services tabs', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');

  // 1. Visit OCR tab first (no AI profiles yet), and type unsaved Tencent secrets.
  await openSettings(page, 'ocr');
  const ocrPane = page.locator('.settings-pane[data-state="active"]');
  const aiSelect = ocrPane.locator('.ocr-ai-vision-settings').getByRole('combobox', { name: '绑定 AI 提供商配置', exact: true });
  await ocrPane.getByRole('tab', { name: 'AI 视觉', exact: true }).click();
  await expect(aiSelect.locator('option')).toHaveCount(1);
  await ocrPane.getByRole('tab', { name: '腾讯云 OCR', exact: true }).click();
  await ocrPane.locator('.ocr-tencent-settings').getByLabel('SecretId', { exact: true }).fill('unsaved-secret-id');
  await ocrPane.locator('.ocr-tencent-settings').getByLabel('SecretKey', { exact: true }).fill('unsaved-secret-key');

  // 2. Switch to AI & Services, create and save a new AI profile, and leave an unsaved draft API key.
  await openSettings(page, 'services');
  const servicesPane = page.locator('.settings-pane[data-state="active"]');
  await servicesPane.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await servicesPane.getByRole('button', { name: '新增 AI 配置', exact: true }).click();
  const profileCard = servicesPane.locator('[data-testid="ai-provider-profiles"] fieldset').first();
  await profileCard.getByLabel('配置名称').fill('Fresh VLM');
  await profileCard.getByLabel('服务地址 (Base URL)').fill('http://localhost:11434/v1');
  await profileCard.getByLabel('默认模型').fill('qwen2.5-vl');
  await profileCard.getByRole('button', { name: '保存配置', exact: true }).click();
  await profileCard.getByLabel('替换 API 密钥').fill('unsaved-ai-draft-key');
  await servicesPane.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await servicesPane.getByRole('group', { name: 'DeepL', exact: true }).getByLabel('替换 API 密钥').fill('unsaved-deepl-draft-key');

  // 3. Switch back to OCR: AI profile list must refresh with "Fresh VLM" and Tencent secret drafts must be cleared.
  await openSettings(page, 'ocr');
  const activeOcrPane = page.locator('.settings-pane[data-state="active"]');
  await activeOcrPane.getByRole('tab', { name: 'AI 视觉', exact: true }).click();
  await expect(activeOcrPane.locator('.ocr-ai-vision-settings').getByRole('combobox', { name: '绑定 AI 提供商配置', exact: true }).locator('option', { hasText: 'Fresh VLM' })).toHaveCount(1);
  await activeOcrPane.getByRole('tab', { name: '腾讯云 OCR', exact: true }).click();
  await expect(activeOcrPane.locator('.ocr-tencent-settings').getByLabel('SecretId', { exact: true })).toHaveValue('');
  await expect(activeOcrPane.locator('.ocr-tencent-settings').getByLabel('SecretKey', { exact: true })).toHaveValue('');

  // 4. Switch back to Services: both AI Profile and DeepL secret draft inputs must be cleared.
  await openSettings(page, 'services');
  const activeServicesPane = page.locator('.settings-pane[data-state="active"]');
  await activeServicesPane.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await expect(activeServicesPane.locator('[data-testid="ai-provider-profiles"] fieldset').first().getByLabel('替换 API 密钥')).toHaveValue('');
  await activeServicesPane.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await expect(activeServicesPane.getByRole('group', { name: 'DeepL', exact: true }).getByLabel('替换 API 密钥')).toHaveValue('');
});
