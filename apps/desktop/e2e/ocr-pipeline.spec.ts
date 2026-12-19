import { expect, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { nativeFixture } from './native-fixture';

const imagePath = new URL('./fixtures/ocr-french.png', import.meta.url);
const image = { width: 948, height: 159, data_url: `data:image/png;base64,${readFileSync(imagePath).toString('base64')}` };

test('resident web worker stays warm across recognitions and consumes Rust-preprocessed payload', async ({ page }) => {
  await nativeFixture(page);
  let traineddataFetches = 0;
  await page.route('**/ocr/fra.traineddata', async (route) => {
    traineddataFetches++;
    await route.continue();
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img, recognize: true }), image);
  const field = page.getByLabel('原文', { exact: true });
  await expect(field).toHaveValue(/Où est le café \?/);
  expect(traineddataFetches).toBe(1);

  await field.fill('');
  await page.getByRole('button', { name: '识别文字', exact: true }).click();
  await expect(field).toHaveValue(/Où est le café \?/);
  expect(traineddataFetches).toBe(1);

  const ocrCalls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize'));
  expect(ocrCalls.length).toBe(2);
  const meta = page.locator('.ocr-meta');
  await expect(meta).toContainText('本地 Web Worker（内置）');
  await expect(meta).toContainText(/\d+\s*ms/);
});

test('quick OCR engine switcher re-recognizes cached screenshot in one click without changing global default', async ({ page }) => {
  await nativeFixture(page, {
    ocr_recognize: [
      { value: { kind: 'web_worker_payload', request_id: 1, image } },
      { value: { kind: 'result', request_id: 2, text: 'Bonjour depuis ONNX', engine_id: 'onnx_local', elapsed_ms: 142, confidence: 98.4, truncated: false, fallback_from: null } },
    ],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img, recognize: true }), image);
  const field = page.getByLabel('原文', { exact: true });
  await expect(field).toHaveValue(/Où est le café \?/);

  const switcher = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await expect(switcher.locator('option[value="apple_vision"]')).toHaveCount(0);
  await switcher.selectOption('onnx_local');

  await expect(field).toHaveValue('Bonjour depuis ONNX');
  const meta = page.locator('.ocr-meta');
  await expect(meta).toContainText('本地 ONNX（Rapid / Paddle）');
  await expect(meta).toContainText('142 ms');
  await expect(meta).toContainText('98%');

  const updates = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ocr_settings' && call.args?.update));
  expect(updates).toEqual([]);
  const captures = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ocr_capture'));
  expect(captures).toEqual([]);
});

test('structured OCR errors expose recovery actions and fallback badge is visible', async ({ page }) => {
  await nativeFixture(page, {
    ocr_recognize: [
      { error: { code: 'model_missing', message: 'Local ONNX model pack is not installed' } },
      { value: { kind: 'result', request_id: 2, text: 'Texte de secours', engine_id: 'web_worker', elapsed_ms: 95, confidence: 88, truncated: false, fallback_from: { engine_id: 'tencent_cloud', error_code: 'network_error' } } },
    ],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);

  const switcher = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await switcher.selectOption('onnx_local');

  const alert = page.locator('.ocr-error-alert');
  await expect(alert).toContainText('所需本地 OCR 模型未安装');
  await expect(alert.getByRole('button', { name: '前往 OCR 设置', exact: true })).toBeVisible();
  await expect(alert.getByRole('button', { name: '重试', exact: true })).toBeVisible();

  await alert.getByRole('button', { name: '重试', exact: true }).click();
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Texte de secours');
  await expect(page.locator('.ocr-meta')).toContainText('已回退至');
  await expect(page.locator('.ocr-meta')).toContainText('腾讯云 OCR');

  await switcher.selectOption('onnx_local');
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 3, image: img }), image);
});

test('structured OCR error recovery CTA opens OCR settings tab directly', async ({ page }) => {
  await nativeFixture(page, {
    ocr_recognize: [{ error: { code: 'unconfigured', message: 'AI Vision OCR is not configured' } }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);
  await page.getByRole('combobox', { name: 'OCR 引擎', exact: true }).selectOption('ai_vision');
  await page.locator('.ocr-error-alert').getByRole('button', { name: '前往 OCR 设置', exact: true }).click();
  await expect(page.locator('[data-settings-group="ocr"]')).toHaveAttribute('aria-selected', 'true');
});

test('translation quick switcher shows ready Tencent Cloud OCR and re-recognizes cached screenshot', async ({ page }) => {
  await nativeFixture(page, {
    ocr_available_engines: [{
      value: [
        { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
        { engine_id: 'apple_vision', supported: false, status: 'need_config', reason: 'Apple Vision is only available on macOS' },
        { engine_id: 'onnx_local', supported: true, status: 'need_download', reason: 'Local ONNX model pack is not installed' },
        { engine_id: 'tencent_cloud', supported: true, status: 'ready', reason: null },
        { engine_id: 'ai_vision', supported: true, status: 'need_config', reason: 'AI Vision OCR is not configured' },
      ],
    }],
    ocr_recognize: [{
      value: {
        kind: 'result', request_id: 2, text: 'Bonjour depuis Tencent Cloud',
        engine_id: 'tencent_cloud', elapsed_ms: 215, confidence: 99, truncated: false, fallback_from: null,
      },
    }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const switcher = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await expect(switcher.locator('option[value="tencent_cloud"]')).toHaveText('腾讯云 OCR');

  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);
  await switcher.selectOption('tencent_cloud');

  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Bonjour depuis Tencent Cloud');
  await expect(page.locator('.ocr-meta')).toContainText('腾讯云 OCR');
  await expect(page.locator('.ocr-meta')).toContainText('215 ms');
  await expect(page.locator('.ocr-meta')).toContainText('99%');
});

test('web_worker_payload one-way fallback renders visible badge naming both engines', async ({ page }) => {
  await nativeFixture(page, {
    ocr_recognize: [{
      value: {
        kind: 'web_worker_payload',
        request_id: 1,
        image,
        fallback_from: { engine_id: 'onnx_local', error_code: 'model_missing' },
      },
    }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img, recognize: true }), image);
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue(/Où est le café \?/, { timeout: 15_000 });
  const badge = page.locator('.ocr-fallback-badge');
  await expect(badge).toBeVisible();
  await expect(badge).toContainText('本地 Web Worker（内置）');
  await expect(badge).toContainText('本地 ONNX（Rapid / Paddle）');
});

test('permission_denied error exposes macOS Screen Recording settings button without local fallback', async ({ page }) => {
  await nativeFixture(page, {
    ocr_available_engines: [{
      value: [
        { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
        { engine_id: 'apple_vision', supported: true, status: 'permission_denied', reason: 'Screen Recording required', supports_auto_language_detection: true },
      ],
    }],
    ocr_recognize: [{ error: { code: 'permission_denied', message: 'Allow Lexique in Screen Recording' } }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);
  await page.getByRole('combobox', { name: 'OCR 引擎', exact: true }).selectOption('apple_vision');

  const alert = page.locator('.ocr-error-alert');
  await expect(alert).toContainText('缺少屏幕录制或系统识别权限');
  await expect(alert.getByRole('button', { name: '使用本地引擎重识别', exact: true })).toHaveCount(0);
  await alert.getByRole('button', { name: '打开系统屏幕录制设置', exact: true }).click();
  const opened = await page.evaluate(() =>
    window.testNative.calls.some((call) => call.command === 'ocr_open_screen_recording_settings'));
  expect(opened).toBe(true);
});

const aiVisionEngines = [
  { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
  { engine_id: 'onnx_local', supported: true, status: 'need_download', reason: 'Install model' },
  { engine_id: 'tencent_cloud', supported: true, status: 'need_config', reason: 'Unconfigured' },
  { engine_id: 'ai_vision', supported: true, status: 'ready', reason: null },
];

const aiVisionStreamReplies = [
  { gate: 'ai-stream-1', value: { kind: 'result', request_id: 1, text: '# Titre\n\n| Col |\n| --- |\n| Val |', engine_id: 'ai_vision', elapsed_ms: 410, confidence: null, truncated: false, fallback_from: null } },
  { gate: 'ai-stream-2', value: { kind: 'result', request_id: 2, text: '$$E = mc^2$$', engine_id: 'ai_vision', elapsed_ms: 300, confidence: null, truncated: false, fallback_from: null } },
];

test('invalid OCR stream payload is visible and cancels the request without overwriting later edits', async ({ page }) => {
  await nativeFixture(page, { ocr_available_engines: [{ value: aiVisionEngines }], ocr_recognize: aiVisionStreamReplies });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);
  await page.getByRole('combobox', { name: 'OCR 引擎', exact: true }).selectOption('ai_vision');
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize').length)).toBe(1);
  const requestId = await page.evaluate(() => (window.testNative.calls.find((call) => call.command === 'ocr_recognize')?.args?.request as { request_id: number }).request_id);
  await page.evaluate((id) => window.testNative.emit('ocr-stream', { request_id: id, engine_id: 'ai_vision', delta: 42, truncated: false }), requestId);
  await expect(page.locator('.ocr-error-alert')).toContainText('delta');
  await expect.poll(() => page.evaluate((id) => window.testNative.calls.some((call) => call.command === 'ocr_cancel' && call.args?.requestId === id), requestId)).toBe(true);
  const field = page.getByLabel('原文', { exact: true });
  await field.fill('Texte corrigé');
  await page.evaluate(() => window.testNative.release('ai-stream-1'));
  await expect(field).toHaveValue('Texte corrigé');
});

test('AI Vision preset menu exposes 4 presets, streams SSE deltas, and aborts cleanly on user edit', async ({ page }) => {
  await nativeFixture(page, { ocr_available_engines: [{ value: aiVisionEngines }], ocr_recognize: aiVisionStreamReplies });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const switcher = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await switcher.selectOption('ai_vision');
  const presets = page.getByRole('combobox', { name: 'AI 视觉识别预设', exact: true });
  for (const preset of ['plain_text', 'structured_markdown', 'formula_latex', 'table_markdown']) {
    await expect(presets.locator(`option[value="${preset}"]`)).toHaveCount(1);
  }
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);
  await presets.selectOption('structured_markdown');
  await expect.poll(async () => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize').length)).toBe(1);
  const firstCall = await page.evaluate(() => window.testNative.calls.find((call) => call.command === 'ocr_recognize'));
  const firstReqId = (firstCall?.args?.request as { request_id: number }).request_id;
  expect(firstCall?.args?.request).toMatchObject({ engine_id: 'ai_vision', ai_vision_preset: 'structured_markdown' });

  const field = page.getByLabel('原文', { exact: true });
  await page.evaluate((id) => window.testNative.emit('ocr-stream', { request_id: id, engine_id: 'ai_vision', delta: '# Titre\n\n', truncated: false }), firstReqId);
  await expect(field).toHaveValue('# Titre\n\n');
  await page.evaluate((id) => window.testNative.emit('ocr-stream', { request_id: id, engine_id: 'ai_vision', delta: '| Col |\n| --- |\n| Val |', truncated: false }), firstReqId);
  await expect(field).toHaveValue('# Titre\n\n| Col |\n| --- |\n| Val |');
  await page.evaluate(() => window.testNative.release('ai-stream-1'));
  await expect(page.locator('.ocr-meta')).toContainText('AI 视觉识别 · 结构化 Markdown');

  await presets.selectOption('formula_latex');
  await expect.poll(async () => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize').length)).toBe(2);
  const secondCall = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize')[1]);
  const secondReqId = (secondCall?.args?.request as { request_id: number }).request_id;
  expect(secondCall?.args?.request).toMatchObject({ engine_id: 'ai_vision', ai_vision_preset: 'formula_latex' });

  await page.evaluate((id) => window.testNative.emit('ocr-stream', { request_id: id, engine_id: 'ai_vision', delta: '$$E = ', truncated: false }), secondReqId);
  await expect(field).toHaveValue('$$E = ');
  await field.fill('User edited text');
  await page.evaluate((id) => window.testNative.emit('ocr-stream', { request_id: id, engine_id: 'ai_vision', delta: 'mc^2$$', truncated: false }), secondReqId);
  await page.evaluate(() => window.testNative.release('ai-stream-2'));
  await expect(field).toHaveValue('User edited text');

  const cancelCalls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_cancel'));
  expect(cancelCalls.some((call) => call.args?.requestId === secondReqId)).toBe(true);
  expect(cancelCalls.every((call) => call.args?.requestId !== null)).toBe(true);
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_settings' && call.args?.update))).toEqual([]);
});

const onnxQuickFixture = {
  ocr_available_engines: [{
    value: [
      { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
      { engine_id: 'onnx_local', supported: true, status: 'ready', reason: null },
      { engine_id: 'tencent_cloud', supported: true, status: 'need_config', reason: 'Unconfigured' },
      { engine_id: 'ai_vision', supported: true, status: 'need_config', reason: 'Unconfigured' },
    ],
  }],
  ocr_onnx_status: [{
    value: {
      platform: 'windows-x64',
      manifest_version: '1.0.0',
      manifest_cached: true,
      runtime: {
        id: 'onnxruntime-windows-x64', kind: 'runtime', tier: null, language: null,
        installed_version: '1.23.2', available_version: '1.23.2', update_available: false, size: null, download_available: false,
      },
      packs: [
        { id: 'rapidocr-latin-mobile', kind: 'pack', tier: 'mobile', language: 'latin', installed_version: '1.0.0', available_version: '1.0.0', update_available: false, size: null, download_available: false },
        { id: 'rapidocr-ch-mobile', kind: 'pack', tier: 'mobile', language: 'ch', installed_version: '1.0.0', available_version: '1.0.0', update_available: false, size: null, download_available: false },
        { id: 'paddleocr-latin-server', kind: 'pack', tier: 'server', language: 'latin', installed_version: '1.0.0', available_version: '1.0.0', update_available: false, size: null, download_available: false },
        { id: 'paddleocr-ch-server', kind: 'pack', tier: 'server', language: 'ch', installed_version: null, available_version: '1.0.0', update_available: false, size: null, download_available: false },
      ],
    },
  }],
  ocr_recognize: [
    { value: { kind: 'result', request_id: 2, text: 'Où est l’œuvre d’été ?', engine_id: 'onnx_local', elapsed_ms: 118, confidence: 97.2, truncated: false, fallback_from: null } },
  ],
};

test('quick OCR switcher uses the configured ONNX pack without adding model sub-items or overwriting defaults', async ({ page }) => {
  await nativeFixture(page, onnxQuickFixture);
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);

  const switcher = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await expect(switcher.locator('option[value="onnx_local"]')).toHaveCount(1);
  await expect(switcher.locator('option[value^="onnx_local:"]')).toHaveCount(0);

  await switcher.selectOption('onnx_local');
  const field = page.getByLabel('原文', { exact: true });
  await expect(field).toHaveValue('Où est l’œuvre d’été ?');
  await expect(page.locator('.ocr-meta')).toContainText('本地 ONNX（Rapid / Paddle） · 轻量 · 法语 / 拉丁');
  await expect(page.locator('.ocr-meta')).toContainText('118 ms');

  const recognizeCalls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize'));
  expect(recognizeCalls).toHaveLength(1);
  expect(recognizeCalls[0]?.args?.request).toMatchObject({ engine_id: 'onnx_local', onnx_tier: null, onnx_language_pack: null });
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_settings' && call.args?.update))).toEqual([]);
});

test('quick switcher shows unready-engine guidance with one-click OCR settings CTA even without a cached screenshot', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();

  const switcher = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await expect(page.locator('.ocr-unready-hint')).toHaveCount(0);

  await switcher.selectOption('onnx_local');
  const hint = page.locator('.ocr-unready-hint');
  await expect(hint).toBeVisible();
  await expect(hint).toContainText('本地 ONNX（Rapid / Paddle）');
  await expect(hint).toContainText('需下载模型');

  await hint.getByRole('button', { name: '前往 OCR 设置', exact: true }).click();
  await expect(page.locator('[data-settings-group="ocr"]')).toHaveAttribute('aria-selected', 'true');
});

test('OCR capability probe failures are surfaced visibly instead of being silently swallowed', async ({ page }) => {
  await nativeFixture(page, {
    ocr_onnx_status: [{ error: 'Corrupt ONNX metadata on disk' }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();

  const alert = page.locator('.ocr-error-alert');
  await expect(alert).toBeVisible();
  await expect(alert).toContainText('Corrupt ONNX metadata on disk');
});

test('superseding an in-flight OCR request cancels only the prior request_id and hotkey capture refreshes stale preferences', async ({ page }) => {
  await nativeFixture(page, {
    ocr_available_engines: [{
      value: [
        { engine_id: 'web_worker', supported: true, status: 'ready', reason: null },
        { engine_id: 'tencent_cloud', supported: true, status: 'ready', reason: null },
        { engine_id: 'ai_vision', supported: true, status: 'ready', reason: null },
      ],
    }],
    ocr_recognize: [
      { gate: 'req-1', value: { kind: 'result', request_id: 2, text: 'Stale first', engine_id: 'tencent_cloud', elapsed_ms: 50, confidence: 90, truncated: false, fallback_from: null } },
      { value: { kind: 'result', request_id: 3, text: 'Fresh second', engine_id: 'ai_vision', elapsed_ms: 80, confidence: 95, truncated: false, fallback_from: null } },
      { value: { kind: 'result', request_id: 4, text: 'After settings update', engine_id: 'tencent_cloud', elapsed_ms: 60, confidence: 99, truncated: false, fallback_from: null } },
    ],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img }), image);

  const switcher = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await switcher.selectOption('tencent_cloud');
  await expect.poll(async () => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize').length)).toBe(1);
  const firstReqId = await page.evaluate(() => (window.testNative.calls.find((call) => call.command === 'ocr_recognize')?.args?.request as { request_id: number }).request_id);

  // Switch engine while first request is still in-flight: must cancel exact prior request_id, never null.
  await switcher.selectOption('ai_vision');
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Fresh second');
  const cancelCalls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_cancel'));
  expect(cancelCalls.some((call) => call.args?.requestId === firstReqId)).toBe(true);
  expect(cancelCalls.every((call) => call.args?.requestId !== null)).toBe(true);
  await page.evaluate(() => window.testNative.release('req-1'));

  // Edit OCR default engine in Settings, then trigger a hotkey capture directly without stale prefsRef.
  await page.locator('.sidebar [data-page="7"]').click();
  await page.locator('[data-settings-group="ocr"]').click();
  const pane = page.locator('.settings-pane[data-state="active"]');
  await pane.getByRole('combobox', { name: '默认 OCR 引擎', exact: true }).selectOption('tencent_cloud');
  await pane.getByRole('button', { name: '保存 OCR 设置', exact: true }).click();

  const settingsReadsBeforeCapture = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ocr_settings' && !call.args?.update).length);
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 4, image: img, recognize: true }), image);
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('After settings update');
  const settingsReadsAfterCapture = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ocr_settings' && !call.args?.update).length);
  expect(settingsReadsAfterCapture).toBeGreaterThan(settingsReadsBeforeCapture);
});

test('screen_permission capture failure shows System Settings CTA invoking ocr_open_screen_recording_settings', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate(() => window.testNative.emit('selection-input', {
    kind: 'failed', request: 1, code: 'screen_permission', message: 'Screen Recording permission denied',
  }));

  const card = page.locator('.translation-lookup-card');
  await expect(card).toContainText('需要屏幕录制权限');
  await card.getByRole('button', { name: '前往系统设置开启屏幕录制权限', exact: true }).click();
  const opened = await page.evaluate(() =>
    window.testNative.calls.some((call) => call.command === 'ocr_open_screen_recording_settings'));
  expect(opened).toBe(true);
});

test('auto PSM uses original single-line screenshot dimensions rather than preprocessed dimensions', async ({ page }) => {
  await page.addInitScript(() => {
    const messages: unknown[] = [];
    (window as unknown as { __ocrWorkerMessages?: unknown[] }).__ocrWorkerMessages = messages;
    const originalPostMessage = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function patchedPostMessage(this: Worker, message: unknown, ...rest: unknown[]) {
      messages.push(message);
      return originalPostMessage.apply(this, [message, ...(rest as [StructuredSerializeOptions?])]);
    };
  });
  const singleLineOriginal = { width: 300, height: 24, data_url: image.data_url };
  const singleLinePreprocessed = { width: 640, height: 88, data_url: image.data_url };
  const multiLinePreprocessed = { width: 988, height: 199, data_url: image.data_url };
  await nativeFixture(page, {
    ocr_recognize: [
      { value: { kind: 'web_worker_payload', request_id: 1, image: singleLinePreprocessed } },
      { value: { kind: 'web_worker_payload', request_id: 2, image: multiLinePreprocessed } },
    ],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();

  await page.evaluate(
    (img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img, recognize: true }),
    singleLineOriginal,
  );
  await expect(page.locator('.ocr-meta')).toContainText('本地 Web Worker（内置）', { timeout: 15_000 });
  const firstMessages = await page.evaluate(() =>
    (window as unknown as { __ocrWorkerMessages?: readonly { kind?: string; psm?: string; image?: string }[] }).__ocrWorkerMessages ?? []);
  const singleLineMsg = firstMessages.find((msg) => msg?.kind === 'recognize');
  expect(singleLineMsg?.psm).toBe('7');
  expect(singleLineMsg?.image).toBe(singleLinePreprocessed.data_url);

  await page.evaluate(
    (img) => window.testNative.emit('selection-input', { kind: 'image', request: 2, image: img, recognize: true }),
    image,
  );
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue(/Où est le café \?/, { timeout: 15_000 });
  const allMessages = await page.evaluate(() =>
    (window as unknown as { __ocrWorkerMessages?: readonly { kind?: string; psm?: string }[] }).__ocrWorkerMessages ?? []);
  const recognizeMsgs = allMessages.filter((msg) => msg?.kind === 'recognize');
  expect(recognizeMsgs).toHaveLength(2);
  expect(recognizeMsgs[1]?.psm).toBe('6');
});

test('editing source text after capture keeps preview visible and allows re-recognition without selection_cancel', async ({ page }) => {
  await nativeFixture(page, {
    ocr_recognize: [
      { value: { kind: 'result', request_id: 1, text: 'Première lecture', engine_id: 'web_worker', elapsed_ms: 40, confidence: 92, truncated: false, fallback_from: null } },
      { value: { kind: 'result', request_id: 2, text: 'Seconde lecture', engine_id: 'web_worker', elapsed_ms: 35, confidence: 95, truncated: false, fallback_from: null } },
    ],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 1, image: img, recognize: true }), image);
  const field = page.getByLabel('原文', { exact: true });
  await expect(field).toHaveValue('Première lecture');
  await expect(page.locator('.ocr-preview')).toBeVisible();

  await field.fill('Texte modifié');
  await expect(page.locator('.ocr-preview')).toBeVisible();
  expect(await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'selection_cancel').length)).toBe(0);
  expect(await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ocr_clear_cache').length)).toBe(0);

  await page.getByRole('button', { name: '识别文字', exact: true }).click();
  await expect(field).toHaveValue('Seconde lecture');
});
