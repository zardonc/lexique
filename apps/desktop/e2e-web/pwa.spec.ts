import { expect, test } from '@playwright/test';
import { readFile, writeFile } from 'node:fs/promises';
import { GoogleFixture } from './google-fixture';
import { create, save, openWord } from './helpers';
import type { Page } from '@playwright/test';

test.skip(process.env.WEB_PRODUCTION !== '1', 'Requires the emitted production assets and actual Service Worker');
async function open(page: Page) {
  await page.goto('/'); await expect(page.getByTestId('web-storage')).toBeVisible();
  await page.getByLabel('Language', { exact: true }).selectOption('en');
  await page.evaluate(() => document.fonts.ready.then(() => {}));
  await page.evaluate(() => navigator.serviceWorker.ready);
  await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller))).toBe(true);
}
async function connect(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Create new dataset', exact: true }).click();
  await expect(page.getByTestId('web-sync-status')).toContainText('Synced');
  await page.getByRole('button', { name: 'Notes', exact: true }).click();
}

async function reminder(page: Page) {
  return page.evaluate(() => {
    const event = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(event); return event.defaultPrevented;
  });
}

test('production offline reopen retains the unload reminder for pending work', async ({ page, context }) => {
  test.setTimeout(90_000);
  await context.route('**/api/auth/providers', (route) => route.fulfill({ status: 200, contentType: 'application/json',
    body: JSON.stringify({ providers: [{ provider: 'google_drive', client_id_hint: 'goog…test.com', login_enabled: true }] }) }));
  await open(page); await create(page, 'offline reminder'); await save(page);
  await expect(page.getByTestId('web-pending')).not.toContainText(': 0');
  await expect.poll(() => reminder(page)).toBe(true);
  const pending = await page.getByTestId('web-pending').textContent();
  await context.unroute('**/api/auth/providers'); await context.setOffline(true); await page.close();
  const offline = await context.newPage();
  try {
    await open(offline);
    await expect(offline.getByTestId('web-pending')).toHaveText(pending!);
    await expect(offline.locator('.vocabulary-list')).toContainText('offline reminder');
    expect(await offline.evaluate(() => navigator.onLine)).toBe(false);
    await expect.poll(() => reminder(offline)).toBe(true);
  } finally { await context.setOffline(false); await offline.close(); }
});

test('production offline tabs refresh unload reminders after a peer commits', async ({ page, context }) => {
  await open(page); await expect(page.getByTestId('web-pending')).toContainText(': 0');
  await page.close(); await context.setOffline(true);
  const receiver = await context.newPage(), writer = await context.newPage();
  try {
    await open(receiver); await open(writer);
    for (const tab of [receiver, writer]) {
      expect(await tab.evaluate(() => navigator.onLine)).toBe(false);
      await expect(tab.getByTestId('web-pending')).toContainText(': 0');
      expect(await reminder(tab)).toBe(false);
    }
    await create(writer, 'offline peer commit'); await save(writer);
    for (const tab of [receiver, writer]) await expect(tab.getByTestId('web-pending')).toContainText(': 1');
    await expect(receiver.locator('.vocabulary-list')).toContainText('offline peer commit');
    await expect.poll(() => reminder(writer)).toBe(true);
    await expect.poll(() => reminder(receiver)).toBe(true);
  } finally { await context.setOffline(false); await receiver.close(); await writer.close(); }
});

test('production temporary tabs retain their session across reload and clear after the final close', async ({ page, context }) => {
  await open(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Use temporary public-device mode', exact: true }).click();
  await page.getByRole('dialog').getByRole('checkbox').check();
  await Promise.all([page.waitForEvent('domcontentloaded'), page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click()]);
  await expect(page.getByTestId('web-storage')).toBeVisible();
  await page.getByLabel('Language', { exact: true }).selectOption('en');
  await create(page, 'éphémère production'); await save(page);
  const pending = await page.getByTestId('web-pending').textContent();
  const other = await context.newPage(); await open(other);
  await expect(other.locator('.vocabulary-list')).toContainText('éphémère production');
  await expect(other.getByTestId('web-pending')).toHaveText(pending!);
  await page.reload(); await expect(page.getByTestId('web-storage')).toBeVisible();
  await expect(page.locator('.vocabulary-list')).toContainText('éphémère production');
  await page.close(); await other.close();
  const reopened = await context.newPage(); await open(reopened);
  await expect(reopened.locator('body')).not.toContainText('éphémère production');
  await expect(reopened.getByTestId('web-pending')).toContainText(': 0');
});

test('production BFF PWA reopens offline, rates durably and automatically retries on reconnection', async ({ page, context }) => {
  test.setTimeout(90_000); const cloud = new GoogleFixture(); await cloud.attach(context); await open(page);
  for (const word of ['école', 'maison']) { await create(page, word); await save(page); await page.getByRole('button', { name: 'Add to review', exact: true }).click(); }
  await connect(page); await context.setOffline(true); await page.close();
  const offline = await context.newPage(); await open(offline);
  await offline.getByRole('button', { name: 'Review', exact: true }).click();
  await offline.getByRole('button', { name: 'Show answer', exact: true }).click();
  await offline.getByRole('button', { name: 'Easy', exact: true }).click();
  await expect(offline.getByTestId('web-pending')).toContainText(': 1'); await offline.close();
  const reopened = await context.newPage(); await open(reopened);
  await expect(reopened.getByTestId('web-pending')).toContainText(': 1');
  await reopened.getByRole('button', { name: 'Review', exact: true }).click();
  await expect(reopened.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled();
  await context.setOffline(false); await expect(reopened.getByTestId('web-pending')).toContainText(': 0');
  expect(cloud.published.filter((path) => path.startsWith('commits/')).length).toBeGreaterThan(1);
  const urls = await reopened.evaluate(async () => (await Promise.all((await caches.keys()).map(async (key) => (await (await caches.open(key)).keys()).map((request) => request.url)))).flat());
  expect(urls.length).toBeGreaterThan(4);
  for (const value of urls) { const url = new URL(value); expect(url.origin).toBe(new URL(reopened.url()).origin); expect(url.pathname).toMatch(/\.(?:html|js|css|wasm|woff2?|ttf|otf)$/); expect(url.pathname).not.toContain('/api/'); }
});

test('obsolete static caches are reclaimed after their open documents close', async ({ page, context }) => {
  await open(page);
  await page.evaluate(async () => {
    await (await navigator.serviceWorker.getRegistration())!.unregister();
    for (const key of await caches.keys()) await caches.delete(key);
    await (await caches.open('lexique-static-obsolete')).put('/old.js', new Response('old asset'));
    await (await caches.open('unrelated-cache')).put('/unrelated.js', new Response('unrelated asset'));
  });
  await context.route('**/legacy.html', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Old Lexique document</title>' }));
  const legacy = await context.newPage(); await legacy.goto('/legacy.html');
  await page.reload(); await open(page);
  await expect.poll(() => legacy.evaluate(() => Boolean(navigator.serviceWorker.controller))).toBe(true);
  expect(await page.evaluate(() => caches.keys())).toContain('lexique-static-obsolete');
  await context.setOffline(true);
  expect(await legacy.evaluate(() => fetch('/old.js').then((response) => response.text()))).toBe('old asset');
  await context.setOffline(false); await legacy.close();
  await page.reload(); await open(page);
  await expect.poll(() => page.evaluate(() => caches.keys())).not.toContain('lexique-static-obsolete');
  expect(await page.evaluate(() => caches.keys())).toContain('unrelated-cache');
});

test('production offline logout stays isolated after reopen and clears only after retry', async ({ page, context }) => {
  const cloud = new GoogleFixture(); await cloud.attach(context); await open(page);
  await create(page, 'private offline logout'); await save(page); await connect(page);
  let fail = true;
  await context.route('**/api/auth/google_drive/logout', (route) => fail ? route.abort('internetdisconnected') : route.fulfill({ status: 204 }));
  await context.setOffline(true);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Sign out and clear this device', exact: true }).click();
  await page.getByRole('dialog').getByRole('checkbox').check();
  await page.getByRole('button', { name: 'Overwrite without backup', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Retry server sign out', exact: true })).toBeVisible();
  const requests = cloud.tokenRequests; await page.close();
  const reopened = await context.newPage(); await reopened.goto('/');
  await expect(reopened.getByTestId('web-account-gate')).toContainText('Server sign out');
  await expect(reopened.getByRole('link', { name: 'Sign in to the original account' })).toHaveCount(0);
  expect(cloud.tokenRequests).toBe(requests);
  fail = false; await context.setOffline(false);
  await Promise.all([reopened.waitForEvent('domcontentloaded'), reopened.getByRole('button', { name: 'Retry server sign out', exact: true }).click()]);
  await expect(reopened.getByTestId('web-storage')).toBeVisible();
  await expect(reopened.locator('body')).not.toContainText('private offline logout');
});

test('a real waiting worker preserves drafts in another tab and waits for pending data before update', async ({ page, context }) => {
  test.setTimeout(90_000); const cloud = new GoogleFixture(); await cloud.attachToWindow(context); await open(page);
  await create(page, 'mise à jour'); await save(page); await connect(page); await openWord(page, 'mise à jour');
  await page.locator('#personal-notes').fill('draft preserved across worker activation');
  const path = new URL('../dist-web/sw.js', import.meta.url), original = await readFile(path, 'utf8');
  const htmlPath = new URL('../dist-web/index.html', import.meta.url), originalHtml = await readFile(htmlPath, 'utf8');
  async function publish(version: number) {
    await writeFile(htmlPath, originalHtml.replace('content="lexique-static-', `content="lexique-static-update-${version}-`));
    await writeFile(path, original.replace("const CACHE = 'lexique-static-'", `const CACHE = 'lexique-static-update-${version}-'`));
  }
  try {
    const initialCaches = await page.evaluate(() => caches.keys());
    await publish(1);
    await page.evaluate(async () => { const registration = await navigator.serviceWorker.getRegistration(); await registration!.update(); });
    await expect(page.getByRole('button', { name: 'Update Lexique', exact: true })).toBeDisabled();
    const other = await context.newPage(); await open(other);
    await expect(other.locator('.vocabulary-list')).toContainText('mise à jour');
    await expect(other.getByTestId('web-pending')).toContainText(': 0');
    await expect.poll(() => other.evaluate(async () => (await navigator.serviceWorker.getRegistration())?.waiting?.state)).toBe('installed');
    await expect(other.getByRole('button', { name: 'Update Lexique', exact: true })).toBeEnabled();
    await Promise.all([other.waitForEvent('domcontentloaded', { timeout: 10_000 }), other.getByRole('button', { name: 'Update Lexique', exact: true }).click()]);
    await expect(other.getByTestId('web-storage')).toBeVisible();
    await expect(page.locator('#personal-notes')).toHaveValue('draft preserved across worker activation');
    expect(await page.evaluate(() => caches.keys())).toEqual(expect.arrayContaining(initialCaches));
    await publish(2);
    await page.evaluate(async () => { const registration = await navigator.serviceWorker.getRegistration(); await registration!.update(); });
    await expect(page.getByRole('button', { name: 'Update Lexique', exact: true })).toBeDisabled();
    cloud.failPath = 'oplogs/'; await save(page); await expect(page.getByTestId('web-pending')).toContainText(': 1');
    await expect(page.getByRole('button', { name: 'Update Lexique', exact: true })).toBeDisabled();
    cloud.failPath = ''; await page.evaluate(() => window.dispatchEvent(new Event('online')));
    await expect(page.getByTestId('web-pending')).toContainText(': 0'); await expect(page.getByRole('button', { name: 'Update Lexique', exact: true })).toBeEnabled();
    await page.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByLabel('Target retention (%)', { exact: true }).fill('85');
    await expect(page.getByRole('button', { name: 'Update Lexique', exact: true })).toBeDisabled();
    await page.getByRole('button', { name: 'Save review settings', exact: true }).click(); await expect(page.getByTestId('web-pending')).toContainText(': 1');
    await page.evaluate(() => window.dispatchEvent(new Event('online'))); await expect(page.getByRole('button', { name: 'Update Lexique', exact: true })).toBeEnabled();
    await page.getByRole('button', { name: 'Notes', exact: true }).click();
    await openWord(page, 'mise à jour');
    await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
    await expect(page.getByTestId('web-pending')).toContainText(': 0');
    await expect.poll(() => page.evaluate(async () => (await navigator.serviceWorker.getRegistration())?.waiting?.state)).toBe('installed');
    await expect(page.getByRole('button', { name: 'Update Lexique', exact: true })).toBeEnabled();
    await Promise.all([page.waitForEvent('domcontentloaded', { timeout: 10_000 }), page.getByRole('button', { name: 'Update Lexique', exact: true }).click()]);
    await expect(page.getByTestId('web-storage')).toBeVisible();
    await openWord(page, 'mise à jour'); await expect(page.locator('#personal-notes')).toHaveValue('draft preserved across worker activation'); await other.close();
    await page.reload(); await open(page);
    await expect.poll(() => page.evaluate(() => caches.keys())).toHaveLength(1);
    await openWord(page, 'mise à jour'); await expect(page.locator('#personal-notes')).toHaveValue('draft preserved across worker activation');
  } finally { await writeFile(path, original); await writeFile(htmlPath, originalHtml); }
});
