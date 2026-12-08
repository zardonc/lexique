import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { preview, syncView } from './sync-fixture';

test('media anomalies show affected objects and require a local summary before new-dataset repair', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'quarantined', error: 'Cloud commit is damaged' } }],
    'sync_action:media_anomalies': [{ value: { kind: 'media_anomalies', data: [{ path: 'commits/damaged.json', reason: 'Digest mismatch' }] } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: { local: preview.local, remote: null } } }],
    'sync_action:repair': [{ value: { kind: 'status', data: syncView } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  await expect(page.getByRole('region', { name: '云端文件异常', exact: true })).toContainText('commits/damaged.json');
  await expect(page.getByRole('region', { name: '云端文件异常', exact: true })).toContainText('Digest mismatch');
  await page.getByRole('button', { name: '用本地数据新建数据集', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '用本地数据新建数据集', exact: true });
  await expect(dialog.getByRole('region', { name: '本机', exact: true })).toContainText('12');
  await expect(dialog.getByRole('button', { name: '确认选择' })).toBeDisabled();
  await dialog.getByRole('radio', { name: '新建独立数据集', exact: true }).check();
  await dialog.getByRole('button', { name: '确认选择' }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'repair', choice: 'new_dataset' });
});

test('a valid envelope with the wrong command response kind is rejected by the runtime adapter', async ({ page }) => {
  const disconnected = { ...syncView, state: 'disconnected', folder_id: null, account_email: null };
  await nativeFixture(page, { sync_status: [{ value: disconnected }], 'sync_action:oauth_start': [{ value: { kind: 'status', data: syncView } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await panel.getByRole('button', { name: '连接 Google Drive', exact: true }).click();
  await expect(panel.getByRole('alert')).toContainText('Unexpected synchronization response kind');
  await expect(panel.getByRole('button', { name: '连接 Google Drive', exact: true })).toBeEnabled();
});

test('failed event subscription can be retried before authorizing', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'disconnected', account_email: null, folder_id: null } }] });
  await page.addInitScript(() => {
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
    const invoke = native.invoke;
    native.invoke = (command, args) => command === 'plugin:event|listen' && args?.event === 'lexique-sync-status' && !Reflect.get(window, 'testSyncListenReady')
      ? Promise.reject('Event registration unavailable') : invoke(command, args);
  });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await expect(panel.getByRole('alert')).toContainText('Event registration unavailable');
  await page.evaluate(() => Reflect.set(window, 'testSyncListenReady', true));
  await panel.getByRole('button', { name: '重新加载', exact: true }).click();
  await expect(panel.getByRole('button', { name: '连接 Google Drive', exact: true })).toBeEnabled();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, state: 'authorizing' });
  await expect(panel.getByRole('button', { name: '取消授权', exact: true })).toBeVisible();
});

test('expired authorization and portable replica rotation retain actionable notices', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'reauthorization_needed', replica_rotated: true } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: '授权已失效' })).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: '新的设备身份' })).toBeVisible();
  await page.getByRole('button', { name: '连接 Google Drive', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'oauth_start' });
});

test('recheck is an explicit native repair action', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'waiting_for_complete_batch' } }],
    'sync_action:media_anomalies': [{ value: { kind: 'media_anomalies', data: [] } }], 'sync_action:repair': [{ value: { kind: 'status', data: syncView } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  await page.getByRole('button', { name: '重新验证云端文件', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'repair', choice: 'recheck' });
});

test('invalid status events are visible errors and never change the last valid status', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: syncView }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, pending: -2, token: 'unexpected-field' });
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await expect(panel.getByRole('alert')).toBeVisible();
  await expect(panel).toContainText('同步不可用');
  await expect(panel).toContainText('fixture@example.invalid');
});
