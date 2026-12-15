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

