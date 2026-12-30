import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import type { OneDrive } from '../src/web/onedrive';
import type { LearningCore } from '../src/web/wasm';
import type { WebRuntimeAdapter } from '../src/web/runtime';
import type * as Database from '../src/web/database';
import type * as State from '../src/web/state';
import { GraphFixture } from './onedrive-fixture';
import { start, stored, runtimeCall, create, save, openWord } from './helpers';
import { syncCall } from './google-fixture';

async function put(page: Page, text: string) {
  return page.evaluate(async (text) => {
    const drivePath = '/src/web/onedrive.ts', corePath = '/src/web/wasm.ts', databasePath = '/src/web/database.ts';
    const { OneDrive: Drive } = await import(drivePath) as { OneDrive: typeof OneDrive };
    const { LearningCore: Core } = await import(corePath) as { LearningCore: typeof LearningCore };
    const { openDatabase } = await import(databasePath) as typeof Database;
    const db = await openDatabase(() => {}), core = await Core.load();
    try {
      const drive = new Drive({ db, core, changed: () => {} }, 'microsoft-personal-A');
      await drive.upload({ provider: 'onedrive', account_sub: 'microsoft-personal-A', account_email: '', remote_root_id: 'transport-root',
        dataset_id: '11111111111111111111111111111111', name: 'Transport', epoch: 1 }, 'snapshots/object.jsonl', text);
      return { ok: true };
    } catch (cause) { return { ok: false, error: String(cause) }; } finally { db.close(); }
  }, text);
}
async function fixture(page: Page) {
  const graph = new GraphFixture(); graph.put({ id: 'transport-root', name: 'Transport', parent: 'approot', folder: true, bytes: Buffer.alloc(0) });
  await graph.attach(page); await start(page); return graph;
}

test('immutable OneDrive small objects verify actual bytes after a lost response and reject different data', async ({ page }) => {
  const graph = await fixture(page); graph.loseResponse = true;
  expect((await put(page, '{"value":"original"}\n')).ok).toBe(true);
  expect((await stored(page)).sync_upload_sessions).toHaveLength(0);
  const count = graph.requests.filter((row) => row.url.endsWith('/createUploadSession')).length;
  expect((await put(page, '{"value":"original"}\n')).ok).toBe(true);
  expect(graph.requests.filter((row) => row.url.endsWith('/createUploadSession'))).toHaveLength(count);
  const changed = await put(page, '{"value":"changed"}\n'); expect(changed.ok).toBe(false); expect(changed.error).toContain('different bytes');
  expect([...graph.files.values()].find((row) => row.name === 'object.jsonl')?.bytes.toString()).toBe('{"value":"original"}\n');
});

test('completed metadata cannot acknowledge corrupt download bytes', async ({ page }) => {
  const graph = await fixture(page); graph.corruptPath = 'snapshots/object.jsonl';
  const failed = await put(page, '{"intact":true}\n'); expect(failed.ok).toBe(false); expect(failed.error).toContain('different bytes');
  expect((await stored(page)).sync_upload_sessions).toHaveLength(1);
  graph.corruptPath = ''; expect((await put(page, '{"intact":true}\n')).ok).toBe(true);
  expect((await stored(page)).sync_upload_sessions).toHaveLength(0);
});

test('resumed OneDrive uploads use bounded missing ranges and recover a 416 status', async ({ page }) => {
  test.setTimeout(90_000); const graph = await fixture(page), text = 'x'.repeat(4 * 1024 * 1024 + 327_680);
  graph.failAfterBytes = 3_276_800; expect((await put(page, text)).ok).toBe(false);
  const handles = (await stored(page)).sync_upload_sessions as { uploadUrl: string }[]; expect(handles).toHaveLength(1);
  graph.failAfterBytes = Infinity; graph.missingRanges = ['3932160-', '3276800-3932159']; graph.status416 = true;
  const completed = await put(page, text); expect(completed.ok, completed.error).toBe(true);
  expect(graph.requests.some((row) => row.url === handles[0].uploadUrl && row.range === `bytes 3276800-3932159/${text.length}`)).toBe(true);
  expect((await stored(page)).sync_upload_sessions).toHaveLength(0);
});

test('missing sessions restart and changed or misaligned resumes retain the original durable handle', async ({ page }) => {
  test.setTimeout(90_000); const graph = await fixture(page), text = 'a'.repeat(4 * 1024 * 1024 + 327_680);
  graph.failAfterBytes = 3_276_800; expect((await put(page, text)).ok).toBe(false);
  const changed = await put(page, 'b'.repeat(text.length)); expect(changed.ok).toBe(false); expect(changed.error).toContain('different bytes');
  graph.missingRanges = ['3276801-']; const invalid = await put(page, text); expect(invalid.ok).toBe(false); expect(invalid.error).toContain('aligned');
  expect((await stored(page)).sync_upload_sessions).toHaveLength(1);
  graph.missingRanges = undefined; graph.statusGone = true; graph.failAfterBytes = Infinity;
  const completed = await put(page, text); expect(completed.ok, completed.error).toBe(true);
  expect(graph.requests.filter((row) => row.method === 'POST' && row.url.endsWith('/createUploadSession'))).toHaveLength(2);
});

test('delta invalidation rescans while damaged committed objects retain local changes and pending operations', async ({ page }) => {
  test.setTimeout(90_000); const graph = new GraphFixture(); await graph.attach(page); await start(page);
  await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' }); await create(page, 'delta'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true); expect((await syncCall(page, 'manual')).ok).toBe(true);
  await openWord(page, 'delta'); await page.locator('#personal-notes').fill('local survives'); await save(page);
  const before = (await stored(page)).sync_outbox; graph.corruptPath = graph.published.find((path) => path.startsWith('oplogs/'))!;
  const damaged = await syncCall(page, 'manual'); expect(damaged.view?.state).toBe('quarantined');
  expect(damaged.snapshot!.records[0].notes).toBe('local survives'); expect((await stored(page)).sync_outbox).toEqual(before);
  graph.corruptPath = ''; graph.invalidCursor = true;
  const completed = await syncCall(page, 'manual'); expect(completed.ok, completed.error).toBe(true); expect(completed.view?.state).toBe('synced');
});

test('expired session handles restart from zero and disconnect preserves learning while clearing transfer capabilities', async ({ page }) => {
  test.setTimeout(90_000); const graph = await fixture(page), text = 'a'.repeat(4 * 1024 * 1024 + 327_680);
  graph.failAfterBytes = 3_276_800; expect((await put(page, text)).ok).toBe(false);
  await page.evaluate(async () => {
    const path = '/src/web/database.ts', { openDatabase, commitWrites } = await import(path) as typeof Database;
    const statePath = '/src/web/state.ts', { readState } = await import(statePath) as typeof State;
    const db = await openDatabase(() => {});
    try { const rows = await new Promise<Record<string, unknown>[]>((resolve) => { const request = db.transaction('sync_upload_sessions').objectStore('sync_upload_sessions').getAll(); request.onsuccess = () => resolve(request.result); });
      await commitWrites(db, (await readState(db)).local.revision, [{ store: 'sync_upload_sessions', value: { ...rows[0], expirationDateTime: '2020-01-01T00:00:00Z' } }]);
    } finally { db.close(); }
  });
  graph.failAfterBytes = Infinity; expect((await put(page, text)).ok).toBe(true);
  expect(graph.requests.filter((row) => row.method === 'POST' && row.url.endsWith('/createUploadSession'))).toHaveLength(2);
  await create(page, 'keep'); await save(page); graph.failAfterBytes = 3_276_800;
  await page.evaluate(async () => { const path = '/src/web/database.ts', { openDatabase, commitWrites } = await import(path) as typeof Database;
    const statePath = '/src/web/state.ts', { readState } = await import(statePath) as typeof State; const db = await openDatabase(() => {});
    try { await commitWrites(db, (await readState(db)).local.revision, [{ store: 'sync_upload_sessions', value: { key: 'stale-capability', uploadUrl: 'https://upload.1drv.com/session/stale' } }]); } finally { db.close(); } });
  expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
  const kept = await stored(page); expect(kept.sync_upload_sessions).toHaveLength(0); expect(kept.vocabulary).toHaveLength(1); expect(kept.sync_outbox).toHaveLength(1);
});

test('logout clears upload handles and memory tokens and prevents further OneDrive transfers', async ({ page }) => {
  test.setTimeout(90_000); const graph = await fixture(page), text = 'a'.repeat(4 * 1024 * 1024 + 327_680);
  await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' }); graph.failAfterBytes = 3_276_800;
  expect((await put(page, text)).ok).toBe(false); expect((await stored(page)).sync_upload_sessions).toHaveLength(1);
  await page.evaluate(async () => { const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {}); try { await host.finishLogout(); } finally { await host.close(); } });
  expect(graph.signedOut).toBe(true); expect((await stored(page)).sync_upload_sessions).toHaveLength(0);
  const forbidden = await put(page, text); expect(forbidden.ok).toBe(false); expect(forbidden.error).toContain('Sign in');
  expect(JSON.stringify(await stored(page))).not.toContain('short-lived-microsoft-fixture');
});
