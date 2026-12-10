import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { datasetRoots, preview, syncView } from './sync-fixture';

test('browser preview explicitly leaves Google Drive unavailable', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await expect(panel).toContainText('Google Drive 同步仅在桌面应用中可用');
  await expect(panel.getByRole('button', { name: '连接 Google Drive', exact: true })).toBeDisabled();
});

test('an empty local library initializes the single verified dataset without a three-way choice', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: { ...preview, local_empty: true, local: { vocabulary: 0, grammar: 0, categories: 0, recent_update: null } } } }],
    'sync_action:connect': [{ value: { kind: 'status', data: syncView } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'connect').map((call) => call.args?.action))).toEqual([{ action: 'connect', folder_id: 'folder-one', choice: 'merge' }]);
  await expect(page.getByRole('radio', { name: '合并两端（推荐）', exact: true })).not.toBeVisible();
});

for (const choice of ['replace_local', 'new_dataset'] as const) {
  test(`first connection explicitly submits ${choice} after real summaries`, async ({ page }) => {
    await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
      'sync_action:preview': [{ value: { kind: 'preview', data: preview } }], 'sync_action:connect': [{ value: { kind: 'status', data: syncView } }] });
    await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
    await expect(dialog.getByRole('region', { name: '本机', exact: true })).toContainText('12');
    await expect(dialog).toContainText('包含保留音频');
    await dialog.getByRole('radio', { name: choice === 'replace_local' ? '备份本机后用云端替换' : '新建独立数据集', exact: true }).check();
    await dialog.getByRole('button', { name: '确认选择' }).click();
    await expect(dialog).not.toBeVisible();
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'connect', folder_id: choice === 'new_dataset' ? null : 'folder-one', choice });
  });
}

test('incomplete remote preview blocks merge and replacement while allowing an independent dataset', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: { ...preview, remote: { ...preview.remote, ready: false, report: { ...preview.remote.report, status: 'waiting_for_complete_batch', detail: 'Missing operation segment' } } } } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('radio', { name: '备份本机后用云端替换', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('radio', { name: '新建独立数据集', exact: true })).toBeEnabled();
  await expect(dialog.getByRole('alert')).toContainText('Missing operation segment');
  await page.keyboard.press('Escape'); await expect(dialog).not.toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.some((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'connect'))).toBe(false);
});

test('intervals and explicit BYO input stay at the native boundary with no renderer persistence', async ({ page }) => {
  const syntheticClient = 'fixture-desktop.apps.googleusercontent.com';
  await nativeFixture(page, { sync_status: [{ value: syncView }],
    'sync_action:interval': [0, 5, 15, 30].map((minutes) => ({ value: { kind: 'status', data: { ...syncView, interval_minutes: minutes } } })),
    'sync_action:client': [{ value: { kind: 'status', data: { ...syncView, client_mode: 'byo' } } }, { value: { kind: 'status', data: syncView } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  for (const minutes of [0, 5, 15, 30]) { await panel.getByLabel('自动同步', { exact: true }).selectOption(String(minutes)); await expect(panel.getByLabel('自动同步', { exact: true })).toHaveValue(String(minutes)); }
  await panel.getByText('高级', { exact: true }).click();
  await expect(panel).toContainText('相同的 Client ID');
  const input = panel.getByLabel('自定义 OAuth Client ID', { exact: true });
  const secret = panel.getByLabel('Client Secret（客户端密钥）', { exact: true });
  await expect(secret).toHaveAttribute('type', 'password');
  await input.fill(`  ${syntheticClient}  `);
  await panel.getByRole('button', { name: '使用此客户端' }).click();
  expect(await page.evaluate(() => window.testNative.calls.some((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'client'))).toBe(false);
  await secret.fill('  fixture-client-secret  ');
  await secret.press('Enter');
  await expect(input).toHaveValue('');
  await expect(secret).toHaveValue('');
  await panel.getByRole('button', { name: '使用默认配置' }).click();
  const clients = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'client').map((call) => call.args?.action));
  expect(clients).toEqual([{ action: 'client', client_id: syntheticClient, client_secret: 'fixture-client-secret' }, { action: 'client', client_id: null, client_secret: null }]);
  expect(await page.evaluate(() => JSON.stringify({ ...localStorage }))).not.toContain(syntheticClient);
  expect(await page.evaluate(() => JSON.stringify({ ...localStorage, ...sessionStorage }))).not.toContain('fixture-client-secret');
});

test('failed credential save preserves the draft and reports the native error', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'configuration_needed' } }],
    'sync_action:client': [{ error: 'Could not save Google credentials' }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await panel.getByLabel('自定义 OAuth Client ID', { exact: true }).fill('fixture.apps.googleusercontent.com');
  const secret = panel.getByLabel('Client Secret（客户端密钥）', { exact: true });
  await secret.fill('fixture-secret'); await panel.getByRole('button', { name: '使用此客户端' }).click();
  await expect(panel.getByRole('alert').filter({ hasText: 'Could not save Google credentials' })).toBeVisible();
  await expect(secret).toHaveValue('fixture-secret');
  await expect(panel.getByRole('button', { name: '使用此客户端' })).toBeEnabled();
});

test('first connection recommends merge after both datasets are previewed', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: datasetRoots } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: preview } }], 'sync_action:connect': [{ value: { kind: 'status', data: syncView } }] });
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await dialog.getByLabel('云端数据集', { exact: true }).selectOption('folder-two');
  await expect(dialog.getByRole('region', { name: '本机', exact: true })).toContainText('12');
  await expect(dialog.getByRole('region', { name: '云端', exact: true })).toContainText('8');
  await expect(dialog.getByRole('region', { name: '本机', exact: true })).toContainText('语法笔记');
  await expect(dialog.getByRole('region', { name: '云端', exact: true })).toContainText('最近更新');
  await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeChecked();
  await expect(dialog.getByRole('button', { name: '确认选择' })).toBeEnabled();
  await dialog.getByRole('button', { name: '确认选择' }).click();
  await expect(dialog).not.toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'connect', folder_id: 'folder-two', choice: 'merge' });
});

test('Google account controls show real status and connect, cancel, disconnect through native IPC', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'disconnected', folder_id: null, account_email: null } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
    'sync_action:oauth_cancel': [{ value: { kind: 'accepted', data: { started: true } } }],
    'sync_action:disconnect': [{ value: { kind: 'status', data: { ...syncView, state: 'disconnected', folder_id: null, account_email: null } } }] });
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await panel.getByRole('button', { name: '连接 Google Drive', exact: true }).click();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, state: 'authorizing' });
  await panel.getByRole('button', { name: '取消授权', exact: true }).click();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), syncView);
  await expect(panel).toContainText('fixture@example.invalid');
  await expect(panel).toContainText('Lexique Sync');
  await expect(panel).toContainText('11111111');
  await panel.getByRole('button', { name: '断开连接', exact: true }).click();
  await expect(panel.getByRole('button', { name: '连接 Google Drive', exact: true })).toBeEnabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').map((call) => call.args?.action))).toEqual([
    { action: 'oauth_start' }, { action: 'oauth_cancel' }, { action: 'disconnect' },
  ]);
});
