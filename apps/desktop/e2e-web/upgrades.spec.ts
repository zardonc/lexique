import { test, expect } from '@playwright/test';
import { start, create, save } from './helpers';

test('blocked upgrade gives closing guidance and keeps the existing database', async ({ page, context }) => {
  await start(page); await create(page, 'école'); await save(page);
  await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => {
      const request = indexedDB.open('lexique_learning_v1', 1); request.onsuccess = () => resolve(request.result);
    });
    (window as unknown as { heldDatabase: IDBDatabase }).heldDatabase = db;
  });
  const newer = await context.newPage();
  await newer.addInitScript(() => {
    const original = IDBFactory.prototype.open;
    IDBFactory.prototype.open = function (name, version) { return original.call(this, name, name === 'lexique_learning_v1' && version === 1 ? 2 : version); };
  });
  await newer.goto('/web.html');
  await expect(newer.getByRole('alert')).toContainText('Close other Lexique tabs');
  await expect(newer.getByLabel('Language', { exact: true })).toBeDisabled();
  await page.close();
  await newer.getByLabel('Language', { exact: true }).selectOption('en');
  await expect(newer.locator('.vocabulary-list')).toContainText('école');
  await expect(newer.getByRole('alert')).toHaveCount(0);
});
