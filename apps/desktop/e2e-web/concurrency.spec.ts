import { test, expect } from '@playwright/test';
import { start, create, save, openWord, stored } from './helpers';

test('broadcast refreshes the other tab and stale edits retain input', async ({ page, context }) => {
  await start(page); const other = await context.newPage(); await start(other);
  await create(page, 'école'); await save(page);
  await expect(other.locator('.vocabulary-list')).toContainText('école');
  await openWord(other, 'école');
  await page.locator('#personal-notes').fill('first tab'); await other.locator('#personal-notes').fill('second tab');
  await save(page); await other.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(other.getByRole('alert')).toContainText('Another editor changed this record');
  await expect(other.locator('#personal-notes')).toHaveValue('second tab');
  await expect(other.getByRole('alert')).toContainText('first tab');
  const rows = await stored(page);
  expect(rows.sync_outbox).toHaveLength(2);
  expect(rows.vocabulary).toMatchObject([{ headword: 'école', notes: 'first tab', revision: 2 }]);
});

test('simultaneous dual-card creation is idempotent across tabs', async ({ page, context }) => {
  await start(page); await create(page, 'école'); await save(page);
  const other = await context.newPage(); await start(other); await openWord(other, 'école');
  await Promise.all([page.getByRole('button', { name: 'Add to review', exact: true }).click(), other.getByRole('button', { name: 'Add to review', exact: true }).click()]);
  await expect(page.getByTestId('web-cards')).toContainText('listening'); await expect(other.getByTestId('web-cards')).toContainText('listening');
  const rows = await stored(page);
  expect(rows.cards).toHaveLength(2); expect(rows.sync_outbox).toHaveLength(3); expect(rows.sync_identities).toHaveLength(3);
  expect(rows.sync_outbox.map((row) => (row as { seq: string }).seq).sort()).toEqual(['1', '2', '3']);
});
