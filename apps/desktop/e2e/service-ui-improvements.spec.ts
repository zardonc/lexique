import { expect, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { nativeFixture } from './native-fixture';
import { openSettings } from './interface-controls';

const preferences = { active_provider: 'deepl', source_language: 'fr', target_language: 'fr', deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' } };
const configured = { preferences, keys: { deepl: 'configured', openai_compatible: 'missing' } };
const image = { width: 948, height: 159, data_url: `data:image/png;base64,${readFileSync(new URL('./fixtures/ocr-french.png', import.meta.url)).toString('base64')}` };
const aiEngine = { engine_id: 'ai_vision', supported: true, status: 'ready', reason: null };
const workerEngine = { engine_id: 'web_worker', supported: true, status: 'ready', reason: null };

test('equal translation languages show guidance without executing translation', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }] });
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await expect(page.getByRole('combobox', { name: '原文语言', exact: true })).toHaveValue('fr');
  await page.locator('.translation-submit').getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '原文语言与目标语言相同，请选择不同的目标语言。' })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toEqual([]);
});

test('screenshot keeps the chosen OCR provider and uses it for the next image', async ({ page }) => {
  await nativeFixture(page, {
    ocr_recognize: [{ value: { kind: 'result', request_id: 2, text: 'Texte reconnu', engine_id: 'tencent_cloud', elapsed_ms: 42, confidence: null, truncated: false, fallback_from: null } }],
    ocr_capture: [{ value: null }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const provider = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await provider.selectOption('tencent_cloud');
  await page.getByRole('button', { name: '截图查询', exact: true }).click();
  await expect(provider).toHaveValue('tencent_cloud');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'pending', request: 2 }));
  await expect(provider).toHaveValue('tencent_cloud');
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 2, image: img, recognize: true }), image);
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Texte reconnu');
  await expect(provider).toHaveValue('tencent_cloud');
  const calls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_recognize'));
  expect(calls).toHaveLength(1);
  expect(calls[0]?.args?.request).toMatchObject({ engine_id: 'tencent_cloud' });
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ocr_settings' && call.args?.update))).toEqual([]);
});

test('changing the global default OCR engine in Settings overrides a previous quick selection', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const provider = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  await provider.selectOption('tencent_cloud');
  await expect(provider).toHaveValue('tencent_cloud');

  await openSettings(page, 'ocr');
  await page.getByRole('combobox', { name: '默认 OCR 引擎', exact: true }).selectOption('onnx_local');
  await page.getByRole('button', { name: '保存 OCR 设置', exact: true }).click();

  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await expect(provider).toHaveValue('onnx_local');
});

test('Web Worker OCR timeout is classified as timeout rather than invalid_response', async ({ page }) => {
  await page.addInitScript(() => {
    class HangingWorker {
      onmessage: ((event: MessageEvent) => void) | null = null;
      onerror: ((event: ErrorEvent) => void) | null = null;
      postMessage() {}
      terminate() {}
    }
    Object.defineProperty(window, 'Worker', { value: HangingWorker, configurable: true });
    const origSetTimeout = window.setTimeout.bind(window);
    window.setTimeout = ((fn: TimerHandler, delay?: number, ...args: unknown[]) =>
      origSetTimeout(fn, delay === 30_000 ? 25 : delay, ...args)) as typeof window.setTimeout;
  });
  await nativeFixture(page, {
    ocr_recognize: [{ value: { kind: 'web_worker_payload', request_id: 2, image, fallback_from: null } }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.evaluate((img) => window.testNative.emit('selection-input', { kind: 'image', request: 2, image: img, recognize: true }), image);
  await expect(page.getByRole('alert')).toContainText('OCR 识别超时');
});

test('settings dropdown uses a single native select style and preserves unsaved key draft on same selection', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await openSettings(page, 'services');
  const provider = page.getByRole('combobox', { name: '当前翻译服务', exact: true });
  await expect(provider).toHaveJSProperty('tagName', 'SELECT');
  await provider.click();
  await expect(page.getByRole('listbox')).toHaveCount(0);
  await expect(page.locator('.lx-select-menu')).toHaveCount(0);
  await provider.selectOption('deepl');
  await expect(provider).toHaveValue('deepl');
  await expect(page.getByRole('group', { name: 'DeepL', exact: true })).toBeVisible();
  const key = page.getByLabel('替换 API 密钥', { exact: true });
  await key.fill('keep-unsaved-key');
  await provider.selectOption('deepl');
  await expect(key).toHaveValue('keep-unsaved-key');
  await openSettings(page, 'ocr');
  const ocrEngine = page.getByRole('combobox', { name: '默认 OCR 引擎', exact: true });
  await expect(ocrEngine).toHaveJSProperty('tagName', 'SELECT');
  await ocrEngine.click();
  await expect(page.getByRole('listbox')).toHaveCount(0);
  await expect(page.locator('.lx-select-menu')).toHaveCount(0);
});

test('settings select labels do not trap outside clicks or re-trigger select click', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await openSettings(page, 'services');
  const pane = page.locator('.settings-pane[data-state="active"]');
  const label = pane.locator('label', { hasText: '当前翻译服务' });
  const select = page.getByRole('combobox', { name: '当前翻译服务', exact: true });
  const [paneBox, labelBox, selectBox] = await Promise.all([pane.boundingBox(), label.boundingBox(), select.boundingBox()]);
  expect(paneBox).not.toBeNull();
  expect(labelBox).not.toBeNull();
  expect(selectBox).not.toBeNull();
  // Blank space to the right of the select must not be inside the label hit area.
  expect(labelBox!.width).toBeLessThan(paneBox!.width * 0.5);
  // Clicking the label text itself must not forward a synthetic click that re-opens the native select.
  const selectClicks = await page.evaluate(() => {
    const el = document.querySelector('.settings-pane[data-state="active"] select') as HTMLSelectElement;
    let count = 0;
    el.addEventListener('click', () => { count += 1; });
    (window as unknown as { __selectClicks: () => number }).__selectClicks = () => count;
    return 0;
  });
  expect(selectClicks).toBe(0);
  await label.click({ position: { x: 12, y: 8 } });
  expect(await page.evaluate(() => (window as unknown as { __selectClicks: () => number }).__selectClicks())).toBe(0);
});

test('AI presets are separate, only appear for ready AI Vision, and survive screenshots', async ({ page }) => {
  await nativeFixture(page, { ocr_available_engines: [{ value: [workerEngine, aiEngine] }], ocr_capture: [{ value: null }] });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const provider = page.getByRole('combobox', { name: 'OCR 引擎', exact: true });
  const preset = page.getByRole('combobox', { name: 'AI 视觉识别预设', exact: true });
  await expect(provider.locator('option')).toHaveCount(2);
  await expect(preset).toHaveCount(0);
  await provider.selectOption('ai_vision');
  await expect(preset).toBeVisible();
  await preset.selectOption('structured_markdown');
  await page.getByRole('button', { name: '截图查询', exact: true }).click();
  await expect(provider).toHaveValue('ai_vision');
  await expect(preset).toHaveValue('structured_markdown');
  await provider.selectOption('web_worker');
  await expect(preset).toHaveCount(0);
});

test('unconfigured AI Vision hides the preset menu and keeps configuration guidance', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.getByRole('combobox', { name: 'OCR 引擎', exact: true }).selectOption('ai_vision');
  await expect(page.getByRole('combobox', { name: 'AI 视觉识别预设', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '前往 OCR 设置', exact: true })).toBeVisible();
});

test('source copy preserves editable text and screenshot action has an accessible icon', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await nativeFixture(page);
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const source = page.getByLabel('原文', { exact: true });
  const copy = page.getByRole('button', { name: '复制原文', exact: true });
  await expect(copy).toBeDisabled();
  await source.fill('Bonjour\nHello');
  await copy.click();
  await expect.poll(() => page.evaluate(async () => (await navigator.clipboard.readText()).replaceAll('\r\n', '\n'))).toBe('Bonjour\nHello');
  await expect(source).toHaveValue('Bonjour\nHello');
  await expect(page.getByRole('status').filter({ hasText: '已复制原文' })).toBeVisible();
  const capture = page.getByRole('button', { name: '截图查询', exact: true });
  await expect(capture).toHaveText('');
  await expect(capture.locator('svg')).toBeVisible();
});

test('source copy failure is visible and preserves the source text', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await page.evaluate(() => { navigator.clipboard.writeText = () => Promise.reject(new DOMException('Denied', 'NotAllowedError')); });
  await page.getByRole('button', { name: '复制原文', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '无法复制原文，请重试。' })).toBeVisible();
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Bonjour');
});

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  test(`${theme} settings tabs share their content container and leave space after save`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }] });
    await page.goto('/');
    await openSettings(page, 'services');
    const pane = page.locator('.settings-pane[data-state="active"]');
    const save = await pane.getByRole('button', { name: '保存当前翻译服务', exact: true }).boundingBox();
    const tabs = await pane.locator('.settings-subtabs').boundingBox();
    expect(save).not.toBeNull(); expect(tabs).not.toBeNull();
    expect(tabs!.y - save!.y - save!.height).toBeGreaterThanOrEqual(24);
    const style = await pane.locator('.settings-subtabs').evaluate((node) => {
      const computed = getComputedStyle(node);
      return { border: computed.borderTopWidth, background: computed.backgroundColor };
    });
    expect(parseFloat(style.border)).toBeGreaterThan(0);
    expect(style.background).not.toBe('rgba(0, 0, 0, 0)');
  });
}
