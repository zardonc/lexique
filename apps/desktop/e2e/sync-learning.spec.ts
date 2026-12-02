import { expect, test } from '@playwright/test';
import { nativeFixture, record } from './native-fixture';
import { syncView } from './sync-fixture';

test('sync completion reloads eligibility while preserving an unaffected revealed review card', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: syncView }], review_queue: [{ value: { queue: { cards: [{ id: 1, vocabulary_id: 1, kind: 'recognition' }], reason: null, available_at: null }, record, audio_pending: false, audio_error: null } }] });
  await page.goto('/'); await page.getByRole('button', { name: '闪卡复习', exact: true }).click();
  await page.getByRole('button', { name: '显示答案', exact: true }).click();
  await expect(page.getByRole('button', { name: '记得', exact: true })).toBeEnabled();
  const reads = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'review_queue').length);
  await page.evaluate((value) => window.testNative.emit('lexique-sync-status', value), { ...syncView, last_sync_at: '2026-12-01T11:00:00Z' });
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'review_queue').length)).toBeGreaterThan(reads);
  await expect(page.getByRole('button', { name: '显示答案', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '记得', exact: true })).toBeEnabled();
});
