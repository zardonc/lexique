import { expect, test } from '@playwright/test';
import { start, create, save, runtimeCall, stored, failWrite } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';
import type { Page } from '@playwright/test';

async function enterTemporary(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Use temporary public-device mode', exact: true }).click();
  await page.getByRole('dialog').getByRole('checkbox').check();
  await Promise.all([page.waitForEvent('domcontentloaded'), page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click()]);
  await expect(page.getByTestId('web-storage')).toBeVisible();
  await page.getByLabel('Language', { exact: true }).selectOption('en');
}

test('direct-address temporary tabs share live records and outbox until the last session closes', async ({ page, context }) => {
  await start(page); await enterTemporary(page); await create(page, 'partagé'); await save(page);
  const before = await stored(page);
  const other = await context.newPage(); await start(other);
  expect((await runtimeCall(other, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(1);
  expect((await stored(other)).sync_outbox).toEqual(before.sync_outbox);
  await page.close(); await other.reload();
  await expect(other.locator('.vocabulary-list')).toContainText('partagé');
  await other.close(); const reopened = await context.newPage(); await start(reopened);
  expect((await runtimeCall(reopened, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
  expect((await stored(reopened)).sync_outbox).toEqual([]);
});

test('a direct-address tab retains temporary data while another tab reloads before its runtime loads', async ({ page, context }) => {
  await start(page); await enterTemporary(page); await create(page, 'rechargé'); await save(page);
  const before = await stored(page);
  let resume = () => {}, loading = () => {};
  const paused = new Promise<void>((resolve) => { resume = resolve; });
  const requested = new Promise<void>((resolve) => { loading = resolve; });
  await page.route('**/src/web/main.tsx', async (route) => { loading(); await paused; await route.continue(); });
  const other = await context.newPage();
  try {
    await page.reload({ waitUntil: 'commit' }); await requested;
    expect(await page.evaluate(() => (performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming).type)).toBe('reload');
    expect(await page.evaluate(async () => (await navigator.locks.query()).held?.some((lock) => lock.name?.startsWith('lexique-temporary-session:')))).toBe(false);
    await start(other);
    const during = await stored(other);
    expect(during.vocabulary).toEqual(before.vocabulary); expect(during.sync_outbox).toEqual(before.sync_outbox);
    const marker = (rows: typeof before) => (rows.metadata.find((row) => (row as { key: string }).key === 'lexique-temporary-session') as { value: string }).value;
    expect(marker(during)).toEqual(marker(before));
  } finally { resume(); }
  await expect(page.getByTestId('web-storage')).toBeVisible();
  expect((await stored(page)).vocabulary).toEqual(before.vocabulary);
  await page.close(); await other.close();
  const reopened = await context.newPage(); await start(reopened);
  const after = await stored(reopened);
  expect(after.vocabulary).toEqual([]); expect(after.sync_outbox).toEqual([]);
  expect(after.metadata.some((row) => (row as { key: string }).key === 'lexique-temporary-session')).toBe(false);
});

test('abnormal reopening deletes temporary records and pending work before the learning UI mounts', async ({ page, context }) => {
  await start(page); await enterTemporary(page);
  await create(page, 'éphémère'); await save(page);
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(1);
  await page.close(); const reopened = await context.newPage(); await start(reopened);
  expect((await runtimeCall(reopened, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
  await expect(reopened.getByTestId('web-pending')).toContainText(': 0');
  expect(await reopened.evaluate(() => sessionStorage.getItem('lexique-temporary-session'))).toBeNull();
});

test('snapshot restore retains temporary lifecycle without exporting it and reopening cleans the restored library', async ({ page, context }) => {
  await start(page); await enterTemporary(page); await create(page, 'restauré'); await save(page);
  const exported = await runtimeCall(page, 'exportLearningSnapshot'); expect(exported.ok, exported.detail).toBe(true);
  expect(JSON.stringify(exported.result)).not.toContain('lexique-temporary-session');
  const rows = await stored(page), revision = (rows.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number }).revision;
  const restored = await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(exported.result), revision);
  expect(restored.ok, restored.detail).toBe(true);
  await page.reload(); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByTestId('web-device')).toContainText('Temporary public-device mode is active');
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(1);
  await page.close(); const reopened = await context.newPage(); await start(reopened);
  expect((await runtimeCall(reopened, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
  expect((await stored(reopened)).sync_outbox).toEqual([]);
});

for (const kind of ['vocabulary', 'grammar'] as const) test(`account isolation hides unsaved ${kind} drafts and retains the protected library`, async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page);
  await start(page); await create(page, 'privé'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  if (kind === 'vocabulary') await page.locator('#personal-notes').fill('private vocabulary draft');
  else {
    await page.getByRole('button', { name: 'New grammar note', exact: true }).click();
    await page.locator('#grammar-title').fill('private grammar draft');
    await page.locator('#grammar-body').fill('private grammar body');
  }
  const before = await stored(page); cloud.sub = 'google-account-B';
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).ok).toBe(false);
  await expect(page.getByTestId('web-account-gate')).toBeVisible();
  await expect(page.locator('#personal-notes, #grammar-title, #grammar-body')).toHaveCount(0);
  await expect(page.locator('body')).not.toContainText(`private ${kind} draft`);
  const after = await stored(page); expect(after.vocabulary).toEqual(before.vocabulary); expect(after.sync_outbox).toEqual(before.sync_outbox);
});

test('a direct-address temporary tab with another account cannot join the protected library', async ({ page, context }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page);
  await start(page); await enterTemporary(page); await create(page, 'temporaire privé'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const before = await stored(page), other = await context.newPage(), wrongAccount = new GoogleFixture();
  wrongAccount.sub = 'google-account-B'; await wrongAccount.attach(other); await other.goto('/web.html');
  await expect(other.getByTestId('web-account-gate')).toBeVisible();
  await expect(other.getByLabel('Headword', { exact: true })).toHaveCount(0);
  await expect(page.getByTestId('web-account-gate')).toBeVisible();
  const after = await stored(other); expect(after.vocabulary).toEqual(before.vocabulary); expect(after.sync_outbox).toEqual(before.sync_outbox);
  await other.close();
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

for (const provider of ['google_drive', 'onedrive'] as const) test(`failed offline ${provider} logout stays isolated after reopen until server sign out succeeds`, async ({ page, context }) => {
  const cloud = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture(); await cloud.attach(context);
  let fail = true, signedOut = false, authRequests = 0;
  context.on('request', (request) => { if (/\/api\/auth\/[^/]+\/(?:token|session)$/.test(new URL(request.url()).pathname)) authRequests++; });
  await context.route(`**/api/auth/${provider}/logout`, async (route) => {
    if (fail) await route.abort('internetdisconnected');
    else { signedOut = true; await route.fulfill({ status: 204 }); }
  });
  await start(page); await create(page, 'private logout'); await save(page);
  expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  await page.getByRole('dialog').getByRole('checkbox').check();
  await page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Retry server sign out', exact: true })).toBeVisible();
  const requests = authRequests;
  await page.close(); const reopened = await context.newPage(); await reopened.goto('/web.html');
  await expect(reopened.getByTestId('web-account-gate')).toContainText('Server sign out');
  await expect(reopened.getByRole('link', { name: 'Sign in to the original account' })).toHaveCount(0);
  expect(authRequests).toBe(requests); expect(signedOut).toBe(false);
  await reopened.getByRole('button', { name: 'Retry server sign out', exact: true }).click();
  await expect(reopened.getByTestId('web-account-gate')).toContainText('Server sign out');
  fail = false;
  await Promise.all([reopened.waitForEvent('domcontentloaded'), reopened.getByRole('button', { name: 'Retry server sign out', exact: true }).click()]);
  await expect(reopened.getByTestId('web-storage')).toBeVisible();
  expect(signedOut).toBe(true); expect((await stored(reopened)).vocabulary).toEqual([]);
  await reopened.reload(); await expect(reopened.getByTestId('web-account-gate')).toHaveCount(0);
});

test('aborted logout cleanup keeps data isolated until fresh confirmation', async ({ page }) => {
  let requests = 0;
  await page.route('**/api/auth/google_drive/logout', (route) => { requests++; return route.fulfill({ status: 204 }); });
  await start(page); await create(page, 'retained logout data'); await save(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  await page.getByRole('dialog').getByRole('checkbox').check(); await failWrite(page, 'abort', 'metadata');
  await page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click();
  await expect(page.getByTestId('web-account-gate')).toContainText('Local learning is isolated');
  expect((await stored(page)).vocabulary).toHaveLength(1);
  await page.reload(); await expect(page.getByTestId('web-account-gate')).toBeVisible();
  await page.getByRole('button', { name: 'Retry server sign out', exact: true }).click();
  await expect(page.getByTestId('web-account-gate')).toContainText('new confirmation');
  expect((await stored(page)).vocabulary).toHaveLength(1); expect(requests).toBe(0);
  await page.getByRole('button', { name: 'Protect data and clear this device', exact: true }).click();
  await page.getByRole('dialog').getByRole('checkbox').check();
  await Promise.all([page.waitForEvent('domcontentloaded'), page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click()]);
  await expect(page.getByTestId('web-storage')).toBeVisible(); expect((await stored(page)).vocabulary).toHaveLength(0);
  expect(requests).toBe(1);
});

test('a later edit in another tab cancels stale cleanup and both records remain until fresh confirmation', async ({ page, context }) => {
  await context.route('**/api/auth/google_drive/logout', (route) => route.fulfill({ status: 204 }));
  await start(page); await create(page, 'gardé'); await save(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  const other = await context.newPage(); await start(other); await create(other, 'tardif'); await save(other);
  await other.locator('#personal-notes').fill('private late draft');
  await page.getByRole('checkbox').check(); await page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText('Library changed. Cancel and prepare again.');
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(2);
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  await page.getByRole('dialog').getByRole('checkbox').check();
  await Promise.all([page.waitForEvent('domcontentloaded'), page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click()]);
  await expect(page.getByTestId('web-storage')).toBeVisible();
  await expect(other.getByTestId('web-account-gate')).toContainText('Database changed');
  await expect(other.locator('#personal-notes')).toHaveCount(0);
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toEqual([]); await other.close();
});
