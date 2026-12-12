import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { cancelledBatch, pendingBatch, pendingRating, pendingUndo, ratingResult } from './backup-restore-fixture';
import { datasetRoots, preview, syncView } from './sync-fixture';

for (const outcome of ['success', 'backup failure', 'rating uncertainty', 'batch uncertainty'] as const) {
  test(`cloud replacement preserves pending requests through ${outcome}`, async ({ page }) => {
    await nativeFixture(page, { sync_status: [{ value: { ...syncView, state: 'needs_first_connect', datasets: [datasetRoots[0]] } }],
      'sync_action:preview': [{ value: { kind: 'preview', data: preview } }],
      review_rate: outcome === 'rating uncertainty' ? [{ error: 'Rating still uncertain' }] : [{ value: ratingResult }],
      review_batch_status: [{ value: null }, outcome === 'batch uncertainty' ? { error: 'Batch still uncertain' } : { value: cancelledBatch }],
      'sync_action:connect': [outcome === 'backup failure' ? { error: 'Complete backup failed' } : { value: { kind: 'status', data: syncView }, gate: 'replace' }] });
    await page.addInitScript(({ rating, undo, batch }) => {
      localStorage.setItem('lexique-pending-rating-88', JSON.stringify(rating));
      localStorage.setItem('lexique-pending-undo', JSON.stringify(undo));
      localStorage.setItem('lexique-pending-review-batch', JSON.stringify(batch));
      localStorage.setItem('reader-preference', 'keep');
    }, { rating: pendingRating, undo: pendingUndo, batch: pendingBatch });
    await page.goto('/'); await page.getByRole('button', { name: '设置', exact: true }).click(); await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
    const pending = () => page.evaluate(() => Object.fromEntries(Object.keys(localStorage).filter((key) => key.startsWith('lexique-pending-')).map((key) => [key, localStorage.getItem(key)])));
    const original = await pending();
    const dialog = page.getByRole('dialog', { name: '选择同步数据集' });
    await dialog.getByRole('radio', { name: '备份本机后用云端替换', exact: true }).check();
    await dialog.getByRole('button', { name: '确认选择' }).click();
    if (outcome === 'success') {
      await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((c) => c.command === 'sync_action' && (c.args?.action as { action: string }).action === 'connect').length)).toBe(1);
      expect(await pending()).toEqual(original);
      await expect(dialog.getByRole('button', { name: '关闭', exact: true })).toBeDisabled();
      await page.keyboard.press('Escape'); await expect(dialog).toBeVisible();
      await page.evaluate(() => window.testNative.release('replace'));
      await expect(dialog).not.toBeVisible();
      expect(await pending()).toEqual({});
    } else {
      const message = { 'backup failure': 'Complete backup failed', 'rating uncertainty': 'Rating still uncertain', 'batch uncertainty': 'Batch still uncertain' }[outcome];
      await expect(dialog.getByRole('alert')).toContainText(message);
      expect(await pending()).toEqual(original);
      if (outcome !== 'backup failure') expect(await page.evaluate(() => window.testNative.calls.some((c) => c.command === 'sync_action' && (c.args?.action as { action: string }).action === 'connect'))).toBe(false);
      await expect(dialog.getByRole('button', { name: '确认选择' })).toBeEnabled();
    }
    expect(await page.evaluate(() => localStorage.getItem('reader-preference'))).toBe('keep');
  });
}
