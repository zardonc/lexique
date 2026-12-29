import { expect, test } from '@playwright/test';
import { GoogleFixture, syncCall } from './google-fixture';
import { start, create, save, runtimeCall, grammar, stored } from './helpers';
import type { AutomaticSync as SyncScheduler } from '../src/web/automatic-sync';
import type { WebRuntimeAdapter } from '../src/web/runtime';
import type { Route } from '@playwright/test';

test('connected library uploads after fifteen idle seconds and retains local saves until then', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page);
  await start(page); await create(page, 'bonjour'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await page.reload(); await expect(page.getByTestId('web-pending')).toContainText(': 0');
  await page.clock.install();
  await create(page, 'salut'); await save(page);
  await expect(page.getByTestId('web-pending')).toContainText(': 1');
  await page.clock.fastForward(14_000);
  expect((await runtimeCall(page, 'syncStatus')).result).toMatchObject({ pending: 1 });
  await page.clock.fastForward(1_000);
  await expect.poll(async () => (await runtimeCall(page, 'syncStatus')).result).toMatchObject({ pending: 0 });
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(2);
});

test('automatic synchronization recovery clears the cloud alert and preserves local learning', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page);
  await start(page); await create(page, 'bonjour'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await page.reload(); await expect(page.getByTestId('web-pending')).toContainText(': 0');
  cloud.failPath = 'commits/';
  await create(page, 'salut'); await save(page);
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  const alert = page.getByRole('alert').filter({ hasText: 'Automatic pull synchronization failed' });
  await expect(alert).toBeVisible();
  cloud.failPath = '';
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(page.getByTestId('web-pending')).toContainText(': 0');
  await expect(alert).toHaveCount(0);
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(2);
});

test('an unavailable account preserves its alert until an actual automatic pull succeeds', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page);
  await start(page); await create(page, 'bonjour'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await expect(page.getByTestId('web-pending')).toContainText(': 0');
  const online = () => page.evaluate(async () => {
    const path = '/src/web/automatic-sync.ts';
    const { AutomaticSync } = await import(path) as { AutomaticSync: typeof SyncScheduler };
    const prototype = AutomaticSync.prototype as unknown as { run(mode: 'pull' | 'upload'): Promise<void> };
    const original = prototype.run;
    let completed: Promise<void> | undefined;
    prototype.run = function (mode) { const result = original.call(this, mode); if (mode === 'pull') completed = result; return result; };
    try {
      window.dispatchEvent(new Event('online'));
      if (!completed) throw new Error('Expected online event to trigger an automatic pull');
      await completed;
    }
    finally { prototype.run = original; }
  });
  const pattern = '**/api/auth/google_drive/session';
  const unavailable = (route: Route) => route.fulfill({ status: 503, json: {} });
  await page.route(pattern, unavailable);
  const before = cloud.requests.length;
  await online();
  const alert = page.getByRole('alert').filter({ hasText: 'Account service is unavailable' });
  await expect(alert).toBeVisible();
  expect(cloud.requests).toHaveLength(before);
  await page.unroute(pattern, unavailable);
  await online();
  await expect(alert).toHaveCount(0);
  expect(cloud.requests.length).toBeGreaterThan(before);
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(1);
});

test('the tenth committed rating uploads without waiting for idle while another card remains', async ({ page }) => {
  test.setTimeout(90_000);
  const cloud = new GoogleFixture(); await cloud.attach(page); await start(page);
  for (let index = 0; index < 11; index++) {
    await create(page, `mot-${index}`); await save(page);
    expect((await runtimeCall(page, 'addReview', index + 1)).ok).toBe(true);
  }
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await page.clock.install();
  const rate = (from: number, to: number) => page.evaluate(async ({ from, to }) => {
    const path = '/src/web/runtime.ts';
    const { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {});
    try { const cards = (await host.exportSnapshot()).cards.filter((row) => row.kind === 'recognition');
      for (const card of cards.slice(from, to)) {
        const progress = await host.adapter.reviewProgress(card.id);
        await host.adapter.rateReview({ operation: `threshold-${card.id}`, card_id: card.id, expected_revision: progress!.revision, rating: 'easy', timezone: 'UTC' });
      }
    } finally { await host.close(); }
  }, { from, to });
  await rate(0, 9); await expect(page.getByTestId('web-pending')).toContainText(': 9');
  await rate(9, 10); await expect(page.getByTestId('web-pending')).toContainText(': 0');
  expect((await runtimeCall(page, 'reviewQueue')).result).toMatchObject({ summary: { admitted_count: 1 } });
});

test('completing the actual review queue flushes before the idle threshold', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page); await start(page);
  await create(page, 'école'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  expect((await syncCall(page, 'create')).ok).toBe(true); await page.clock.install();
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  await page.getByRole('button', { name: 'Easy', exact: true }).click();
  await expect(page.getByTestId('web-pending')).toContainText(': 0');
  expect((await syncCall(page, 'snapshot')).snapshot!.ratings).toHaveLength(1);
  expect(cloud.published.filter((path) => path.startsWith('commits/')).length).toBeGreaterThan(1);
});

test('foreground pulls are throttled for sixty seconds and online recovery pulls immediately', async ({ page }) => {
  const clockStart = new Date('2026-12-29T12:00:00Z');
  await page.clock.install({ time: clockStart }); await page.clock.pauseAt(clockStart);
  const cloud = new GoogleFixture(); await cloud.attach(page); await start(page);
  await create(page, 'bonjour'); await save(page);
  const connected = await syncCall(page, 'create');
  expect(connected.ok).toBe(true);
  await page.clock.runFor(1_000);
  await page.reload(); await expect(page.getByTestId('web-pending')).toContainText(': 0');
  const lastSync = async () => {
    const rows = (await stored(page)).metadata as { key: string; value: { last_sync_at?: string } }[];
    return rows.find((row) => row.key === 'sync_status')?.value.last_sync_at;
  };
  await expect.poll(lastSync).not.toBe(connected.view!.last_sync_at);
  const startupSync = await lastSync();
  const before = cloud.requests.filter((row) => row.url.includes('/changes?')).length;
  const foreground = () => page.evaluate(async () => {
    const path = '/src/web/automatic-sync.ts';
    const module = await import(path) as { AutomaticSync: typeof SyncScheduler };
    const prototype = module.AutomaticSync.prototype as unknown as { run(mode: 'pull' | 'upload'): Promise<void> };
    const original = prototype.run;
    let pulls = 0;
    prototype.run = function (mode) { if (mode === 'pull') pulls++; return original.call(this, mode); };
    Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'visible' });
    try { document.dispatchEvent(new Event('visibilitychange')); return pulls; }
    finally { prototype.run = original; }
  });
  await page.clock.runFor(59_999); expect(await foreground()).toBe(0);
  expect(cloud.requests.filter((row) => row.url.includes('/changes?'))).toHaveLength(before);
  await page.clock.runFor(1); expect(await foreground()).toBe(1);
  await expect.poll(() => cloud.requests.filter((row) => row.url.includes('/changes?')).length).toBe(before + 1);
  await expect.poll(lastSync).not.toBe(startupSync);
  const after = cloud.requests.filter((row) => row.url.includes('/changes?')).length;
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect.poll(() => cloud.requests.filter((row) => row.url.includes('/changes?')).length).toBeGreaterThan(after);
});

test('account mismatch blocks the learning UI before old records are read and preserves a backup path', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page);
  await start(page); await create(page, 'privé'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  cloud.sub = 'google-account-B'; await page.reload();
  await expect(page.getByTestId('web-account-gate')).toBeVisible();
  await expect(page.getByLabel('Headword', { exact: true })).toHaveCount(0);
  await expect(page.getByTestId('web-account-gate')).toContainText('1');
  const denied = await runtimeCall(page, 'listVocabulary', '', 'updated-desc');
  expect(denied.ok).toBe(false);
  await page.getByRole('button', { name: 'Protect data and clear this device' }).click();
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download backup and continue', exact: true }).click();
  expect((await download).suggestedFilename()).toContain('lexique-learning');
  await page.getByRole('button', { name: 'I saved the downloaded backup — continue', exact: true }).click();
  await expect(page.getByTestId('web-storage')).toBeVisible();
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toEqual([]);
});

test('failed automatic uploads retain their frozen batch across restart and retry the same commit', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page); await start(page);
  await create(page, 'bonjour'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  cloud.failPath = 'oplogs/'; await create(page, 'durable'); await save(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByTestId('web-sync-status')).toContainText('Sync unavailable', { timeout: 20_000 });
  const before = await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => { const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); });
    const batch = await new Promise<{ manifest: { commit_id: string } }>((resolve) => { const request = db.transaction('sync_batches').objectStore('sync_batches').getAll(); request.onsuccess = () => resolve(request.result[0]); });
    db.close(); return batch.manifest.commit_id;
  });
  await page.reload(); await expect(page.getByTestId('web-pending')).toContainText(': 1');
  cloud.failPath = ''; await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(page.getByTestId('web-pending')).toContainText(': 0'); expect(cloud.published).toContain(`commits/${before}.json`);
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(2);
});

test('pending local work opens the browser leave warning and cancel retains the committed record', async ({ page }) => {
  await start(page); await create(page, 'gardé'); await save(page); await expect(page.getByTestId('web-pending')).toContainText(': 1');
  const warning = page.waitForEvent('dialog');
  const reload = page.reload({ timeout: 2_000 }).catch(() => null); const dialog = await warning;
  expect(dialog.type()).toBe('beforeunload'); await dialog.dismiss(); await reload;
  await expect(page.getByTestId('web-pending')).toContainText(': 1');
  expect((await runtimeCall(page, 'listVocabulary', '', 'updated-desc')).result).toHaveLength(1);
});

test('two automatic tabs publish one batch and background flushing does not wait for idle', async ({ page, context }) => {
  const cloud = new GoogleFixture(); await cloud.attach(context); await start(page);
  await create(page, 'bonjour'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  const other = await context.newPage(); await start(other); await expect(other.getByTestId('web-pending')).toContainText(': 0');
  await page.clock.install(); await other.clock.install(); await create(page, 'ensemble'); await save(page);
  await expect(other.getByTestId('web-pending')).toContainText(': 1');
  const before = cloud.published.filter((path) => path.startsWith('commits/')).length;
  await Promise.all([page.clock.fastForward(15_000), other.clock.fastForward(15_000)]);
  await expect(page.getByTestId('web-pending')).toContainText(': 0'); await expect(other.getByTestId('web-pending')).toContainText(': 0');
  expect(cloud.published.filter((path) => path.startsWith('commits/'))).toHaveLength(before + 1);
  await create(page, 'arrière-plan'); await save(page);
  await page.evaluate(() => { Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'hidden' }); document.dispatchEvent(new Event('visibilitychange')); });
  await expect(page.getByTestId('web-pending')).toContainText(': 0'); await other.close();
});

test('an unchanged pull preserves the grammar revision accepted by a pending local edit', async ({ page }) => {
  const cloud = new GoogleFixture(); await cloud.attach(page); await start(page); await grammar(page, 'Les articles');
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const record = (await runtimeCall(page, 'getGrammar', 1)).result as { id: number; title: string; revision: number; category_ids: number[] };
  expect((await syncCall(page, 'manual')).ok).toBe(true);
  expect((await runtimeCall(page, 'saveGrammar', { id: record.id, title: record.title, body: 'local grammar survives unchanged pull',
    revision: record.revision, category_ids: record.category_ids, operation: 'grammar-noop-edit' })).result).toMatchObject({ outcome: 'updated' });
});

for (const trigger of ['tenth rating', 'queue completion', 'failed tenth rating'] as const) {
  test(`${trigger} during a pull schedules one immediate upload`, async ({ page }) => {
    await page.goto('/web.html');
    await page.clock.install();
    const uploads = await page.evaluate(async (trigger) => {
      const path = '/src/web/automatic-sync.ts';
      const { AutomaticSync } = await import(path) as { AutomaticSync: typeof SyncScheduler };
      let ratings = 0, sent = 0;
      const errors: string[] = [];
      const host = {
        pendingWork: async () => ({ pending: ratings, signature: String(ratings), ratings }),
        checkAccount: async () => true,
        sync: {
          subscribe: async () => () => {},
          refresh: async () => {
            await sync.committed();
            return { folder_id: 'connected', pending: ratings };
          },
          status: async () => ({ state: 'synced' }),
          manual: async () => {
            ratings = trigger === 'queue completion' ? 1 : 10;
            await sync.committed();
            if (trigger === 'queue completion') sync.completed();
          },
          upload: async () => {
            sent += ratings;
            if (trigger === 'failed tenth rating' && sent === 10) throw new Error('offline');
            ratings = 0;
          },
        },
      };
      const sync = new AutomaticSync(host as unknown as WebRuntimeAdapter, (message) => errors.push(message));
      try { await sync.start(); return { sent, errors }; }
      finally { sync.close(); }
    }, trigger);
    expect(uploads.sent).toBe(trigger === 'queue completion' ? 1 : 10);
    expect(uploads.errors).toHaveLength(trigger === 'failed tenth rating' ? 1 : 0);
    if (trigger === 'failed tenth rating') expect(uploads.errors[0]).toContain('offline');
  });
}
