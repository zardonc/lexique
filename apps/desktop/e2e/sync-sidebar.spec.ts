import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';

test('sidebar displays actionable status and conflict badges without disabling learning', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: syncView }], 'sync_action:manual': [{ value: { kind: 'accepted', data: { started: true } } }] });
  await page.goto('/');
  const status = page.locator('.sync-sidebar');
  await expect(status).toContainText('已同步');
  await status.getByRole('button').click();
  expect(await page.evaluate(() => window.testNative.calls.at(-1)?.args?.action)).toEqual({ action: 'manual' });
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, state: 'pending_upload', pending: 7 });
  await expect(status).toContainText('7');
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, state: 'offline' });
  await expect(status).toContainText('离线');
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, state: 'syncing' });
  await expect(status).toContainText('正在同步');
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, conflicts: 2 });
  await expect(status).toContainText('同步冲突');
  await expect(status).toContainText('2');
  await expect(page.getByRole('button', { name: '笔记', exact: true })).toBeEnabled();
  await status.getByRole('button').click();
  await expect(page.getByRole('heading', { name: '同步冲突', exact: true }).first()).toBeVisible();
});
