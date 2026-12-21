import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import type { WebContext } from '../src/web/state';
import type { Binding } from '../src/web/sync-types';
import type * as DatabaseModule from '../src/web/database';
import type * as WasmModule from '../src/web/wasm';
import type * as BatchesModule from '../src/web/sync-batches';
import type * as GoogleModule from '../src/web/google-drive';
import type * as GraphModule from '../src/web/onedrive';
import type * as MemberModule from '../src/web/sync-membership';
import type * as GcModule from '../src/web/sync-gc';
import type * as StateModule from '../src/web/state';
import type * as SnapshotModule from '../src/web/snapshot';
import type * as SyncSnapshotModule from '../src/web/sync-snapshot';
import { start, create, save, grammar, runtimeCall, failWrite, stored } from './helpers';
import { GoogleFixture, syncCall, rateRecognition } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';

async function gcCall(page: Page, action: 'checkpoint' | 'collect' | 'wire') {
  return page.evaluate(async (action) => {
    const database = '/src/web/database.ts', wasm = '/src/web/wasm.ts', batches = '/src/web/sync-batches.ts', gc = '/src/web/sync-gc.ts',
      google = '/src/web/google-drive.ts', graph = '/src/web/onedrive.ts', member = '/src/web/sync-membership.ts';
    const { openDatabase, readStores } = await import(database) as typeof DatabaseModule;
    const { LearningCore } = await import(wasm) as typeof WasmModule;
    const { metadata, checkpoint, frontier } = await import(batches) as typeof BatchesModule;
    const context: WebContext = { db: await openDatabase(() => {}), core: await LearningCore.load(), changed: () => {} };
    try {
      const binding = metadata<Binding>(await readStores(context.db, ['metadata']), 'sync_binding')!;
      if (action === 'wire') {
        const statePath = '/src/web/state.ts', snapshotPath = '/src/web/snapshot.ts', syncSnapshotPath = '/src/web/sync-snapshot.ts', vocabularyPath = '/src/web/vocabulary.ts';
        const { readState } = await import(statePath) as typeof StateModule, { exportSnapshot } = await import(snapshotPath) as typeof SnapshotModule;
        const { wireSnapshot } = await import(syncSnapshotPath) as typeof SyncSnapshotModule;
        const { canonicalJson } = await import(vocabularyPath) as { canonicalJson: (value: unknown) => string };
        const captured = await readStores(context.db, [...context.db.objectStoreNames] as DatabaseModule.StoreName[]), state = await readState(context.db, captured);
        const wire = wireSnapshot(await exportSnapshot(context, captured), state, binding).map((r) => canonicalJson(r)).sort();
        return { ok: true, report: null, wire, frontier: Object.fromEntries(Object.entries(frontier(captured)).filter(([, s]) => BigInt(s) > 0n).sort()) };
      }
      const { GoogleDrive } = await import(google) as typeof GoogleModule;
      const { OneDrive } = await import(graph) as typeof GraphModule;
      const drive = binding.provider === 'google_drive' ? new GoogleDrive(context, binding.account_sub) : new OneDrive(context, binding.account_sub);
      if (action === 'checkpoint') { await checkpoint(context, drive, binding); const { acknowledge } = await import(member) as typeof MemberModule; await acknowledge(context, drive, binding); }
      const { collect } = await import(gc) as typeof GcModule;
      return { ok: true, report: action === 'collect' ? await collect(context, drive, binding) : null, wire: null, frontier: null };
    } catch (cause) { return { ok: false, error: String(cause), report: null, wire: null, frontier: null }; }
    finally { context.db.close(); }
  }, action);
}

async function retainedHistory(page: Page) {
  expect((await runtimeCall(page, 'addReview', 1)).ok).toBe(true);
  await rateRecognition(page, 'good', 'gc-rating');
  expect((await runtimeCall(page, 'undoReview', 'gc-undo', 'gc-rating')).ok).toBe(true);
  await rateRecognition(page, 'good', 'gc-after-undo');
  await grammar(page, 'Le passé composé'); await grammar(page, 'Temporary grammar');
  const deleted = (await syncCall(page, 'snapshot')).snapshot!.grammar_records.find((r) => r.title === 'Temporary grammar')!;
  expect((await runtimeCall(page, 'rateReview', { operation: 'gc-deleted-rating', card_id: deleted.card!.id,
    expected_revision: 0, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
  expect((await runtimeCall(page, 'deleteGrammar', deleted.id, deleted.revision)).ok).toBe(true);
  expect((await syncCall(page, 'manual')).ok).toBe(true);
}

for (const provider of ['google_drive', 'onedrive'] as const) test(`actual ${provider} GC preserves IndexedDB learning and recovers through the previous checkpoint`, async ({ page, browser }) => {
  test.setTimeout(180_000);
  const google = new GoogleFixture(), graph = new GraphFixture(), drive = provider === 'google_drive' ? google : graph;
  const files = () => provider === 'google_drive' ? [...google.files.values()].filter((f) => !f.trashed).map((f) => ({ path: google.path(f), text: f.bytes ?? '' }))
    : [...graph.files.values()].filter((f) => !f.deleted).map((f) => ({ path: graph.path(f), text: f.bytes.toString('utf8') }));
  await drive.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'premier'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  for (const word of ['deuxième', 'troisième', 'quatrième']) {
    await create(page, word); await save(page); const synced = await syncCall(page, 'manual'); expect(synced.ok, synced.error).toBe(true);
    if (word === 'quatrième') await retainedHistory(page);
    const result = await gcCall(page, 'checkpoint'); expect(result.ok, result.error).toBe(true);
  }
  const before = (await syncCall(page, 'snapshot')).snapshot!;
  const expected = await gcCall(page, 'wire'); expect(expected.ok, expected.error).toBe(true);
  expect(before.ratings).toHaveLength(2);
  expect(before.sync_learning!.history.filter((r) => r.record.record_type === 'rating')).toHaveLength(3);
  expect(before.sync_learning!.retained_usage.length).toBeGreaterThan(0);
  const collected = await gcCall(page, 'collect'); expect(collected.ok, collected.error).toBe(true);
  expect(collected.report!.deleted).toBeGreaterThan(0);
  expect((await syncCall(page, 'snapshot')).snapshot!.records).toEqual(before.records);
  const proof = files().map((f) => { try { return JSON.parse(f.text) as { cleanup_frontier?: unknown; latest?: { objects: { path: string }[] } }; } catch { return null; } }).find((m) => m?.cleanup_frontier)!;
  drive.corruptPath = proof.latest!.objects[0].path;
  const newcomerContext = await browser.newContext(); await drive.attach(newcomerContext);
  try {
    const newcomer = await newcomerContext.newPage(); await start(newcomer); await runtimeCall(newcomer, 'syncAction', { action: 'provider', provider });
    const recovered = await syncCall(newcomer, 'merge'); expect(recovered.ok, recovered.error).toBe(true);
    expect(recovered.snapshot!.records.map((r) => r.headword).sort()).toEqual(['deuxième', 'premier', 'quatrième', 'troisième']);
    expect(recovered.snapshot!.sync_learning!.identities).toEqual(before.sync_learning!.identities);
    expect(recovered.snapshot!.sync_learning!.history.map((h) => h.record)).toEqual(before.sync_learning!.history.map((h) => h.record));
    expect(recovered.snapshot!.sync_learning!.conflicts).toEqual(before.sync_learning!.conflicts);
    expect(recovered.snapshot!.sync_learning!.aliases).toEqual(before.sync_learning!.aliases);
    expect(recovered.snapshot!.sync_learning!.tombstones).toEqual(before.sync_learning!.tombstones);
    expect(recovered.snapshot!.sync_learning!.retained_usage).toEqual(before.sync_learning!.retained_usage);
    expect(recovered.snapshot!.cards).toEqual(before.cards);
    // Local concurrency revisions and receipt names are device-specific. The complete
    // public sync snapshot compares every durable record and original history identity.
    const actual = await gcCall(newcomer, 'wire'); expect(actual.ok, actual.error).toBe(true);
    expect(actual.wire).toEqual(expected.wire); expect(actual.frontier).toEqual(expected.frontier);
    expect(recovered.snapshot!.ratings).toHaveLength(2);
    expect(recovered.snapshot!.preferences.review).toEqual(before.preferences.review);
  } finally { await newcomerContext.close(); }
});

async function fixture(page: Page, provider: 'google_drive' | 'onedrive') {
  const drive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
  await drive.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'first'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  for (const word of ['second', 'third', 'fourth']) {
    await create(page, word); await save(page); const synced = await syncCall(page, 'manual'); expect(synced.ok, synced.error).toBe(true);
    const result = await gcCall(page, 'checkpoint'); expect(result.ok, result.error).toBe(true);
  }
  return drive;
}
async function pending(page: Page) {
  return (await stored(page)).metadata.find((r) => (r as { key: string }).key.startsWith('sync_gc_plan:')) as { value: GcModule.GcPlan } | undefined;
}
function activeFiles(drive: GoogleFixture | GraphFixture) {
  return drive instanceof GoogleFixture ? [...drive.files.values()].filter((f) => !f.trashed).map((f) => ({ path: drive.path(f), text: f.bytes ?? '' })) :
    [...drive.files.values()].filter((f) => !f.deleted).map((f) => ({ path: drive.path(f), text: f.bytes.toString('utf8') }));
}
function hide(drive: GoogleFixture | GraphFixture, path: string) {
  if (drive instanceof GoogleFixture) {
    const row = [...drive.files.values()].find((f) => !f.trashed && drive.path(f) === path)!; row.trashed = true;
    return () => { row.trashed = false; };
  }
  const row = [...drive.files.values()].find((f) => !f.deleted && drive.path(f) === path)!; row.deleted = true;
  return () => { row.deleted = false; };
}
for (const provider of ['google_drive', 'onedrive'] as const) {
  test(`actual ${provider} deletion failure, lost response and IndexedDB abort retain restartable work`, async ({ page }) => {
    test.setTimeout(180_000);
    const drive = await fixture(page, provider), before = (await syncCall(page, 'snapshot')).snapshot!;
    drive.failDeletePath = 'acks/';
    expect((await gcCall(page, 'collect')).ok).toBe(false); expect(await pending(page)).toBeTruthy();
    expect((await syncCall(page, 'snapshot')).snapshot!.records).toEqual(before.records);
    drive.failDeletePath = ''; drive.loseDeleteResponsePath = 'acks/';
    expect((await gcCall(page, 'collect')).ok).toBe(false); expect(await pending(page)).toBeTruthy();
    const removed = drive.deleted.at(-1)!; expect(activeFiles(drive).some((f) => f.path === removed)).toBe(false);
    // Reopen the same actual IndexedDB/WASM storage seam without a competing
    // automatic sync cycle consuming this test's one-shot transaction fault.
    await page.route('**/gc-restart', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html><html><head><title>GC storage restart</title></head><body></body></html>' }));
    await page.goto('/gc-restart'); await page.reload();
    drive.afterDelete = () => failWrite(page, 'abort', 'metadata');
    const aborted = await gcCall(page, 'collect'); expect(aborted.ok, aborted.error).toBe(false); expect(await pending(page)).toBeTruthy();
    await page.reload();
    const resumed = await gcCall(page, 'collect'); expect(resumed.ok, resumed.error).toBe(true); expect(resumed.report!.remaining).toBe(0);
    expect(await pending(page)).toBeUndefined();
    expect((await syncCall(page, 'snapshot')).snapshot!.records).toEqual(before.records);
  });
  test(`actual ${provider} missing proof and acknowledgment preserve data, and a safe new checkpoint replans`, async ({ page }) => {
    test.setTimeout(180_000);
    const drive = await fixture(page, provider); drive.failDeletePath = 'acks/'; expect((await gcCall(page, 'collect')).ok).toBe(false); drive.failDeletePath = '';
    const plan = (await pending(page))!.value;
    for (const path of [`commits/${plan.replacement.commit_id}.json`, `acks/${plan.replacement.acknowledgments[0].replica_id}/${plan.replacement.acknowledgments[0].checkpoint_id}-${plan.replacement.acknowledgments[0].ack_id}.json`]) {
      const restore = hide(drive, path), before = activeFiles(drive);
      const result = await gcCall(page, 'collect'); expect(result.ok && result.report?.paused === null).toBe(false);
      expect(activeFiles(drive)).toEqual(before); expect(await pending(page)).toBeTruthy(); restore();
    }
    drive.failDeletePath = 'acks/'; expect((await gcCall(page, 'collect')).ok).toBe(false); drive.failDeletePath = '';
    await create(page, 'after interrupted cleanup'); await save(page);
    const unpublished = await stored(page), before = activeFiles(drive);
    const paused = await gcCall(page, 'collect'); expect(paused.report?.paused).toBeTruthy();
    expect(activeFiles(drive)).toEqual(before); expect((await stored(page)).sync_outbox).toEqual(unpublished.sync_outbox);
    // Checkpoint publication includes the captured outbox through the existing sync API.
    const checkpoint = await gcCall(page, 'checkpoint'); expect(checkpoint.ok, checkpoint.error).toBe(true);
    expect((await stored(page)).sync_outbox).toHaveLength(0);
    const changed = await gcCall(page, 'collect'); expect(changed.ok, changed.error).toBe(true); expect(changed.report!.paused).toBeTruthy();
    const resumed = await gcCall(page, 'collect'); expect(resumed.ok, resumed.error).toBe(true); expect(resumed.report!.remaining).toBe(0); expect(resumed.report!.paused).toBeNull();
    expect((await syncCall(page, 'snapshot')).snapshot!.records.some((r) => r.headword === 'after interrupted cleanup')).toBe(true);
  });
  test(`actual ${provider} a new unresolved content branch pauses cleanup`, async ({ page, browser }) => {
    test.setTimeout(180_000);
    const drive = await fixture(page, provider); drive.failDeletePath = 'acks/'; expect((await gcCall(page, 'collect')).ok).toBe(false); drive.failDeletePath = '';
    const otherContext = await browser.newContext(); await drive.attach(otherContext);
    try {
      const other = await otherContext.newPage(); await start(other); await runtimeCall(other, 'syncAction', { action: 'provider', provider });
      await create(other, 'first'); await other.locator('#personal-notes').fill('unresolved branch'); await save(other);
      const merged = await syncCall(other, 'merge'); expect(merged.ok, merged.error).toBe(true);
      expect(merged.snapshot!.sync_learning!.conflicts.length).toBeGreaterThan(0);
      drive.failDeletePath = 'acks/'; expect((await syncCall(other, 'manual')).ok).toBe(true); expect((await syncCall(page, 'manual')).ok).toBe(true); drive.failDeletePath = '';
      const snapshot = (await syncCall(page, 'snapshot')).snapshot!, before = activeFiles(drive);
      expect(snapshot.sync_learning!.conflicts.length).toBeGreaterThan(0);
      const result = await gcCall(page, 'collect'); expect(result.report?.paused).toBeTruthy(); expect(activeFiles(drive)).toEqual(before);
      expect((await syncCall(page, 'snapshot')).snapshot!.sync_learning).toEqual(snapshot.sync_learning);
    } finally { await otherContext.close(); }
  });
}
