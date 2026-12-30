import { test, expect } from '@playwright/test';
import { start, create, save, stored } from './helpers';

for (const fault of ['abort', 'quota', 'unwritable'] as const) {
  test(`${fault} retains input and rolls back vocabulary, identities and outbox`, async ({ page }) => {
    await start(page); await create(page, 'école'); await page.locator('#personal-notes').fill('retain me');
    await page.evaluate((fault) => {
      if (fault === 'unwritable') {
        const original = IDBDatabase.prototype.transaction;
        IDBDatabase.prototype.transaction = function (stores, mode, options) {
          if (mode === 'readwrite') { IDBDatabase.prototype.transaction = original; throw new DOMException('Private storage is not writable', 'SecurityError'); }
          return original.call(this, stores, mode, options);
        };
        return;
      }
      const original = IDBObjectStore.prototype.put;
      IDBObjectStore.prototype.put = function (value, key) {
        if (fault === 'quota' && this.name === 'sync_outbox') { IDBObjectStore.prototype.put = original; throw new DOMException('Storage quota exceeded', 'QuotaExceededError'); }
        const request = key === undefined ? original.call(this, value) : original.call(this, value, key);
        if (fault === 'abort' && this.name === 'vocabulary') {
          IDBObjectStore.prototype.put = original; request.addEventListener('success', () => this.transaction.abort(), { once: true });
        }
        return request;
      };
    }, fault);
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.getByRole('alert')).toContainText(/aborted|quota|not writable/);
    await expect(page.locator('#personal-notes')).toHaveValue('retain me');
    const rows = await stored(page);
    expect(rows.vocabulary).toEqual([]); expect(rows.sync_identities).toEqual([]); expect(rows.sync_outbox).toEqual([]); expect(rows.sync_state).toEqual([]);
    await save(page); await expect(page.getByTestId('web-pending')).toContainText('1');
    await page.reload(); await expect(page.locator('.vocabulary-list')).toContainText('école');
  });
}

test('a newer schema closes this tab and prevents further writes without discarding input', async ({ page, context }) => {
  await start(page); await create(page, 'école'); await page.locator('#personal-notes').fill('retained draft');
  const upgrade = await context.newPage(); await upgrade.goto('/web.html');
  await upgrade.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('lexique_learning_v1', 2); request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error);
    }); db.close();
  });
  await expect(page.getByRole('alert')).toContainText('Reload this tab');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.locator('#personal-notes')).toHaveValue('retained draft');
  expect((await stored(page)).vocabulary).toEqual([]);
});
