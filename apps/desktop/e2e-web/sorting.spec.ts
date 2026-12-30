import { test, expect } from '@playwright/test';
import { start } from './helpers';
import type { WebRuntimeAdapter } from '../src/web/runtime';

test('next review sorts learned cards before newly enrolled and unenrolled words', async ({ page }) => {
  await start(page);
  const words = await page.evaluate(async () => {
    const path = '/src/web/runtime.ts';
    const { WebRuntimeAdapter } = await import(path) as { WebRuntimeAdapter: new (status: (message: string) => void) => WebRuntimeAdapter };
    const host = new WebRuntimeAdapter(() => {});
    try {
      for (const headword of ['école', 'côte', 'cote', 'zèbre']) {
        await host.adapter.saveVocabulary({ operation: crypto.randomUUID(), headword, notes: '', example_fr: '', example_zh: '', example_sense: null,
          more_examples: [], id: null, revision: null });
      }
      await host.adapter.addReview(1); await host.adapter.addReview(2); await host.adapter.addReview(4);
      const db = await new Promise<IDBDatabase>((resolve) => { const req = indexedDB.open('lexique_learning_v1'); req.onsuccess = () => resolve(req.result); });
      await new Promise<void>((resolve, reject) => {
        const tx = db.transaction('cards', 'readwrite'); tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error);
        for (const [id, due_at] of [[1, 1797768000], [5, 1797681600]]) {
          const request = tx.objectStore('cards').get(id);
          request.onsuccess = () => tx.objectStore('cards').put({ ...request.result, card: { ...request.result.card, due_at } });
        }
      }); db.close();
      return (await host.adapter.listVocabulary('', 'review-due-asc'))?.map((record) => record.headword);
    } finally { await host.close(); }
  });
  expect(words).toEqual(['zèbre', 'école', 'côte', 'cote']);
});
