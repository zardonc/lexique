import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { syncMessages } from '../src/sync-content';

test('settings shows the only active provider and blocks changes while connected', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: syncView }] });
  await page.goto('/');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('tab', { name: syncMessages.zh.title, exact: true }).click();
  const provider = page.getByLabel('云盘提供商', { exact: true });
  await expect(provider).toHaveValue('google_drive');
  await expect(provider).toBeDisabled();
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
    await expect(page.getByLabel(label, { exact: true })).toBeDisabled();
    await expect(page.getByRole('alert').filter({ hasText: message })).toBeVisible();
  });
}
