import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { syncMessages } from '../src/sync-content';

test('settings shows the only active provider and blocks changes while connected', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: syncView }] });
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
  const provider = page.getByRole('radio', { name: 'Google Drive', exact: true });
  await expect(provider).toBeChecked();
  await expect(provider).toBeDisabled();
  await expect(page.getByRole('radio', { name: 'OneDrive', exact: true })).toBeDisabled();
});

for (const [locale, , label, message] of [
  ['zh', '设置', '云盘提供商', '请先断开当前云盘连接，再切换提供商。'],
  ['en', 'Settings', 'Cloud provider', 'Disconnect the current cloud connection before changing providers.'],
  ['fr', 'Paramètres', 'Fournisseur cloud', 'Déconnectez le cloud actuel avant de changer de fournisseur.'],
] as const) {
  test(`${locale} settings displays the provider-switch error`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale, theme: 'neo_ink' } }],
      sync_status: [{ value: { ...syncView, error: 'sync_provider_connected' } }] });
    await page.goto('/');
    await page.locator('.sidebar > button[data-page="7"]').click();
    await page.getByRole('tab', { name: syncMessages[locale].title, exact: true }).click();
    await expect(page.getByRole('group', { name: label, exact: true }).getByRole('radio', { name: 'Google Drive', exact: true })).toBeDisabled();
    await expect(page.getByRole('alert').filter({ hasText: message })).toBeVisible();
  });
}

test('unavailable providers stay visible and cannot be selected', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'disconnected', folder_id: null, account_email: null } }] });
  await page.goto('/');
  await page.locator('.sidebar > button[data-page="7"]').click();
  await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Google Drive', exact: true })).toBeEnabled();
  await expect(page.getByRole('radio', { name: 'OneDrive', exact: true })).toBeDisabled();
  await expect(page.locator('.sync-provider-options')).toContainText('当前客户端未启用');
});

for (const state of ['authorizing', 'cleanup_pending'] as const) {
  test(`${state} keeps provider selection locked`, async ({ page }) => {
    await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: state === 'authorizing' ? state : 'disconnected',
      available_providers: ['google_drive', 'onedrive'], cleanup_pending: state === 'cleanup_pending', folder_id: null, account_email: null } }] });
    await page.goto('/');
    await page.locator('.sidebar > button[data-page="7"]').click();
    await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
    await expect(page.getByRole('radio', { name: 'Google Drive', exact: true })).toBeChecked();
    await expect(page.getByRole('radio', { name: 'OneDrive', exact: true })).toBeDisabled();
  });
}

test('failed provider switch preserves the current configuration and reports the error', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'disconnected', folder_id: null, account_email: null,
    available_providers: ['google_drive', 'onedrive'] } }], 'sync_action:provider': [{ error: 'sync_provider_unavailable' }] });
  await page.goto('/');
  await page.locator('.sidebar > button[data-page="7"]').click();
  await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
  await page.getByRole('radio', { name: 'OneDrive', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Google Drive', exact: true })).toBeChecked();
  await expect(page.getByRole('alert').filter({ hasText: syncMessages.zh.providerUnavailable })).toBeVisible();
  await expect(page.getByRole('group', { name: 'Google Drive · 连接与授权', exact: true })).toBeVisible();
});

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  for (const width of [1366, 360]) {
    test(`${theme} cloud configuration fits a ${width}px viewport`, async ({ page }, testInfo) => {
      await page.setViewportSize({ width, height: 900 });
      await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }],
        sync_status: [{ value: { ...syncView, available_providers: ['google_drive', 'onedrive'] } }] });
      await page.goto('/');
      await page.locator('.sidebar > button[data-page="7"]').click();
      await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
      await expect(page.getByRole('radio', { name: 'Google Drive', exact: true })).toBeVisible();
      await expect(page.getByRole('radio', { name: 'OneDrive', exact: true })).toBeVisible();
      expect(await page.getByRole('tabpanel', { name: syncMessages.zh.title, exact: true }).evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
      await page.screenshot({ path: testInfo.outputPath(`cloud-settings-${theme}-${width}.png`), fullPage: true });
    });
  }
}
