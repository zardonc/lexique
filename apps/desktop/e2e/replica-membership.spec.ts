import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';

test('replica retirement requires an explicit second upgrade confirmation', async ({ page }) => {
  const target = '3'.repeat(32), replicas = [{ replica_id: target, platform: 'web', first_sync_at: '2020-01-01T00:00:00Z', last_sync_at: '2020-01-01T00:00:00Z', active: true }];
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, pending: 0, replicas } }],
    'sync_action:retire_replica': [{ value: { kind: 'status', data: { ...syncView, pending: 0, epoch: 2, replicas: [{ ...replicas[0], active: false }] } } }] });
  await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('tab', { name: '云端同步', exact: true }).click();
  const roster = page.getByRole('region', { name: '已关联同步副本' });
  await expect(roster).toContainText(target); await expect(roster).toContainText('web');
  await roster.getByRole('button', { name: '退役副本', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '确认退役副本' });
  await expect(dialog).toContainText('旧版 v1 客户端需要升级');
  await expect(dialog.getByRole('button', { name: '确认退役', exact: true })).toBeDisabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action'))).toHaveLength(0);
  await dialog.getByRole('checkbox').check(); await dialog.getByRole('button', { name: '确认退役', exact: true }).click();
  await expect(roster).toContainText('已退役');
  expect(await page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action').map((c) => c.args?.action)))
    .toEqual([{ action: 'retire_replica', replica_id: target, confirmed: true }]);
});
