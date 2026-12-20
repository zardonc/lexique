import { test, expect } from '@playwright/test';
import { start, create, save, stored, runtimeCall, failWrite } from './helpers';

for (const fault of ['abort', 'quota', 'unwritable'] as const) {
  test(`${fault} rolls back a rating and preserves editor drafts`, async ({ page }) => {
    await start(page); await create(page, 'école'); await save(page);
    await page.getByRole('button', { name: 'Add to review', exact: true }).click();
    await expect(page.getByTestId('web-cards')).toContainText('recognition');
    await page.locator('#personal-notes').fill('unsaved note');
    const before = await stored(page); await failWrite(page, fault);
    const request = { operation: 'rating-request', card_id: 1, expected_revision: 0, rating: 'easy', timezone: 'UTC' };
    expect(await runtimeCall(page, 'rateReview', request)).toMatchObject({ ok: false });
    await expect(page.locator('#personal-notes')).toHaveValue('unsaved note');
    const after = await stored(page);
    expect(after.cards).toEqual(before.cards); expect(after.ratings).toEqual([]); expect(after.sync_outbox).toEqual(before.sync_outbox);
    expect(after.sync_state).toEqual(before.sync_state); expect(after.metadata).toEqual(before.metadata);
    expect(await runtimeCall(page, 'rateReview', request)).toMatchObject({ ok: true, result: { revision: 1, card: { phase: 'review' } } });
    await expect(page.locator('#personal-notes')).toHaveValue('unsaved note');
  });
}

test('two tabs accept one rating and reject the competing revision without losing drafts', async ({ page, context }) => {
  await start(page); await create(page, 'école'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('recognition');
  const other = await context.newPage(); await start(other);
  await other.locator('.vocabulary-list button').filter({ hasText: 'école' }).click();
  await page.locator('#personal-notes').fill('first draft'); await other.locator('#personal-notes').fill('second draft');
  const results = await Promise.all([runtimeCall(page, 'rateReview', { operation: 'first-rating', card_id: 1, expected_revision: 0, rating: 'easy', timezone: 'UTC' }),
    runtimeCall(other, 'rateReview', { operation: 'second-rating', card_id: 1, expected_revision: 0, rating: 'good', timezone: 'UTC' })]);
  expect(results.filter((result) => result.ok)).toHaveLength(1);
  expect(results.find((result) => !result.ok)).toMatchObject({ code: 'conflict' });
  await expect(page.locator('#personal-notes')).toHaveValue('first draft'); await expect(other.locator('#personal-notes')).toHaveValue('second draft');
  expect(await runtimeCall(page, 'reviewProgress', 1)).toMatchObject({ ok: true, result: { revision: 1 } });
  expect(await runtimeCall(other, 'reviewProgress', 1)).toMatchObject({ ok: true, result: { revision: 1 } });
  const rows = await stored(page); expect(rows.ratings).toHaveLength(1); expect(rows.sync_outbox).toHaveLength(4);
});

test('an external progress revision invalidates a persisted undo without restoring stale state', async ({ page }) => {
  await start(page); await create(page, 'école'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click(); await expect(page.getByTestId('web-cards')).toContainText('recognition');
  expect(await runtimeCall(page, 'rateReview', { operation: 'rating', card_id: 1, expected_revision: 0, rating: 'easy', timezone: 'UTC' })).toMatchObject({ ok: true });
  await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => { const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error); });
    await new Promise<void>((resolve, reject) => { const tx = db.transaction('cards', 'readwrite', { durability: 'strict' });
      tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error); const card = tx.objectStore('cards').get(1);
      card.onsuccess = () => tx.objectStore('cards').put({ ...card.result, revision: 2 }); }); db.close();
  });
  await page.reload(); expect(await runtimeCall(page, 'undoTarget')).toMatchObject({ ok: true, result: null });
  expect(await runtimeCall(page, 'undoReview', 'undo', 'rating')).toMatchObject({ ok: false, detail: expect.stringContaining('no longer available') });
  expect(await runtimeCall(page, 'reviewProgress', 1)).toMatchObject({ ok: true, result: { revision: 2, card: { phase: 'review' } } });
});

test('conflict locks use the current generation and resolving a lock preserves consumed quota', async ({ page }) => {
  await start(page); await create(page, 'école'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click(); await expect(page.getByTestId('web-cards')).toContainText('recognition');
  expect(await runtimeCall(page, 'reviewSettings', { retention_percent: 80, new_limit: 1, review_limit: 1, new_cards_ignore_review_limit: false })).toMatchObject({ ok: true });
  expect(await runtimeCall(page, 'rateReview', { operation: 'rated', card_id: 1, expected_revision: 0, rating: 'easy', timezone: 'UTC' })).toMatchObject({ ok: true });
  async function conflict(generation: string, resolved: boolean) {
    await page.evaluate(async ({ generation, resolved }) => {
      const db = await new Promise<IDBDatabase>((resolve, reject) => { const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error); });
      await new Promise<void>((resolve, reject) => {
        const tx = db.transaction(['sync_identities', 'sync_conflicts'], 'readwrite', { durability: 'strict' });
        tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error);
        const identity = tx.objectStore('sync_identities').get('card:1'); identity.onsuccess = () => tx.objectStore('sync_conflicts').put({
          key: 'conflict', conflict: { entity: { ...identity.result.entity, generation } }, resolved_by_op: resolved ? 'resolved' : null,
        });
      }); db.close();
    }, { generation, resolved });
  }
  await conflict('2', false);
  expect(await runtimeCall(page, 'undoTarget')).toMatchObject({ ok: true, result: 'rated' });
  await conflict('1', false);
  expect(await runtimeCall(page, 'undoTarget')).toMatchObject({ ok: true, result: null });
  expect(await runtimeCall(page, 'undoReview', 'undo', 'rated')).toMatchObject({ ok: false });
  expect(await runtimeCall(page, 'reviewAvailability', 1)).toMatchObject({ ok: false, code: 'conflict' });
  await conflict('1', true); await page.reload(); await create(page, 'livre'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click(); await expect(page.getByTestId('web-cards')).toContainText('recognition');
  expect(await runtimeCall(page, 'reviewAvailability', 3)).toMatchObject({ ok: true, result: { reason: 'quota' } });
  expect((await stored(page)).ratings).toMatchObject([{ key: 'rated', active: true, undone: false }]);
});
