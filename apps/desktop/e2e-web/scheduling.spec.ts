import { test, expect } from '@playwright/test';
import { start, create, save, stored, runtimeCall, failWrite, grammar } from './helpers';

test('settings navigation offers save, discard and cancel with atomic failure and retry', async ({ page }) => {
  await start(page); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const original = (await runtimeCall(page, 'reviewSettings')).result as { new_limit: number };
  const before = await stored(page);
  await page.getByLabel('New cards/day', { exact: true }).fill('7');
  await page.getByRole('button', { name: 'Notes', exact: true }).click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.getByRole('dialog').getByRole('button', { name: 'Keep editing', exact: true }).click();
  await expect(page.getByLabel('New cards/day', { exact: true })).toHaveValue('7');
  expect((await stored(page)).sync_outbox).toEqual(before.sync_outbox);
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Discard changes', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Review', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByLabel('New cards/day', { exact: true })).toHaveValue(String(original.new_limit));
  expect((await stored(page)).sync_outbox).toEqual(before.sync_outbox);
  await page.getByLabel('New cards/day', { exact: true }).fill('7');
  await page.getByRole('button', { name: 'Notes', exact: true }).click();
  await failWrite(page, 'abort', 'sync_settings_clock');
  await page.getByRole('dialog').getByRole('button', { name: 'Save and leave', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText('aborted');
  await expect(page.getByLabel('New cards/day', { exact: true })).toHaveValue('7');
  const failed = await stored(page); expect(failed.sync_outbox).toEqual(before.sync_outbox);
  expect(failed.sync_settings_clock).toEqual(before.sync_settings_clock);
  expect((await runtimeCall(page, 'reviewSettings')).result).toMatchObject(original);
  await page.getByRole('dialog').getByRole('button', { name: 'Save and leave', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Notes', exact: true })).toBeVisible();
  const after = await stored(page); expect(after.sync_outbox).toHaveLength(before.sync_outbox.length + 1);
  expect(after.sync_settings_clock).toMatchObject([{ key: 'new_limit' }]);
  expect((await runtimeCall(page, 'reviewSettings')).result).toMatchObject({ new_limit: 7 });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByLabel('New cards/day', { exact: true })).toHaveValue('7');
  await page.getByLabel('Target retention (%)', { exact: true }).fill('69');
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await expect(page.getByRole('dialog').getByRole('button', { name: 'Save and leave', exact: true })).toBeDisabled();
  await page.getByRole('dialog').getByRole('button', { name: 'Keep editing', exact: true }).click();
  await expect(page.getByLabel('Target retention (%)', { exact: true })).toHaveValue('69');
  expect((await stored(page)).sync_outbox).toEqual(after.sync_outbox);
});

test('five scheduling fields commit their HLC and outbox together and failed saves retain settings input', async ({ page }) => {
  await page.route('**/api/auth/providers', (route) => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ providers: [] }) }));
  await start(page); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByLabel('Automatically add future saved words to review', { exact: true }).click();
  await expect(page.getByLabel('Automatically add future saved words to review', { exact: true })).toBeChecked();
  await page.getByLabel('New cards/day', { exact: true }).fill('1'); await page.getByLabel('Maximum reviews/day', { exact: true }).fill('2');
  await page.getByLabel('Target retention (%)', { exact: true }).fill('81'); await page.getByLabel('New cards ignore review limit', { exact: true }).check();
  await page.getByRole('button', { name: 'Save review settings', exact: true }).click();
  await expect.poll(async () => (await stored(page)).sync_settings_clock.length).toBe(5);
  const before = await stored(page);
  expect(before.sync_settings_clock.map((row) => (row as { key: string }).key).sort()).toEqual([
    'new_cards_ignore_review_limit', 'new_limit', 'retention_percent', 'review_auto_enroll', 'review_limit',
  ]);
  expect(before.sync_outbox).toHaveLength(5);
  expect(before.sync_outbox).toEqual(expect.arrayContaining([expect.objectContaining({ operation: expect.objectContaining({ op_type: 'settings.set_scheduling' }), entity: null })]));
  await failWrite(page, 'abort', 'sync_settings_clock'); await page.getByLabel('New cards/day', { exact: true }).fill('3');
  await page.getByRole('button', { name: 'Save review settings', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('aborted'); await expect(page.getByLabel('New cards/day', { exact: true })).toHaveValue('3');
  const after = await stored(page); expect(after.sync_settings_clock).toEqual(before.sync_settings_clock); expect(after.sync_outbox).toEqual(before.sync_outbox);
  expect(await runtimeCall(page, 'reviewSettings')).toMatchObject({ ok: true, result: { new_limit: 1, retention_percent: 81 } });
  await page.reload(); await page.getByRole('button', { name: 'Notes', exact: true }).click(); await create(page, 'école'); await save(page);
  await expect(page.getByTestId('web-cards')).toContainText('recognition'); await expect(page.getByTestId('web-cards')).toContainText('listening');
});

test('scope, pause and resume preserve progress while listening remains locally deferred', async ({ page }) => {
  await start(page);
  expect(await runtimeCall(page, 'reviewAutoEnroll', true)).toMatchObject({ ok: true });
  await create(page, 'école'); await save(page); await expect(page.getByTestId('web-cards')).toContainText('recognition');
  expect(await runtimeCall(page, 'reviewPause', 1)).toMatchObject({ ok: true, result: false });
  expect(await runtimeCall(page, 'reviewAvailability', 2)).toMatchObject({ ok: true, result: { reason: 'deferred', progress: { revision: 0 } } });
  expect(await runtimeCall(page, 'reviewPause', 1, true)).toMatchObject({ ok: true, result: true });
  expect(await runtimeCall(page, 'reviewQueue')).toMatchObject({ ok: true, result: { queue: { cards: [], reason: 'paused' } } });
  expect(await runtimeCall(page, 'reviewPause', 1, false)).toMatchObject({ ok: true, result: false });
  expect(await runtimeCall(page, 'createCategory', 'Selected')).toMatchObject({ ok: true, result: { id: 1 } });
  expect(await runtimeCall(page, 'bulkClassify', { record_kind: 'vocabulary', ids: [1], category_id: 1, action: 'add' })).toMatchObject({ ok: true });
  await create(page, 'livre'); await save(page);
  expect(await runtimeCall(page, 'reviewScope', { kind: 'vocabulary', category_ids: [1], include_uncategorized: false })).toMatchObject({ ok: true });
  expect(await runtimeCall(page, 'reviewQueue')).toMatchObject({ ok: true, result: { queue: { cards: [{ id: 1, kind: 'recognition' }] } } });
  await page.locator('#personal-notes').fill('keep draft');
  expect(await runtimeCall(page, 'deleteCategory', 1)).toMatchObject({ ok: true });
  expect(await runtimeCall(page, 'reviewQueue')).toMatchObject({ ok: true, result: { queue: { cards: [], reason: 'needs_selection' } } });
  await expect(page.locator('#personal-notes')).toHaveValue('keep draft');
  expect(await runtimeCall(page, 'reviewProgress', 1)).toMatchObject({ ok: true, result: { revision: 0, card: { phase: 'new' } } });
});

test('grammar deletion retains consumed quota and invalidates undo and saved-operation replay after refresh', async ({ page }) => {
  await start(page); await grammar(page, 'Articles');
  expect(await runtimeCall(page, 'reviewSettings', { retention_percent: 80, new_limit: 1, review_limit: 1, new_cards_ignore_review_limit: false })).toMatchObject({ ok: true });
  const rows = await stored(page), prior = (rows.metadata as { key: string; request?: unknown }[]).find((row) => row.key.startsWith('grammar-save:'))!.request;
  expect(await runtimeCall(page, 'rateReview', { operation: 'grammar-rating', card_id: 1, expected_revision: 0, rating: 'easy', timezone: 'UTC' })).toMatchObject({ ok: true });
  expect(await runtimeCall(page, 'undoTarget')).toMatchObject({ ok: true, result: 'grammar-rating' });
  expect(await runtimeCall(page, 'deleteGrammar', 1, 2)).toMatchObject({ ok: true });
  await page.reload(); await create(page, 'livre'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click(); await expect(page.getByTestId('web-cards')).toContainText('recognition');
  expect(await runtimeCall(page, 'reviewQueue')).toMatchObject({ ok: true, result: { queue: { cards: [], reason: 'quota' } } });
  expect(await runtimeCall(page, 'undoReview', 'undo-deleted', 'grammar-rating')).toMatchObject({ ok: false, detail: expect.stringContaining('no longer available') });
  expect(await runtimeCall(page, 'saveGrammar', prior)).toMatchObject({ ok: false, detail: expect.stringContaining('deleted grammar') });
  const after = await stored(page); expect(after.retained_usage).toMatchObject([{ new_cards: 1, review_cards: 0 }]);
  expect(after.sync_outbox).toEqual(expect.arrayContaining([expect.objectContaining({ operation: { op_type: 'grammar.delete', payload: expect.objectContaining({ retained_review_usage: [expect.objectContaining({ new_cards: '1' })] }) } })]));
});
