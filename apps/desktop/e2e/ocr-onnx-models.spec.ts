import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { openSettings } from './interface-controls';

function makeOnnxStatus(overrides: {
  readonly manifestVersion?: string | null;
  readonly rtInstalled?: string | null;
  readonly latinInstalled?: string | null;
  readonly latinAvailable?: string | null;
  readonly latinUpdate?: boolean;
  readonly downloadAvailable?: boolean;
  readonly runtimeRestartRequired?: boolean;
  readonly runtimePendingDelete?: boolean;
} = {}) {
  const avail = overrides.downloadAvailable ?? false;
  const pack = (id: string, tier: 'mobile' | 'server', language: 'latin' | 'ch') => ({
    id, kind: 'pack', tier, language,
    installed_version: id === 'rapidocr-latin-mobile' ? (overrides.latinInstalled ?? null) : null,
    available_version: id === 'rapidocr-latin-mobile' ? (overrides.latinAvailable ?? null) : (avail ? '1.0.0' : null),
    update_available: id === 'rapidocr-latin-mobile' ? (overrides.latinUpdate ?? false) : false,
    size: avail ? 12 * 1024 * 1024 : null,
    download_available: avail,
  });
  return {
    platform: 'windows-x64',
    manifest_version: overrides.manifestVersion ?? null,
    manifest_cached: overrides.manifestVersion !== undefined && overrides.manifestVersion !== null,
    runtime: {
      id: 'onnxruntime-windows-x64', kind: 'runtime', tier: null, language: null,
      installed_version: overrides.rtInstalled ?? null,
      available_version: avail ? '1.23.2' : null,
      update_available: false,
      size: avail ? 74 * 1024 * 1024 : null,
      download_available: avail,
    },
    packs: [
      pack('rapidocr-latin-mobile', 'mobile', 'latin'),
      pack('rapidocr-ch-mobile', 'mobile', 'ch'),
      pack('paddleocr-latin-server', 'server', 'latin'),
      pack('paddleocr-ch-server', 'server', 'ch'),
    ],
    ...(overrides.runtimeRestartRequired ? { runtime_restart_required: true } : {}),
    ...(overrides.runtimePendingDelete ? { runtime_pending_delete: true } : {}),
  };
}

test('invalid ONNX model progress payload is visible and valid progress still updates', async ({ page }) => {
  await nativeFixture(page, { ocr_onnx_status: [{ value: makeOnnxStatus() }] });
  await page.goto('/');
  await openSettings(page, 'ocr');
  await page.getByRole('tab', { name: 'ONNX 模型', exact: true }).click();
  await page.evaluate(() => window.testNative.emit('ocr-model-progress', {
    item_id: 'rapidocr-latin-mobile', kind: 'pack', version: '1.0.0', phase: 'downloading',
    downloaded_bytes: 1, total_bytes: 10, percent: 'broken', message: null,
  }));
  await expect(page.locator('.onnx-model-settings [role="alert"]')).toContainText('percent');
  await page.evaluate(() => window.testNative.emit('ocr-model-progress', {
    item_id: 'rapidocr-latin-mobile', kind: 'pack', version: '1.0.0', phase: 'downloading',
    downloaded_bytes: 5, total_bytes: 10, percent: 50, message: null,
  }));
  await expect(page.locator('.onnx-model-settings')).toContainText('50%');
});

test('ONNX settings never check updates on startup, switches tiers, and shows update badge on explicit check', async ({ page }) => {
  await nativeFixture(page, {
    ocr_onnx_status: [{ value: makeOnnxStatus({ latinInstalled: '1.0.0' }) }],
    ocr_onnx_check_updates: [{
      value: makeOnnxStatus({
        manifestVersion: '2.0.0', latinInstalled: '1.0.0', latinAvailable: '2.0.0',
        latinUpdate: true, downloadAvailable: true,
      }),
    }],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');
  await page.getByRole('tab', { name: 'ONNX 模型', exact: true }).click();
  const section = page.locator('.onnx-model-settings');
  await expect(section.locator('[data-onnx-item="rapidocr-latin-mobile"]')).toBeVisible();
  await expect(section.locator('[data-onnx-item="rapidocr-ch-mobile"]')).toBeVisible();
  await expect(section.locator('[data-onnx-item="paddleocr-latin-server"]')).toHaveCount(0);

  // Zero network check calls before clicking the manual button
  expect(await page.evaluate(() =>
    window.testNative.calls.filter((c) => c.command === 'ocr_onnx_check_updates').length)).toBe(0);

  await section.getByRole('button', { name: '检查模型更新', exact: true }).click();
  await expect(section.locator('[data-update-badge="rapidocr-latin-mobile"]')).toContainText('有更新 v2.0.0');
  await expect(section.locator('[data-onnx-item="rapidocr-latin-mobile"]').getByRole('button', { name: '更新', exact: true })).toBeVisible();

  // Switch tier to server and verify server latin/ch packs appear
  await section.getByRole('combobox', { name: '模型档位', exact: true }).selectOption('server');
  await expect(section.locator('[data-onnx-item="paddleocr-latin-server"]')).toBeVisible();
  await expect(section.locator('[data-onnx-item="paddleocr-ch-server"]')).toBeVisible();
  await expect(section.locator('[data-onnx-item="rapidocr-latin-mobile"]')).toHaveCount(0);
});

test('ONNX download streams progress events and supports cancellation', async ({ page }) => {
  await nativeFixture(page, {
    ocr_onnx_status: [{ value: makeOnnxStatus({ manifestVersion: '1.0.0', downloadAvailable: true }) }],
    ocr_onnx_download: [{ gate: 'dl', error: { code: 'cancelled', message: 'OCR request cancelled' } }],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');
  await page.getByRole('tab', { name: 'ONNX 模型', exact: true }).click();
  const card = page.locator('[data-onnx-item="rapidocr-latin-mobile"]');
  await card.getByRole('button', { name: '下载', exact: true }).click();
  await page.evaluate(() => window.testNative.emit('ocr-model-progress', {
    item_id: 'rapidocr-latin-mobile', kind: 'pack', version: '1.0.0',
    phase: 'downloading', downloaded_bytes: 450, total_bytes: 1000, percent: 45, message: null,
  }));
  await expect(card.locator('.onnx-progress')).toContainText('正在下载 (45%)');
  await card.getByRole('button', { name: '取消', exact: true }).click();
  await page.evaluate(() => window.testNative.release('dl'));
  expect(await page.evaluate(() =>
    window.testNative.calls.find((c) => c.command === 'ocr_onnx_cancel_download')?.args)).toEqual({ id: 'rapidocr-latin-mobile' });
  await expect(page.locator('.onnx-model-settings [role="alert"]')).toHaveCount(0);
});

test('ONNX local ZIP import preserves checksum error, installs on retry, and deletes cleanly', async ({ page }) => {
  await nativeFixture(page, {
    ocr_onnx_status: [{ value: makeOnnxStatus() }],
    ocr_onnx_import_zip: [
      { error: { code: 'checksum_mismatch', message: 'Local ZIP SHA-256 mismatch' } },
      { value: makeOnnxStatus({ latinInstalled: '1.0.0' }) },
    ],
    ocr_onnx_delete: [{ value: makeOnnxStatus() }],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');
  await page.getByRole('tab', { name: 'ONNX 模型', exact: true }).click();
  const card = page.locator('[data-onnx-item="rapidocr-latin-mobile"]');
  await card.getByRole('button', { name: '导入本地模型 ZIP', exact: true }).click();
  await expect(page.locator('.onnx-model-settings [role="alert"]')).toContainText('SHA-256 mismatch');

  await card.getByRole('button', { name: '导入本地模型 ZIP', exact: true }).click();
  await expect(card).toContainText('已安装 v1.0.0');
  await card.getByRole('button', { name: '删除', exact: true }).click();
  await expect(card).toContainText('未安装');
  expect(await page.evaluate(() =>
    window.testNative.calls.find((c) => c.command === 'ocr_onnx_delete')?.args)).toEqual({ kind: 'pack', id: 'rapidocr-latin-mobile' });
});

test('ONNX runtime update and loaded-runtime delete surface restart notices without dropping installed state', async ({ page }) => {
  await nativeFixture(page, {
    ocr_onnx_status: [{ value: makeOnnxStatus({ rtInstalled: '1.23.2', latinInstalled: '1.0.0' }) }],
    ocr_onnx_import_zip: [{ value: makeOnnxStatus({ rtInstalled: '1.24.0', latinInstalled: '1.0.0', runtimeRestartRequired: true }) }],
    ocr_onnx_delete: [{ value: makeOnnxStatus({ rtInstalled: '1.24.0', latinInstalled: '1.0.0', runtimePendingDelete: true }) }],
  });
  await page.goto('/');
  await openSettings(page, 'ocr');
  await page.getByRole('tab', { name: 'ONNX 模型', exact: true }).click();
  const rtCard = page.locator('[data-onnx-item="onnxruntime-windows-x64"]');
  await rtCard.getByRole('button', { name: '导入本地模型 ZIP', exact: true }).click();
  await expect(rtCard).toContainText('已安装 v1.24.0');
  await expect(page.locator('.onnx-model-settings')).toContainText('运行库已更新，重启 Lexique 后才会加载新版本。');

  await rtCard.getByRole('button', { name: '删除', exact: true }).click();
  await expect(rtCard).toContainText('已安装 v1.24.0');
  await expect(page.locator('.onnx-model-settings')).toContainText('已安排在下次重启后删除，当前会话内仍可使用。');
});
