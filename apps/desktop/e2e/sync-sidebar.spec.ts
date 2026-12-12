import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { syncMessages } from '../src/sync-content';

for (const locale of ['en', 'fr'] as const) {
  test(`portable-copy notice waits for saved ${locale} preferences`, async ({ page }) => {
    const view = { ...syncView, replica_rotated: true };
    await nativeFixture(page, {
      sync_status: [{ gate: 'sync', value: view }],
      interface_preferences: [{ gate: 'preferences', value: { locale, theme: 'neo_ink' } }],
    });
    await page.goto('/');
    await expect.poll(() => page.evaluate(() => window.testNative.calls.some((call) => call.command === 'sync_status'))).toBe(true);
    await page.evaluate(() => window.testNative.release('sync'));
    await expect(page.locator('.sync-sidebar')).toContainText('已同步');
    await page.evaluate(() => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
    expect(await page.locator('.success-toast [role="status"]').textContent()).toBe('');
    await page.evaluate(() => window.testNative.release('preferences'));
    const translated = page.getByRole('region', { name: 'Notifications', exact: true });
    await expect(translated.getByRole('status')).toHaveText(syncMessages[locale].replicaHint);
    await translated.getByRole('button', { name: locale === 'en' ? 'Close' : 'Fermer', exact: true }).click();
    await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...view, pending: 1, state: 'pending_upload' });
    await expect(page.locator('.sync-sidebar')).toContainText(syncMessages[locale].states.pending_upload);
    await expect(translated).toBeHidden();
  });
}

test('portable-copy notice appears on startup once per replica without opening settings', async ({ page }) => {
  const view = { ...syncView, replica_rotated: true };
  await nativeFixture(page, { sync_status: [{ value: view }] });
  await page.goto('/');
  const notice = page.getByRole('region', { name: '通知', exact: true });
  await expect(notice.getByRole('status')).toContainText('已分配新的设备身份');
  await notice.getByRole('button', { name: '关闭', exact: true }).click();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...view, pending: 1, state: 'pending_upload' });
  await expect(page.locator('.sync-sidebar')).toContainText('待上传');
  await expect(notice).toBeHidden();
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...view, replica_id: '9'.repeat(32) });
  await expect(notice.getByRole('status')).toContainText('已分配新的设备身份');
});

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
