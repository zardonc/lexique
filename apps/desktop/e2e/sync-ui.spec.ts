import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { datasetRoots, preview, syncView } from './sync-fixture';

test('selected sync settings retain e-ink contrast while hovered', async ({ page }) => {
  await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme: 'e_ink' } }],
    sync_status: [{ value: { ...syncView, state: 'disconnected', account_email: null, folder_id: null } }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  const selected = page.locator('[data-settings-group="sync"]');
  await selected.hover();
  await expect(selected).toHaveCSS('background-color', 'rgb(10, 10, 10)');
  await expect(selected).toHaveCSS('color', 'rgb(255, 255, 255)');
  await page.locator('#main-page-heading').hover();
  await expect(selected).toHaveCSS('background-color', 'rgb(10, 10, 10)');
});

test('sidebar opens the sync settings group and switching groups clears sensitive client drafts', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'disconnected', account_email: null, folder_id: null } }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await expect(page.locator('[data-settings-group="sync"]')).toHaveAttribute('aria-selected', 'true');
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await panel.getByRole('button', { name: /高级设置/ }).click();
  const client = panel.getByLabel('Client ID', { exact: true });
  const secret = panel.getByLabel('OAuth Secret', { exact: true });
  await client.fill('fixture-draft.apps.googleusercontent.com');
  await secret.fill('fixture-draft-secret');
  await page.locator('[data-settings-group="interface"]').click();
  await expect(panel).not.toBeVisible();
  await page.locator('[data-settings-group="sync"]').click();
  await expect(client).toHaveValue('');
  await expect(secret).toHaveValue('');
  expect(await page.evaluate(() => window.testNative.calls.some((call) => call.command === 'sync_action'))).toBe(false);
});

test('a first-connect event on a hidden settings group waits until the user returns', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'disconnected', account_email: null, folder_id: null } }],
    'sync_action:preview': [{ value: { kind: 'preview', data: preview } }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await page.locator('[data-settings-group="interface"]').click();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] });
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.locator('[data-settings-group="sync"]').click();
  const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape'); await expect(dialog).not.toBeVisible();
  const reopen = page.getByRole('button', { name: '选择同步数据集', exact: true });
  await reopen.click(); await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape'); await expect(dialog).not.toBeVisible();
  await expect(reopen).toBeFocused();
  expect(await page.evaluate(() => window.testNative.calls.some((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'connect'))).toBe(false);
});

for (const theme of ['neo_ink', 'e_ink', 'gray_eink'] as const) {
  test(`first-connect dialog inherits ${theme} and fits the minimum window`, async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 600 });
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }],
      sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
      'sync_action:preview': [{ value: { kind: 'preview', data: preview } }] });
    await page.goto('/'); await page.locator('.sync-sidebar button').click();
    const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
    await expect(dialog).toBeVisible();
    expect(await dialog.evaluate((element) => element.closest('.app')?.getAttribute('data-theme'))).toBe(theme);
    await expect.poll(() => dialog.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(1);
    const bounds = await dialog.boundingBox();
    expect(bounds).not.toBeNull();
    expect(bounds!.x).toBeGreaterThanOrEqual(0); expect(bounds!.y).toBeGreaterThanOrEqual(0);
    expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(360);
    expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(600);
    await dialog.getByRole('radio', { name: '合并两端（推荐）', exact: true }).check();
    await expect(dialog.getByRole('button', { name: '确认选择' })).toBeEnabled();
  });
}
