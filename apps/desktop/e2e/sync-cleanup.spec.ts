import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { syncMessages } from '../src/sync-content';

for (const locale of ['zh', 'en', 'fr'] as const) {
  test(`${locale} pending cleanup pauses sync and offers an explicit retry`, async ({ page }) => {
    const text = syncMessages[locale], paused = { ...syncView, cleanup_pending: true };
    const disconnected = { ...syncView, cleanup_pending: false, state: 'disconnected', folder_id: null, folder_name: null, account_email: null };
    await nativeFixture(page, {
      interface_preferences: [{ value: { locale, theme: 'neo_ink' } }],
      sync_status: [{ value: paused }],
      'sync_action:disconnect': [{ error: 'Credential store locked' }, { value: { kind: 'status', data: disconnected } }],
    });
    await page.goto('/');
    const sidebar = page.locator('.sync-sidebar button');
    await expect(sidebar).toHaveAccessibleName(text.cleanupPaused);
    await sidebar.click();
    const panel = page.getByRole('region', { name: text.title, exact: true });
    await expect(panel.getByRole('alert').filter({ hasText: text.cleanupHint })).toBeVisible();
    await expect(panel.getByRole('button', { name: text.connect, exact: true })).toHaveCount(0);
    await expect(panel.getByRole('button', { name: text.syncNow, exact: true })).toHaveCount(0);
    await panel.getByText(text.advanced, { exact: true }).click();
    await expect(panel.getByLabel(text.client, { exact: true })).toBeDisabled();
    await expect(panel.getByLabel(text.clientSecret, { exact: true })).toBeDisabled();
    await expect(panel.getByRole('button', { name: text.replaceCustom, exact: true })).toBeDisabled();
    await panel.getByRole('button', { name: text.retryCleanup, exact: true }).click();
    await expect(panel.getByRole('alert').filter({ hasText: 'Credential store locked' })).toBeVisible();
    await expect(panel).toContainText(syncView.account_email!);
    await expect(sidebar).toHaveAccessibleName(text.cleanupPaused);
    await panel.getByRole('button', { name: text.retry, exact: true }).click();
    await expect(panel.getByRole('button', { name: text.retryCleanup, exact: true })).toBeEnabled();
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').map((call) => call.args?.action))).toEqual([{ action: 'disconnect' }]);
    await panel.getByRole('button', { name: text.retryCleanup, exact: true }).click();
    await expect(panel.getByRole('button', { name: text.connect, exact: true })).toBeEnabled();
    await expect(panel.getByRole('button', { name: text.retryCleanup, exact: true })).toHaveCount(0);
    await expect(panel).not.toContainText(syncView.account_email!);
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action').map((call) => call.args?.action))).toEqual([{ action: 'disconnect' }, { action: 'disconnect' }]);
  });
}

test('disconnect failure reloads persistent pause even without a status event', async ({ page }) => {
  await nativeFixture(page, {
    sync_status: [{ value: syncView }, { value: { ...syncView, cleanup_pending: true } }],
    'sync_action:disconnect': [{ error: 'Credential store locked' }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）', exact: true });
  await panel.getByText(syncMessages.zh.advanced, { exact: true }).click();
  const clientInput = panel.getByLabel(syncMessages.zh.client, { exact: true });
  const secretInput = panel.getByLabel(syncMessages.zh.clientSecret, { exact: true });
  await clientInput.fill('draft-client.apps.googleusercontent.com');
  await secretInput.fill('draft-secret-value');
  await panel.getByRole('button', { name: syncMessages.zh.showSecret, exact: true }).click();
  await expect(secretInput).toHaveAttribute('type', 'text');
  await panel.getByRole('button', { name: '断开连接', exact: true }).click();
  await expect(panel.getByRole('button', { name: '重试清理', exact: true })).toBeEnabled();
  await expect(panel.getByRole('button', { name: '立即同步', exact: true })).toHaveCount(0);
  await expect(panel.getByRole('alert').filter({ hasText: 'Credential store locked' })).toBeVisible();
  await expect(clientInput).toHaveValue('');
  await expect(secretInput).toHaveValue('');
  await expect(secretInput).toHaveAttribute('type', 'password');
});

test('remote revocation failure shows a completed local disconnect with a warning', async ({ page }) => {
  const disconnected = { ...syncView, state: 'disconnected', folder_id: null, folder_name: null, account_email: null };
  await nativeFixture(page, {
    sync_status: [{ value: syncView }, { value: disconnected }],
    'sync_action:disconnect': [{ error: 'Google revocation offline' }],
  });
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）', exact: true });
  await panel.getByRole('button', { name: '断开连接', exact: true }).click();
  await expect(panel.getByRole('button', { name: syncMessages.zh.connect, exact: true })).toBeEnabled();
  await expect(panel.getByRole('button', { name: '重试清理', exact: true })).toHaveCount(0);
  await expect(panel.getByText(syncMessages.zh.states.disconnected, { exact: true })).toBeVisible();
  await expect(panel.getByRole('alert').filter({ hasText: 'Google revocation offline' })).toBeVisible();
});
