import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { syncMessages } from '../src/sync-content';
import type { SyncView } from '../src/platform/sync';

const onedrive: SyncView = { ...syncView, provider: 'onedrive', available_providers: ['google_drive', 'onedrive'],
  state: 'disconnected', folder_id: null, folder_name: null, account_email: null, default_client_available: false };
const client = '12345678-1234-1234-1234-123456789abc';

test('provider cards switch authorization fields and clear unsaved credentials', async ({ page }) => {
  const google = { ...syncView, state: 'disconnected', folder_id: null, account_email: null, available_providers: ['google_drive', 'onedrive'] };
  await nativeFixture(page, { sync_status: [{ value: google }], 'sync_action:provider': [
    { value: { kind: 'status', data: onedrive } }, { value: { kind: 'status', data: google } },
  ] });
  await page.goto('/');
  await page.locator('.sidebar > button[data-page="7"]').click();
  await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
  await page.getByRole('button', { name: '高级设置', exact: true }).click();
  await page.locator('#sync-client-id').fill('google-draft');
  await page.locator('#sync-client-secret').fill('google-secret-draft');
  await page.getByRole('radio', { name: 'OneDrive', exact: true }).check();
  await expect(page.getByRole('group', { name: 'OneDrive · 连接与授权', exact: true })).toBeVisible();
  await expect(page.locator('#sync-client-id')).toHaveValue('');
  await expect(page.locator('#sync-client-secret')).toHaveCount(0);
  await page.locator('#sync-client-id').fill(client);
  await page.getByRole('radio', { name: 'Google Drive', exact: true }).check();
  await expect(page.getByRole('group', { name: 'Google Drive · 连接与授权', exact: true })).toBeVisible();
  await expect(page.locator('#sync-client-id')).toHaveValue('');
  await expect(page.locator('#sync-client-secret')).toHaveValue('');
  expect(await page.evaluate(() => window.testNative.calls.filter(c => c.command === 'sync_action').map(c => c.args?.action))).toEqual([
    { action: 'provider', provider: 'onedrive' }, { action: 'provider', provider: 'google_drive' },
  ]);
});

for (const [locale, admin] of [
  ['zh', '组织管理员尚未允许此应用访问 OneDrive。'],
  ['en', 'Your organization has not allowed this app to access OneDrive.'],
  ['fr', 'Votre organisation n’a pas autorisé cette application à accéder à OneDrive.'],
] as const) {
  test(`${locale} OneDrive consent errors explain recovery`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale, theme: 'neo_ink' } }],
      sync_status: [{ value: { ...onedrive, error: 'sync_onedrive_admin_consent' } }] });
    await page.goto('/');
    await page.locator('.sidebar > button[data-page="7"]').click();
    await page.getByRole('tab', { name: syncMessages[locale].title, exact: true }).click();
    await expect(page.getByRole('alert').filter({ hasText: admin })).toBeVisible();
  });
}

test('OneDrive rejects a malformed UUID before invoking native authorization', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: onedrive }] });
  await page.goto('/');
  await page.locator('.sidebar > button[data-page="7"]').click();
  await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
  await page.locator('#sync-client-id').fill('invalid');
  await page.getByRole('button', { name: '登录 OneDrive', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'UUID' })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter(c => c.command === 'sync_action'))).toEqual([]);
});

for (const [locale, login] of [['zh', '登录 OneDrive'], ['en', 'Sign in with OneDrive'], ['fr', 'Se connecter à OneDrive']] as const) {
  test(`${locale} OneDrive login submits only a UUID and clears the draft`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale, theme: 'neo_ink' } }],
      sync_status: [{ value: onedrive }],
      'sync_action:client': [{ value: { kind: 'status', data: { ...onedrive, client_mode: 'byo' } } }],
      'sync_action:oauth_start': [{ value: { kind: 'accepted', data: { started: true } } }] });
    await page.goto('/');
    await page.locator('.sidebar > button[data-page="7"]').click();
    await page.getByRole('tab', { name: syncMessages[locale].title, exact: true }).click();
    const panel = page.locator('.sync-settings');
    await expect(panel.locator('#sync-client-id')).toBeVisible();
    await expect(panel.locator('#sync-client-secret')).toHaveCount(0);
    await panel.locator('#sync-client-id').fill(client);
    await panel.getByRole('button', { name: login, exact: true }).click();
    await expect(panel.locator('#sync-client-id')).toHaveValue('');
    expect(await page.evaluate(() => window.testNative.calls.filter(c => c.command === 'sync_action').map(c => c.args?.action))).toEqual([
      { action: 'client', client_id: client, client_secret: null }, { action: 'oauth_start' },
    ]);
  });
}

test('disconnecting Google enables an explicit OneDrive provider switch with local pending changes', async ({ page }) => {
  const google = { ...syncView, available_providers: ['google_drive', 'onedrive'] };
  await nativeFixture(page, { sync_status: [{ value: google }],
    'sync_action:disconnect': [{ value: { kind: 'status', data: { ...google, state: 'disconnected', folder_id: null, folder_name: null, account_email: null } } }],
    'sync_action:provider': [{ value: { kind: 'status', data: onedrive } }] });
  await page.goto('/');
  await page.locator('.sidebar > button[data-page="7"]').click();
  await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
  const provider = page.getByRole('radio', { name: 'OneDrive', exact: true });
  await expect(provider).toBeDisabled();
  await page.locator('.sync-settings').getByRole('button', { name: '断开连接', exact: true }).click();
  await expect(provider).toBeEnabled();
  await provider.check();
  await expect(provider).toBeChecked();
  await expect(page.locator('#sync-client-id')).toBeVisible();
});
