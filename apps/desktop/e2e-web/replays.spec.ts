import { test, expect } from '@playwright/test';
import { start, stored, create, save, openWord } from './helpers';
import type { WebRuntimeAdapter } from '../src/web/runtime';

test('a retried save replays the committed record and rejects reuse with changed input', async ({ page }) => {
  await start(page);
  const result = await page.evaluate(async () => {
    const path = '/src/web/runtime.ts';
    const { WebRuntimeAdapter } = await import(path) as { WebRuntimeAdapter: new (onStatus: (message: string) => void) => WebRuntimeAdapter };
    const host = new WebRuntimeAdapter(() => {});
    const request = { operation: 'same-save', headword: 'école', notes: 'retain', example_fr: '', example_zh: '', example_sense: null, more_examples: [], id: null, revision: null };
    try {
      const first = await host.adapter.saveVocabulary(request), retry = await host.adapter.saveVocabulary(request);
      let reused = '';
      try { await host.adapter.saveVocabulary({ ...request, notes: 'changed' }); } catch (cause) { reused = String(cause); }
      return { first: first?.outcome, retry: retry?.outcome, id: retry?.record.id, reused };
    } finally { await host.close(); }
  });
  expect(result).toMatchObject({ first: 'created', retry: 'replayed', id: 1 }); expect(result.reused).toContain('different input');
  const rows = await stored(page); expect(rows.vocabulary).toHaveLength(1); expect(rows.sync_outbox).toHaveLength(1);
});

test('adding a missing listening sibling preserves an imported recognition schedule', async ({ page }) => {
  await start(page); await create(page, 'école'); await save(page);
  const before = await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => { const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); });
    const card = { id: 1, vocabulary_id: 1, kind: 'recognition', revision: 7,
      card: { phase: 'review', memory: { stability: 4, difficulty: 5 }, last_review_at: 1797681600, due_at: 1797768000 } };
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(['cards', 'sync_identities', 'metadata'], 'readwrite', { durability: 'strict' });
      tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error);
      tx.objectStore('cards').put(card); tx.objectStore('sync_identities').put({ key: 'card:1', local_id: 1,
        entity: { entity_kind: 'card', sync_id: 'cccccccccccccccccccccccccccccccc', generation: '1', parent_op_id: null } });
      const state = tx.objectStore('metadata').get('state'); state.onsuccess = () => tx.objectStore('metadata').put({ ...state.result, cards: 1, revision: state.result.revision + 1 });
    }); db.close(); return card;
  });
  await page.reload(); await openWord(page, 'école'); await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('listening');
  const rows = await stored(page); expect(rows.cards).toHaveLength(2); expect(rows.cards[0]).toEqual(before); expect(rows.sync_outbox).toHaveLength(2);
  expect(rows.cards[1]).not.toHaveProperty('paused');
});
