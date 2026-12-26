import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import type * as GcModule from '../src/web/sync-gc';
import { start, create, save, runtimeCall, failWrite, stored } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';
import { gcCall, retainedHistory, activeFiles } from './gc-fixture';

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
  const proofs = files().flatMap((f) => {
    try { const proof = JSON.parse(f.text) as GcModule.GcReplacement; return proof.protocol_version === 2 && proof.cleanup_frontier ? [proof] : []; }
    catch { return []; }
  });
  const current = proofs.filter((proof) => !proofs.some((child) => child.parent_replacement_id === proof.commit_id));
  expect(current).toHaveLength(1);
  drive.corruptPath = current[0].latest.objects[0].path;
  const newcomerContext = await browser.newContext(); await drive.attach(newcomerContext);
  try {
    const newcomer = await newcomerContext.newPage(); await start(newcomer); await runtimeCall(newcomer, 'syncAction', { action: 'provider', provider });
    const recovered = await syncCall(newcomer, 'merge'); expect(recovered.ok, recovered.error).toBe(true);
    expect(recovered.snapshot!.records.map((r) => r.headword).sort()).toEqual(['deuxième', 'premier', 'quatrième', 'troisième']);
    expect(recovered.snapshot!.sync_learning!.identities).toEqual(before.sync_learning!.identities);
    expect(recovered.snapshot!.sync_learning!.history.map((h) => h.record)).toEqual(before.sync_learning!.history.map((h) => h.record));
    expect(recovered.snapshot!.sync_learning!.conflicts).toEqual(before.sync_learning!.conflicts);
    expect(recovered.snapshot!.sync_learning!.aliases).toEqual(before.sync_learning!.aliases);
    expect(recovered.snapshot!.sync_learning!.tombstones).toHaveLength(before.sync_learning!.tombstones.length);
    expect(recovered.snapshot!.sync_learning!.tombstones).toEqual(expect.arrayContaining(before.sync_learning!.tombstones));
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
