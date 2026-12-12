import { expect, test, type Page } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { datasetRoots, preview, syncView } from './sync-fixture';
import { syncMessages } from '../src/sync-content';

const disconnectedView = { ...syncView, state: 'disconnected', folder_id: null, account_email: null, pending: 0 } as const;

async function openSyncSettings(page: Page, title = '云端同步（Google Drive）') {
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('tab', { name: title, exact: true }).click();
  return page.getByRole('region', { name: title });
}

test('browser preview explicitly leaves Google Drive unavailable', async ({ page }) => {
  const panel = await openSyncSettings(page);
  await expect(panel).toContainText('Google Drive 同步仅在桌面应用中可用');
  await expect(panel.getByRole('button', { name: '登录 Google Drive', exact: true })).toBeDisabled();
});

test('default login keeps advanced settings collapsed, hides empty details, and signs in directly', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: disconnectedView }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
  });
  const panel = await openSyncSettings(page);
  await expect(panel).toContainText('内置默认凭据');
  await expect(panel.getByRole('button', { name: /高级设置/ })).toHaveAttribute('aria-expanded', 'false');
  await expect(panel.getByLabel('Client ID', { exact: true })).not.toBeVisible();
  await expect(panel.getByLabel('自动同步', { exact: true })).toHaveCount(0);
  await panel.getByRole('button', { name: '登录 Google Drive', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action))).toEqual([
    { action: 'oauth_start' },
  ]);
});

test('bound credential read failure keeps the reason visible and offers reauthentication', async ({ page }) => {
  const error = 'Could not decrypt credentials (OS code 13)';
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state: 'unavailable', error } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
  });
  const panel = await openSyncSettings(page);
  await expect(panel).toContainText(error);
  await panel.getByRole('button', { name: '重新登录 Google Drive', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action))).toEqual([
    { action: 'oauth_start' },
  ]);
});

test('one-step custom login from main button saves encrypted config, clears draft, and starts OAuth', async ({ page }) => {
  const syntheticClient = 'fixture-custom.apps.googleusercontent.com';
  await nativeFixture(page, {
    sync_status: [{ value: disconnectedView }],
    'sync_action:client': [{ value: { kind: 'status', data: { ...disconnectedView, client_mode: 'byo' } } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
  });
  const panel = await openSyncSettings(page);
  await panel.getByRole('button', { name: /高级设置/ }).click();
  const idInput = panel.getByLabel('Client ID', { exact: true });
  const secretInput = panel.getByLabel('OAuth Secret', { exact: true });
  await idInput.fill(`  ${syntheticClient}  `);
  await secretInput.fill('  fixture-custom-secret  ');
  await panel.getByRole('button', { name: '登录 Google Drive', exact: true }).click();
  await expect(idInput).toHaveValue('');
  await expect(secretInput).toHaveValue('');
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action))).toEqual([
    { action: 'client', client_id: syntheticClient, client_secret: 'fixture-custom-secret' },
    { action: 'oauth_start' },
  ]);
  expect(await page.evaluate(() => JSON.stringify({ ...localStorage, ...sessionStorage }))).not.toContain('fixture-custom-secret');
});

test('partial custom credentials block login without silently falling back to defaults', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: disconnectedView }] });
  const panel = await openSyncSettings(page);
  await panel.getByRole('button', { name: /高级设置/ }).click();
  await panel.getByLabel('Client ID', { exact: true }).fill('fixture-partial.apps.googleusercontent.com');
  await panel.getByRole('button', { name: '登录 Google Drive', exact: true }).click();
  await expect(panel.getByRole('alert')).toContainText('OAuth Secret');
  expect(await page.evaluate(() => window.testNative.calls.some((c) => c.command === 'sync_action'))).toBe(false);
});

test('saved custom credentials stay active when collapsed until explicitly restored to defaults', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...disconnectedView, client_mode: 'byo' } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
    'sync_action:client': [{ value: { kind: 'status', data: disconnectedView } }],
  });
  const panel = await openSyncSettings(page);
  await expect(panel).toContainText('自定义凭据');
  await expect(panel.getByRole('button', { name: /高级设置/ })).toHaveAttribute('aria-expanded', 'false');
  await panel.getByRole('button', { name: '登录 Google Drive', exact: true }).click();
  await panel.getByRole('button', { name: '恢复默认凭据', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action))).toEqual([
    { action: 'oauth_start' },
    { action: 'client', client_id: null, client_secret: null },
  ]);
});

for (const state of ['synced', 'reauthorization_needed'] as const) {
test(`resetting credentials while ${state} asks for confirmation first`, async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state, client_mode: 'byo' } }],
    'sync_action:client': [{ value: { kind: 'status', data: disconnectedView } }],
  });
  const panel = await openSyncSettings(page);
  await panel.getByRole('button', { name: /高级设置/ }).click();
  await panel.getByRole('button', { name: '恢复默认凭据', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '切换 OAuth 凭据？' });
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: '取消', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.some((c) => c.command === 'sync_action'))).toBe(false);
  await panel.getByRole('button', { name: '恢复默认凭据', exact: true }).click();
  await dialog.getByRole('button', { name: '确认切换并退出会话', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action))).toEqual([
    { action: 'client', client_id: null, client_secret: null },
  ]);
});
}

for (const action of ['main', 'advanced'] as const) {
test(`custom credentials from ${action} while reauthorizing require confirmation before unbinding`, async ({ page }) => {
  const client = 'fixture-reconnect.apps.googleusercontent.com';
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state: 'reauthorization_needed', client_mode: 'byo' } }],
    'sync_action:client': [{ value: { kind: 'status', data: disconnectedView } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
  });
  const panel = await openSyncSettings(page);
  await panel.getByRole('button', { name: /高级设置/ }).click();
  await panel.getByLabel('Client ID', { exact: true }).fill(client);
  await panel.getByLabel('OAuth Secret', { exact: true }).fill('fixture-reconnect-secret');
  const trigger = action === 'main'
    ? panel.getByRole('button', { name: '重新登录 Google Drive', exact: true })
    : panel.getByRole('button', { name: /^(使用自定义凭据登录|更换自定义凭据)$/ });
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: '切换 OAuth 凭据？' });
  await expect(dialog).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.some((c) => c.command === 'sync_action'))).toBe(false);
  await dialog.getByRole('button', { name: '取消', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.some((c) => c.command === 'sync_action'))).toBe(false);
  await trigger.click();
  await dialog.getByRole('button', { name: '确认切换并退出会话', exact: true }).click();
  const actions = await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action));
  expect(actions).toEqual([
    { action: 'client', client_id: client, client_secret: 'fixture-reconnect-secret' },
    ...(action === 'main' ? [{ action: 'oauth_start' }] : []),
  ]);
});
}

test('reauthorizing with saved credentials preserves the binding without a credential switch', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state: 'reauthorization_needed', client_mode: 'byo' } }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
  });
  const panel = await openSyncSettings(page);
  await panel.getByRole('button', { name: '重新登录 Google Drive', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action))).toEqual([{ action: 'oauth_start' }]);
  await expect(page.getByRole('dialog', { name: '切换 OAuth 凭据？' })).not.toBeVisible();
});

test('missing built-in defaults auto-expand advanced settings with clear guidance', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...disconnectedView, default_client_available: false } }] });
  const panel = await openSyncSettings(page);
  await expect(panel).toContainText('未内置默认 OAuth 凭据');
  await expect(panel.getByRole('button', { name: /高级设置/ })).toHaveAttribute('aria-expanded', 'true');
  await expect(panel.getByLabel('Client ID', { exact: true })).toBeVisible();
});

test('secret toggle reveals temporarily, resets on blur, and clears draft on collapse', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: disconnectedView }] });
  const panel = await openSyncSettings(page);
  const trigger = panel.getByRole('button', { name: /高级设置/ });
  await trigger.click();
  const secret = panel.getByLabel('OAuth Secret', { exact: true });
  await secret.fill('fixture-ephemeral-secret');
  await expect(secret).toHaveAttribute('type', 'password');
  await panel.getByRole('button', { name: '显示 OAuth Secret', exact: true }).click();
  await expect(secret).toHaveAttribute('type', 'text');
  await panel.getByLabel('Client ID', { exact: true }).focus();
  await expect(secret).toHaveAttribute('type', 'password');
  await trigger.click();
  await trigger.click();
  await expect(secret).toHaveValue('');
});

test('intervals and explicit save-only custom configuration stay at the native boundary', async ({ page }) => {
  const syntheticClient = 'fixture-desktop.apps.googleusercontent.com';
  await nativeFixture(page, {
    sync_status: [{ value: syncView }],
    'sync_action:interval': [0, 5, 15, 30].map((minutes) => ({ value: { kind: 'status', data: { ...syncView, interval_minutes: minutes } } })),
    'sync_action:client': [{ value: { kind: 'status', data: { ...disconnectedView, client_mode: 'byo' } } }],
  });
  const panel = await openSyncSettings(page);
  for (const minutes of [0, 5, 15, 30]) {
    await panel.getByLabel('自动同步', { exact: true }).selectOption(String(minutes));
    await expect(panel.getByLabel('自动同步', { exact: true })).toHaveValue(String(minutes));
  }
  await panel.getByRole('button', { name: /高级设置/ }).click();
  await panel.getByLabel('Client ID', { exact: true }).fill(syntheticClient);
  await panel.getByLabel('OAuth Secret', { exact: true }).fill('fixture-client-secret');
  await panel.getByRole('button', { name: '更换自定义凭据', exact: true }).click();
  await page.getByRole('dialog', { name: '切换 OAuth 凭据？' }).getByRole('button', { name: '确认切换并退出会话', exact: true }).click();
  await expect(panel.getByLabel('OAuth Secret', { exact: true })).toHaveValue('');
});

test('failed credential save preserves draft masked and reports native error', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...disconnectedView, state: 'configuration_needed' } }],
    'sync_action:client': [{ error: 'Could not save Google credentials' }],
  });
  const panel = await openSyncSettings(page);
  await panel.getByLabel('Client ID', { exact: true }).fill('fixture.apps.googleusercontent.com');
  const secret = panel.getByLabel('OAuth Secret', { exact: true });
  await secret.fill('fixture-secret');
  await panel.getByRole('button', { name: '使用自定义凭据登录', exact: true }).click();
  await expect(panel.getByRole('alert').filter({ hasText: 'Could not save Google credentials' })).toBeVisible();
  await expect(secret).toHaveValue('fixture-secret');
  await expect(secret).toHaveAttribute('type', 'password');
});

test('an empty local library initializes the single verified dataset without a three-way choice', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: { ...preview, local_empty: true, local: { vocabulary: 0, grammar: 0, categories: 0, recent_update: null } } } }],
    'sync_action:connect': [{ value: { kind: 'status', data: syncView } }],
  });
  await openSyncSettings(page);
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action' && (c.args?.action as { action: string }).action === 'connect').map((c) => c.args?.action))).toEqual([{ action: 'connect', folder_id: 'folder-one', choice: 'merge' }]);
  await expect(page.getByRole('radio', { name: '合并两端（推荐）', exact: true })).not.toBeVisible();
});

for (const choice of ['replace_local', 'new_dataset'] as const) {
  test(`first connection explicitly submits ${choice} after real summaries`, async ({ page }) => {
    await nativeFixture(page, {
      sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
      'sync_action:preview': [{ value: { kind: 'preview', data: preview } }],
      'sync_action:connect': [{ value: { kind: 'status', data: syncView } }],
    });
    await openSyncSettings(page);
    const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
    await expect(dialog.getByRole('region', { name: '本机', exact: true })).toContainText('12');
    await dialog.getByRole('radio', { name: choice === 'replace_local' ? '备份本机后用云端替换' : '新建独立数据集', exact: true }).check();
    await dialog.getByRole('button', { name: '确认选择' }).click();
    await expect(dialog).not.toBeVisible();
    expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').at(-1)?.args?.action)).toEqual({ action: 'connect', folder_id: choice === 'new_dataset' ? null : 'folder-one', choice });
  });
}

test('incomplete remote preview blocks merge and replacement while allowing an independent dataset', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: { ...preview, remote: { ...preview.remote, ready: false, report: { ...preview.remote.report, status: 'waiting_for_complete_batch', detail: 'Missing operation segment' } } } } }],
  });
  await openSyncSettings(page);
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('radio', { name: '新建独立数据集', exact: true })).toBeEnabled();
  await expect(dialog.getByRole('alert')).toContainText('Missing operation segment');
  await page.keyboard.press('Escape');
  await expect(dialog).not.toBeVisible();
});

test('first connection recommends merge after both datasets are previewed', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: datasetRoots } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: preview } }],
    'sync_action:connect': [{ value: { kind: 'status', data: syncView } }],
  });
  await openSyncSettings(page);
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await dialog.getByLabel('云端数据集', { exact: true }).selectOption('folder-two');
  await expect(dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true })).toBeChecked();
  await dialog.getByRole('button', { name: '确认选择' }).click();
  await expect(dialog).not.toBeVisible();
});

test('Google account controls show real status and connect, cancel, disconnect through native IPC', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: disconnectedView }],
    'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }],
    'sync_action:oauth_cancel': [{ value: { kind: 'accepted', data: { started: true } } }],
    'sync_action:disconnect': [{ value: { kind: 'status', data: disconnectedView } }],
  });
  const panel = await openSyncSettings(page);
  await panel.getByRole('button', { name: '登录 Google Drive', exact: true }).click();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...disconnectedView, state: 'authorizing' });
  await panel.getByRole('button', { name: '取消登录', exact: true }).click();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), syncView);
  await expect(panel).toContainText('fixture@example.invalid');
  await expect(panel).toContainText('Lexique Sync');
  await panel.getByRole('button', { name: '断开连接', exact: true }).click();
  await expect(panel.getByRole('button', { name: '登录 Google Drive', exact: true })).toBeEnabled();
});

for (const theme of ['neo_ink', 'e_ink', 'gray_eink'] as const) {
  for (const locale of ['zh', 'en', 'fr'] as const) {
    test(`${locale} sync settings layout adapts cleanly to ${theme}`, async ({ page }) => {
      await nativeFixture(page, {
        interface_preferences: [{ value: { locale, theme } }],
        sync_status: [{ value: disconnectedView }],
      });
      await page.setViewportSize({ width: 390, height: 700 });
      await page.goto('/');
      await page.locator('.sync-sidebar button').click();
      const text = syncMessages[locale];
      const panel = page.getByRole('region', { name: text.title, exact: true });
      await expect(panel.getByRole('button', { name: text.connect, exact: true })).toBeVisible();
      await expect(panel.getByRole('button', { name: new RegExp(text.advanced) })).toHaveAttribute('aria-expanded', 'false');
      await expect.poll(() => page.locator('.workspace').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
    });
  }
}
