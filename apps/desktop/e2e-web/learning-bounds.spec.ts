import { test, expect } from '@playwright/test';
import { start, create, save, runtimeCall } from './helpers';

test('large stored histories and a ten-thousand-card collection use bounded WASM requests', async ({ page }) => {
  // Seeding 10,000 cards and their sync identities requires over 40,000 IndexedDB writes.
  test.slow();
  await start(page); await create(page, 'mot1'); await save(page); await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('recognition');
  expect(await runtimeCall(page, 'reviewSettings', { retention_percent: 80, new_limit: 10000, review_limit: 10000, new_cards_ignore_review_limit: false })).toMatchObject({ ok: true });
  expect(await runtimeCall(page, 'rateReview', { operation: 'first-rating', card_id: 1, expected_revision: 0, rating: 'easy', timezone: 'UTC' })).toMatchObject({ ok: true });
  await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => { const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error); });
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(['vocabulary', 'cards', 'ratings', 'retained_usage', 'sync_identities', 'metadata'], 'readwrite', { durability: 'strict' }); tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error);
      const record = tx.objectStore('vocabulary').get(1); record.onsuccess = () => {
        for (let id = 2; id <= 10000; id++) {
          tx.objectStore('vocabulary').put({ ...record.result, id, headword: `mot${id}` });
          tx.objectStore('cards').put({ id: id + 1, vocabulary_id: id, kind: 'recognition', revision: 0,
            card: { phase: 'new', memory: null, last_review_at: null, due_at: null } });
          for (const kind of ['vocabulary', 'card']) {
            const local_id = kind === 'vocabulary' ? id : id + 1;
            tx.objectStore('sync_identities').put({ key: `${kind}:${local_id}`, local_id,
              entity: { entity_kind: kind, sync_id: crypto.randomUUID().replaceAll('-', ''), generation: '1', parent_op_id: null } });
          }
        }
      };
      const rating = tx.objectStore('ratings').get('first-rating'); rating.onsuccess = () => {
        for (let index = 0; index < 2000; index++) {
          const op_id = crypto.randomUUID().replaceAll('-', '');
          tx.objectStore('ratings').put({ ...rating.result, key: `inactive-${index}`, request: { ...rating.result.request, operation: `inactive-${index}` },
            active: false, order: index + 2, sync_record: { ...rating.result.sync_record, op_id, replica_id: crypto.randomUUID().replaceAll('-', '') } });
          tx.objectStore('retained_usage').put({ key: `retained-${index}`, learning_day: rating.result.learning_day,
            reviewed_at: rating.result.request.now, new_cards: 1, review_cards: 0 });
        }
      };
      const metadata = tx.objectStore('metadata').get('state'); metadata.onsuccess = () => tx.objectStore('metadata').put({ ...metadata.result,
        revision: metadata.result.revision + 1, records: 10000, cards: 10001, rating_order: 2001 });
    }); db.close();
  });
  const queue = await runtimeCall(page, 'reviewQueue');
  expect(queue).toMatchObject({ ok: true, result: { summary: { admitted_count: 7999 }, queue: { cards: [{ id: 3 }, { id: 4 }, { id: 5 }, { id: 6 }] } } });
  expect(await runtimeCall(page, 'reviewSettings', { retention_percent: 80, new_limit: 1, review_limit: 1, new_cards_ignore_review_limit: false })).toMatchObject({ ok: true });
  expect(await runtimeCall(page, 'reviewQueue')).toMatchObject({ ok: true, result: { queue: { cards: [], reason: 'quota' } } });
});
