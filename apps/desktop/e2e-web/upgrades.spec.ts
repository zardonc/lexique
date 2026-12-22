import { test, expect } from '@playwright/test';
import { start, create, save, stored } from './helpers';

for (const kind of ['vocabulary', 'grammar'] as const) test(`schema change retains accessible unsaved ${kind} drafts and blocks writes`, async ({ page, context }) => {
  await start(page); await create(page, 'école'); await save(page);
  if (kind === 'vocabulary') await page.locator('#personal-notes').fill('unsaved vocabulary text');
  else {
    await page.getByRole('button', { name: 'New grammar note', exact: true }).click();
    await page.locator('#grammar-title').fill('unsaved grammar title');
    await page.locator('#grammar-body').fill('unsaved grammar text');
  }
  const before = await stored(page), newer = await context.newPage(); await newer.goto('/src/web/database.ts');
  await newer.evaluate(async () => {
    await new Promise<void>((resolve, reject) => {
      const request = indexedDB.open('lexique_learning_v1', 2);
      request.onsuccess = () => { request.result.close(); resolve(); }; request.onerror = () => reject(request.error);
    });
  });
  await expect(page.getByRole('alert')).toContainText('Reload this tab');
  const input = page.locator(kind === 'vocabulary' ? '#personal-notes' : '#grammar-body');
  await expect(input).toHaveValue(`unsaved ${kind} text`); await input.focus(); await expect(input).toBeFocused();
  if (kind === 'grammar') await expect(page.locator('#grammar-title')).toHaveValue('unsaved grammar title');
  await page.getByRole('button', { name: kind === 'vocabulary' ? 'Save' : 'Save note', exact: true }).click();
  await expect(input).toHaveValue(`unsaved ${kind} text`);
  const after = await stored(newer); expect(after.vocabulary).toEqual(before.vocabulary);
  expect(after.grammar).toEqual(before.grammar); expect(after.sync_outbox).toEqual(before.sync_outbox);
  await newer.close();
});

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
