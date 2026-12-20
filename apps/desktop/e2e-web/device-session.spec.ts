import { expect, test } from '@playwright/test';
import { start, create, save, runtimeCall, stored } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import type { Page } from '@playwright/test';

async function enterTemporary(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Use temporary public-device mode', exact: true }).click();
  await page.getByRole('checkbox').check();
  await page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click();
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
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText('Pending operations: 1');
  await page.getByRole('checkbox').check(); await page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click();
  await expect(page.getByTestId('web-storage')).toBeVisible();
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
  const rows = await stored(page); expect(rows.sync_upload_sessions).toEqual([]); expect(rows.sync_outbox).toEqual([]); expect(rows.sync_batches).toEqual([]);
});
