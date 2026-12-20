import { expect, test } from '@playwright/test';
import { start, create, save, runtimeCall, stored } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import type { Page } from '@playwright/test';

async function enterTemporary(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Use temporary public-device mode', exact: true }).click();
  await page.getByRole('checkbox').check();
  await Promise.all([page.waitForEvent('domcontentloaded'), page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click()]);
  await expect(page.getByTestId('web-storage')).toBeVisible();
  await page.getByLabel('Language', { exact: true }).selectOption('en');
}

test('abnormal reopening deletes temporary records and pending work before the learning UI mounts', async ({ page, context }) => {
  await start(page); await enterTemporary(page);
  await create(page, 'éphémère'); await save(page);
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(1);
  await page.close(); const reopened = await context.newPage(); await start(reopened);
  expect((await runtimeCall(reopened, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
  await expect(reopened.getByTestId('web-pending')).toContainText(': 0');
  expect(await reopened.evaluate(() => sessionStorage.getItem('lexique-temporary-session'))).toBeNull();
});

test('another tab blocking temporary deletion prevents every learning read until it closes', async ({ page, context }) => {
  await start(page); await enterTemporary(page); await create(page, 'isolé'); await save(page);
  const holder = await context.newPage(); await holder.goto('/src/web/database.ts');
  await holder.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => { const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); });
    (globalThis as unknown as { held: IDBDatabase }).held = db; db.onversionchange = () => {};
  });
  await page.close(); const reopened = await context.newPage(); await reopened.goto('/web.html');
  await expect(reopened.getByTestId('web-account-gate')).toContainText('Close other Lexique tabs');
  await expect(reopened.getByLabel('Headword', { exact: true })).toHaveCount(0);
  await holder.evaluate(() => (globalThis as unknown as { held: IDBDatabase }).held.close()); await holder.close();
  await reopened.reload(); await expect(reopened.getByTestId('web-storage')).toBeVisible();
  expect((await runtimeCall(reopened, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
});

test('protected logout clears the library, pending batches and upload session handles', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page);
  await page.route('**/api/auth/google_drive/logout', async (route) => {
    expect(route.request().method()).toBe('POST'); expect(route.request().headers()['x-lexique-csrf']).toBe('1'); await route.fulfill({ status: 204 });
  });
  await start(page); await create(page, 'privé'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  await create(page, 'pending'); await save(page); cloud.failPath = 'oplogs/';
  expect((await syncCall(page, 'manual')).ok).toBe(false);
  const before = await stored(page); expect(before.sync_batches).toHaveLength(1); expect(before.sync_upload_sessions.length).toBeGreaterThan(0);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText('Pending operations: 1');
  await page.getByRole('checkbox').check();
  await Promise.all([page.waitForEvent('domcontentloaded'), page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click()]);
  await expect(page.getByTestId('web-storage')).toBeVisible();
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
  const rows = await stored(page); expect(rows.sync_upload_sessions).toEqual([]); expect(rows.sync_outbox).toEqual([]); expect(rows.sync_batches).toEqual([]);
});

test('a later edit in another tab cancels stale cleanup and both records remain until fresh confirmation', async ({ page, context }) => {
  await context.route('**/api/auth/google_drive/logout', (route) => route.fulfill({ status: 204 }));
  await start(page); await create(page, 'gardé'); await save(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  const other = await context.newPage(); await start(other); await create(other, 'tardif'); await save(other);
  await page.getByRole('checkbox').check(); await page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText('Library changed. Cancel and prepare again.');
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(2);
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  await page.getByRole('checkbox').check();
  await Promise.all([page.waitForEvent('domcontentloaded'), page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click()]);
  await expect(page.getByTestId('web-storage')).toBeVisible();
  await expect(other.getByTestId('web-account-gate')).toContainText('Database changed');
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toEqual([]); await other.close();
});
