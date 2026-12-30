import { expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import type { WebRuntimeAdapter } from '../src/web/runtime';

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
export async function grammar(page: Page, title: string) {
  await page.getByRole('tab', { name: 'Grammar', exact: true }).click();
  await page.getByRole('button', { name: 'New grammar note', exact: true }).click();
  await page.locator('#grammar-title').fill(title); await page.locator('#grammar-body').fill('Use le or la.');
  await page.getByRole('button', { name: 'Save note', exact: true }).click();
  await page.getByRole('button', { name: 'Make question-answer card', exact: true }).click();
  await page.locator('#grammar-question').fill('Which article?'); await page.locator('#grammar-answer').fill('le');
  await page.getByRole('button', { name: 'Save and add to review', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Save question-answer card', exact: true })).toBeDisabled();
}
export async function runtimeCall(page: Page, method: string, ...args: unknown[]) {
  return page.evaluate(async ({ method, args }) => {
    const path = '/src/web/runtime.ts';
    const module = await import(path) as { readonly WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new module.WebRuntimeAdapter(() => {});
    try {
      const api = host.adapter as unknown as Record<string, (...args: unknown[]) => Promise<unknown>>;
      return { ok: true, result: await api[method](...args) };
    } catch (cause) {
      return { ok: false, code: (cause as { readonly code?: string }).code ?? null, detail: String(cause) };
    } finally { await host.close(); }
  }, { method, args });
}
export async function failWrite(page: Page, fault: 'abort' | 'quota' | 'unwritable', store = fault === 'quota' ? 'sync_outbox' : 'cards') {
  await page.evaluate(({ fault, store }) => {
    if (fault === 'unwritable') {
      const original = IDBDatabase.prototype.transaction;
      IDBDatabase.prototype.transaction = function (stores, mode, options) {
        if (mode === 'readwrite') { IDBDatabase.prototype.transaction = original; throw new DOMException('Private storage is not writable', 'SecurityError'); }
        return original.call(this, stores, mode, options);
      }; return;
    }
    const original = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function (value, key) {
      if (fault === 'quota' && this.name === store) { IDBObjectStore.prototype.put = original; throw new DOMException('Storage quota exceeded', 'QuotaExceededError'); }
      const request = key === undefined ? original.call(this, value) : original.call(this, value, key);
      if (fault === 'abort' && this.name === store) {
        IDBObjectStore.prototype.put = original; request.addEventListener('success', () => this.transaction.abort(), { once: true });
      }
      return request;
    };
  }, { fault, store });
}
export async function stored(page: Page, additional: readonly string[] = []) {
  return page.evaluate(async (additional) => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error);
    });
    const names = ['vocabulary', 'grammar', 'categories', 'memberships', 'cards', 'ratings', 'retained_usage', 'metadata', 'sync_settings_clock', 'sync_state', 'sync_identities', 'sync_outbox', 'sync_batches', 'sync_upload_sessions', ...additional];
    const result: Record<string, unknown[]> = {};
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(names, 'readonly'); tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error);
      for (const name of names) { const request = tx.objectStore(name).getAll(); request.onsuccess = () => { result[name] = request.result; }; }
    }); db.close(); return result;
  }, additional);
}
