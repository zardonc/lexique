import { expect } from '@playwright/test';
import type { Page } from '@playwright/test';

export async function start(page: Page) {
  await page.goto('/web.html');
  await page.getByLabel('Language', { exact: true }).selectOption('en');
  await expect(page.getByTestId('web-storage')).toContainText(/persistent|best-effort/);
}
export async function create(page: Page, headword: string) {
  await page.getByLabel('Headword', { exact: true }).fill(headword);
  await page.getByRole('button', { name: 'Create vocabulary', exact: true }).click();
}
export async function save(page: Page) {
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
}
export async function openWord(page: Page, headword: string) {
  await page.locator('.vocabulary-list button').filter({ hasText: headword }).click();
}
export async function stored(page: Page) {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error);
    });
    const names = ['vocabulary', 'categories', 'memberships', 'cards', 'sync_state', 'sync_identities', 'sync_outbox'];
    const result: Record<string, unknown[]> = {};
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(names, 'readonly'); tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error);
      for (const name of names) { const request = tx.objectStore(name).getAll(); request.onsuccess = () => { result[name] = request.result; }; }
    }); db.close(); return result;
  });
}
