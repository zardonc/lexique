import { expect, test, type Page } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { datasetRoots, preview, syncView } from './sync-fixture';

async function localPreviewWithoutFolder(page: Page) {
  await page.addInitScript((local) => {
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
    const invoke = native.invoke;
    native.invoke = (command, args) => {
      const action = args?.action as { action: string; folder_id?: string | null } | undefined;
      return command === 'sync_action' && action?.action === 'preview' && !action.folder_id
        ? Promise.resolve({ kind: 'preview', data: local }) : invoke(command, args);
    };
  }, { ...preview, remote: null });
}

test('no discovered dataset defaults to the enabled independent dataset choice', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state: 'needs_first_connect', folder_id: null, datasets: [] } }],
    'sync_action:datasets': [{ value: { kind: 'datasets', data: [] } }],
    'sync_action:connect': [{ value: { kind: 'status', data: syncView } }],
  });
  await localPreviewWithoutFolder(page);
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await expect(dialog.getByRole('radio', { name: '新建独立数据集', exact: true })).toBeChecked();
  await expect(dialog.getByRole('button', { name: '确认选择' })).toBeEnabled();
  await dialog.getByRole('button', { name: '确认选择' }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'connect', folder_id: null, choice: 'new_dataset' });
});

for (const choice of ['merge', 'replace_local'] as const) {
  test(`restarted first connection discovers datasets and enables ${choice}`, async ({ page }) => {
    const roots = choice === 'merge' ? [datasetRoots[0]] : datasetRoots;
    const restarted = { ...syncView, state: 'needs_first_connect', folder_id: null, last_sync_at: null };
    await nativeFixture(page, { sync_status: [{ value: restarted }],
      'sync_action:datasets': [{ value: { kind: 'datasets', data: roots } }],
      'sync_action:preview': [{ value: { kind: 'preview', data: preview } }],
      'sync_action:connect': [{ value: { kind: 'status', data: syncView } }] });
    await localPreviewWithoutFolder(page);
    await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
    const selector = dialog.getByRole('combobox', { name: '云端数据集' });
    await expect(selector.getByRole('option')).toHaveCount(roots.length + 1);
    const folder = choice === 'merge' ? 'folder-one' : 'folder-two';
    if (roots.length > 1) await selector.selectOption(folder);
    await expect(selector).toHaveValue(folder);
    await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), restarted);
    await expect(selector).toHaveValue(folder);
    await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeEnabled();
    await expect(dialog.getByRole('radio', { name: '备份本机后用云端替换', exact: true })).toBeEnabled();
    await dialog.getByRole('radio', { name: choice === 'merge' ? '合并两端（推荐）' : '备份本机后用云端替换', exact: true }).check();
    await dialog.getByRole('button', { name: '确认选择' }).click();
    await expect(dialog).not.toBeVisible();
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'connect', folder_id: folder, choice });
  });
}

test('restarted first connection retries failed discovery without reauthorizing', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', folder_id: null, last_sync_at: null } }],
    'sync_action:datasets': [{ error: 'Dataset discovery offline' }, { error: 'Dataset discovery offline' }, { value: { kind: 'datasets', data: [datasetRoots[0]] } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: preview } }] });
  await localPreviewWithoutFolder(page);
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await expect(dialog.getByRole('alert')).toContainText('Dataset discovery offline');
  await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('radio', { name: '备份本机后用云端替换', exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: '重新加载', exact: true }).click();
  await expect(dialog.getByRole('alert')).not.toBeVisible();
  await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeEnabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'oauth_start'))).toHaveLength(0);
});

test('closing first connection ignores late dataset discovery', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', folder_id: null, last_sync_at: null } }],
    'sync_action:datasets': [{ gate: 'datasets', value: { kind: 'datasets', data: [datasetRoots[0]] } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: { ...preview, local_empty: true } } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await expect(dialog.getByRole('combobox', { name: '云端数据集' })).toBeDisabled();
  await dialog.getByRole('button', { name: '关闭', exact: true }).click();
  await page.evaluate(() => window.testNative.release('datasets'));
  await expect(dialog).not.toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'connect'))).toHaveLength(0);
});

test('incompatible preview keeps dataset selection available after closing the dialog', async ({ page }) => {
  const unbound = { ...syncView, state: 'needs_first_connect', folder_id: null, datasets: datasetRoots };
  await nativeFixture(page, { sync_status: [{ value: unbound }],
    'sync_action:preview': [{ error: 'Unsupported protocol version' }, { value: { kind: 'preview', data: preview } }] });
  await localPreviewWithoutFolder(page);
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await dialog.getByRole('combobox', { name: '云端数据集' }).selectOption(datasetRoots[0].folder_id);
  await expect(dialog.getByRole('alert')).toContainText('Unsupported protocol version');
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...unbound, state: 'upgrade_required', error: 'Unsupported protocol version' });
  await dialog.getByRole('button', { name: '关闭', exact: true }).click();
  await page.getByRole('button', { name: '选择同步数据集', exact: true }).click();
  await dialog.getByRole('combobox', { name: '云端数据集' }).selectOption(datasetRoots[1].folder_id);
  await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeEnabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'connect'))).toHaveLength(0);
});

test('empty device waits for confirmation while choosing among multiple datasets', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', folder_id: null, datasets: datasetRoots } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: { ...preview, local_empty: true } } }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  const selector = dialog.getByRole('combobox', { name: '云端数据集' });
  await selector.selectOption(datasetRoots[0].folder_id);
  await expect(dialog.getByRole('button', { name: '确认选择' })).toBeEnabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'connect'))).toHaveLength(0);
  await selector.focus(); await page.keyboard.press('ArrowDown'); await page.keyboard.press('Enter');
  await expect(selector).toHaveValue(datasetRoots[1].folder_id);
  await dialog.getByRole('button', { name: '确认选择' }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'connect', folder_id: datasetRoots[1].folder_id, choice: 'merge' });
});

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
  await panel.getByRole('button', { name: '登录 Google Drive', exact: true }).click();
  await expect(panel.getByRole('alert')).toContainText('Unexpected synchronization response kind');
  await expect(panel.getByRole('button', { name: '登录 Google Drive', exact: true })).toBeEnabled();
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
  await expect(panel.getByRole('button', { name: '登录 Google Drive', exact: true })).toBeEnabled();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, state: 'authorizing' });
  await expect(panel.getByRole('button', { name: '取消登录', exact: true })).toBeVisible();
});

test('expired authorization and portable replica rotation retain actionable notices', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'reauthorization_needed', replica_rotated: true } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: '授权已失效' })).toBeVisible();
  await expect(page.getByRole('region', { name: '云端同步（Google Drive）', exact: true }).getByText('新的设备身份', { exact: false })).toBeVisible();
  await page.getByRole('button', { name: '重新登录 Google Drive', exact: true }).click();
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
