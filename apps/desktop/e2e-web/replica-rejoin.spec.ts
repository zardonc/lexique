import { test, expect } from '@playwright/test';
import { start, create, save, stored, failWrite, runtimeCall, grammar } from './helpers';
import { GoogleFixture, syncCall, rateRecognition } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';
import { readFile } from 'node:fs/promises';
import type { WebRuntimeAdapter } from '../src/web/runtime';
import type { Page } from '@playwright/test';
import type { LearningSnapshot } from '../src/web/snapshot';
import type { OperationRecord } from '../src/web/sync-types';

for (const provider of ['google_drive', 'onedrive'] as const) for (const choice of ['merge', 'replace'] as const) {
  test(`actual ${provider} retired Web replica protects late edits and rejoins through ${choice}`, async ({ page, browser }) => {
    test.setTimeout(120_000);
    const google = new GoogleFixture(), graph = new GraphFixture(), drive = provider === 'google_drive' ? google : graph;
    const count = () => provider === 'google_drive' ? google.published.length : graph.published.length;
    await drive.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
    await create(page, 'école'); await save(page); expect((await runtimeCall(page, 'addReview', 1)).ok).toBe(true);
    await grammar(page, 'Passé composé');
    expect((await syncCall(page, 'create')).ok).toBe(true);
    const bContext = await browser.newContext(), cContext = await browser.newContext();
    await drive.attach(bContext); await drive.attach(cContext);
    try {
      const b = await bContext.newPage(), c = await cContext.newPage();
      for (const p of [b, c]) { await start(p); await runtimeCall(p, 'syncAction', { action: 'provider', provider }); expect((await syncCall(p, 'merge')).ok).toBe(true); }
      const original = (await syncCall(c, 'status')).view!;
      await warmOffline(c);
      await cContext.setOffline(true); await create(c, 'retour'); await save(c);
      await rateOffline(c);
      const before = await stored(c);
      expect((await runtimeCall(b, 'syncAction', { action: 'retire_replica', replica_id: original.replica_id, confirmed: true })).ok).toBe(true);
      await cContext.setOffline(false); const publications = count(), snapshot = (await syncCall(c, 'snapshot')).snapshot;
      expect((await syncCall(c, 'manual')).ok).toBe(false);
      expect((await syncCall(c, 'status')).view!.state).toBe('replica_retired');
      expect(count()).toBe(publications);
      expect((await stored(c)).sync_outbox).toEqual(before.sync_outbox);
      expect((await syncCall(c, 'snapshot')).snapshot.records).toEqual(snapshot.records);
      await c.reload(); await expect(c.getByTestId('web-storage')).toBeVisible();
      expect((await syncCall(c, 'status')).view!.state).toBe('replica_retired');
      await c.clock.install(); await c.clock.fastForward(16_000);
      expect(count()).toBe(publications);
      await backupAndCancel(c, { snapshot, name: `${provider}-${choice}` });
      expect((await stored(c)).sync_outbox).toEqual(before.sync_outbox); expect(count()).toBe(publications);
      const checkpoint = [...drive.files.values()].filter((file) => file.name.endsWith('.jsonl')).at(-1)!;
      await downloadFailure(c, { provider, choice, id: checkpoint.id });
      expect((await stored(c)).sync_outbox).toEqual(before.sync_outbox);
      expect((await syncCall(c, 'status')).view!.replica_id).toBe(original.replica_id);
      drive.failPath = 'commits/'; expect((await syncCall(c, choice)).ok).toBe(false); drive.failPath = '';
      expect((await stored(c)).sync_outbox).toEqual(before.sync_outbox); expect((await syncCall(c, 'status')).view!.state).toBe('replica_retired');
      await failWrite(c, 'abort', 'sync_state');
      expect((await syncCall(c, choice)).ok).toBe(false);
      await reopenIsolated(c, { replica: original.replica_id, pending: before.sync_outbox });
      const result = await syncCall(c, choice);
      verifyRejoin(result, { choice, replica: original.replica_id, snapshot });
      expect((await stored(c)).sync_outbox).toHaveLength(0);
      expect((await stored(c, ['sync_applied_ops'])).sync_applied_ops).toHaveLength(0);
      expect((await syncCall(page, 'manual')).ok).toBe(true);
      expect((await syncCall(page, 'snapshot')).snapshot.records.map((r) => r.headword).sort()).toEqual(result.snapshot.records.map((r) => r.headword).sort());
    } finally { await bContext.close(); await cContext.close(); }
  });
}

async function reopenIsolated(page: Page, { replica, pending }: { replica: string; pending: unknown[] }) {
  await page.reload(); await expect(page.getByTestId('web-storage')).toBeVisible();
  const status = (await syncCall(page, 'status')).view!;
  expect(status.state).toBe('replica_retired'); expect(status.replica_id).toBe(replica);
  expect((await stored(page)).sync_outbox).toEqual(pending);
}
function verifyRejoin(result: Awaited<ReturnType<typeof syncCall>>, { choice, replica, snapshot }: { choice: string; replica: string; snapshot: LearningSnapshot }) {
  expect(result.ok, result.error).toBe(true);
  expect(result.view!.replica_id).not.toBe(replica); expect(result.view!.epoch).toBe(2);
  expect(result.snapshot.records.map((r) => r.headword).sort()).toEqual(choice === 'merge' ? ['retour', 'école'] : ['école']);
  expect(result.snapshot.grammar_records.map((r) => r.title)).toEqual(['Passé composé']);
  if (choice === 'merge') { expect(result.snapshot.ratings).toEqual(snapshot.ratings); expect(result.snapshot.progress).toEqual(snapshot.progress); expect(result.snapshot.cards).toEqual(snapshot.cards); }
}
async function downloadFailure(page: Page, { provider, choice, id }: { provider: string; choice: 'merge' | 'replace'; id: string }) {
  const path = provider === 'google_drive' ? `**/files/${id}?alt=media` : `https://download.files.1drv.com/bytes/${id}`;
  let downloads = 0;
  await page.route(path, (route) => { downloads++; return route.fulfill({ status: 503, headers: { 'Access-Control-Allow-Origin': '*' }, body: 'Checkpoint download unavailable' }); });
  expect((await syncCall(page, choice)).ok).toBe(false); await page.unroute(path); expect(downloads).toBeGreaterThan(0);
}
async function backupAndCancel(page: Page, { snapshot, name }: { snapshot: LearningSnapshot; name: string }) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Keep local data and merge with cloud', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Reconfigure this replica' });
  await expect(dialog).toContainText('Pending operations');
  await page.evaluate(() => { const previous = URL.createObjectURL; URL.createObjectURL = () => { URL.createObjectURL = previous; throw new Error('Injected backup download failure'); }; });
  await dialog.getByRole('button', { name: 'Download backup and continue', exact: true }).click();
  await expect(dialog.getByRole('alert')).toContainText('Injected backup');
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'Download backup and continue', exact: true }).click();
  const downloaded = await download, backup = JSON.parse(await readFile((await downloaded.path())!, 'utf8')) as LearningSnapshot;
  expect(backup.records).toEqual(snapshot.records); expect(backup.cards).toEqual(snapshot.cards); expect(backup.ratings).toEqual(snapshot.ratings);
  expect(backup.grammar_records).toEqual(snapshot.grammar_records); expect(backup.sync_learning).toEqual(snapshot.sync_learning);
  await downloaded.saveAs(`../../target/issue-292/${name}-backup.json`);
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
}
async function warmOffline(page: Page) {
  await page.evaluate(async () => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {}); await host.exportSnapshot();
    (window as unknown as { offlineHost: WebRuntimeAdapter }).offlineHost = host;
  });
}
async function rateOffline(page: Page) {
  await page.evaluate(async () => {
    const host = (window as unknown as { offlineHost: WebRuntimeAdapter }).offlineHost, snapshot = await host.exportSnapshot();
    const card = snapshot.cards.find((r) => r.kind === 'recognition')!, progress = await host.adapter.reviewProgress(card.id);
    await host.adapter.rateReview({ operation: 'late-offline-rating', card_id: card.id, expected_revision: progress!.revision, rating: 'good', timezone: 'UTC' });
    await host.adapter.undoReview('late-offline-undo', 'late-offline-rating');
    const restored = await host.adapter.reviewProgress(card.id);
    await host.adapter.rateReview({ operation: 'late-offline-after-undo', card_id: card.id, expected_revision: restored!.revision, rating: 'good', timezone: 'UTC' });
    await host.close();
  });
}

for (const provider of ['google_drive', 'onedrive'] as const) test(`disconnecting a retired ${provider} Web replica clears reconfiguration isolation and allows a new dataset`, async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
  await drive.attach(page); await start(page);
  await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'école'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const bContext = await browser.newContext(), cContext = await browser.newContext();
  await drive.attach(bContext); await drive.attach(cContext);
  try {
    const b = await bContext.newPage(), c = await cContext.newPage();
    for (const p of [b, c]) {
      await start(p); await runtimeCall(p, 'syncAction', { action: 'provider', provider });
      expect((await syncCall(p, 'merge')).ok).toBe(true);
    }
    await create(c, 'publié'); await save(c);
    expect((await syncCall(c, 'manual')).ok).toBe(true);
    expect((await stored(c)).sync_outbox).toEqual([]);
    const original = (await syncCall(c, 'status')).view!;
    await cContext.setOffline(true); await create(c, 'retour'); await save(c);
    const pendingBefore = (await stored(c)).sync_outbox as OperationRecord[];
    expect(BigInt(pendingBefore[0].seq)).toBeGreaterThan(1n);
    expect((await runtimeCall(b, 'syncAction', { action: 'retire_replica', replica_id: original.replica_id, confirmed: true })).ok).toBe(true);
    await cContext.setOffline(false);
    expect((await syncCall(c, 'manual')).ok).toBe(false);
    expect((await syncCall(c, 'status')).view!.state).toBe('replica_retired');
    const disconnected = await runtimeCall(c, 'syncAction', { action: 'disconnect' });
    expect(disconnected.ok).toBe(true);
    expect((await syncCall(c, 'status')).view!.state).toBe('disconnected');
    expect((await syncCall(c, 'status')).view!.replicas).toEqual([]);
    const clearedKeys = new Set((await stored(c)).metadata.map((row) => (row as { key: string }).key));
    for (const key of ['sync_reconfiguration', 'sync_membership', 'sync_acks', 'sync_replicas', 'sync_durable_checkpoint']) {
      expect(clearedKeys.has(key)).toBe(false);
    }
    const recreated = await recreateDataset(c, drive, { pending: pendingBefore, replica: original.replica_id });
    expect(recreated.view!.state).toBe('synced');
    expect(recreated.view!.dataset_id).not.toBe(original.dataset_id);
    expect(recreated.view!.replica_id).not.toBe(original.replica_id);
    expect(recreated.view!.replicas.map((r) => r.replica_id)).toEqual([recreated.view!.replica_id]);
    expect(recreated.snapshot.records.map((r) => r.headword).sort()).toEqual(['publié', 'retour', 'école']);
    const dContext = await browser.newContext(); await drive.attach(dContext);
    try {
      const d = await dContext.newPage(); await start(d);
      await runtimeCall(d, 'syncAction', { action: 'provider', provider });
      const merged = await syncCall(d, 'merge', recreated.view!.folder_id!);
      expect(merged.ok, merged.error).toBe(true);
      expect(merged.snapshot.records).toEqual(recreated.snapshot.records);
    } finally { await dContext.close(); }
  } finally { await bContext.close(); await cContext.close(); }
});

async function recreateDataset(page: Page, drive: GoogleFixture | GraphFixture, { pending, replica }: { pending: readonly OperationRecord[]; replica: string }) {
  const ratings = (await stored(page)).ratings;
  await failWrite(page, 'abort', 'sync_state');
  expect((await syncCall(page, 'create')).ok).toBe(false);
  expect((await stored(page)).sync_outbox).toEqual(pending);
  expect((await stored(page)).ratings).toEqual(ratings);
  expect((await syncCall(page, 'status')).view!.replica_id).toBe(replica);
  drive.failPath = 'commits/';
  const interrupted = await syncCall(page, 'create'); expect(interrupted.ok).toBe(false);
  const rewritten = await stored(page), newReplica = interrupted.view!.replica_id;
  expect(newReplica).not.toBe(replica);
  expect((rewritten.sync_outbox as OperationRecord[]).slice().sort((a, b) => BigInt(a.seq) < BigInt(b.seq) ? -1 : 1)).toEqual(pending.slice().sort((a, b) => BigInt(a.seq) < BigInt(b.seq) ? -1 : 1)
    .map((op, index) => ({ ...op, protocol_version: 1, dataset_id: interrupted.view!.dataset_id, epoch: 1, replica_id: newReplica, seq: String(index + 1) })));
  expect((rewritten.sync_state[0] as { next_seq: string }).next_seq).toBe(String(pending.length + 1));
  await page.reload(); expect((await stored(page)).sync_outbox).toEqual(rewritten.sync_outbox);
  drive.failPath = '';
  const recreated = await syncCall(page, 'manual'); expect(recreated.ok, recreated.error).toBe(true);
  expect(recreated.view!.replica_id).toBe(newReplica);
  return recreated;
}

for (const provider of ['google_drive', 'onedrive'] as const) test(`new ${provider} dataset preserves pending rating and undo history after prior publication`, async ({ page, browser }) => {
  const drive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
  await drive.attach(page); await start(page);
  await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'école'); await save(page);
  expect((await runtimeCall(page, 'addReview', 1)).ok).toBe(true);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await rateRecognition(page, 'good', 'published-rating');
  expect((await syncCall(page, 'manual')).ok).toBe(true);
  expect((await runtimeCall(page, 'undoReview', 'pending-published-undo', 'published-rating')).ok).toBe(true);
  await warmOffline(page); await rateOffline(page);
  const original = (await syncCall(page, 'status')).view!;
  const before = await stored(page);
  const snapshot = (await syncCall(page, 'snapshot')).snapshot;
  const pending = before.sync_outbox as OperationRecord[];
  expect(pending.every((op) => BigInt(op.seq) > 1n)).toBe(true);
  expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
  for (const fault of ['abort', 'quota'] as const) {
    await failWrite(page, fault, 'ratings');
    expect((await syncCall(page, 'create')).ok).toBe(false);
    const retained = await stored(page);
    expect(retained.ratings).toEqual(before.ratings); expect(retained.sync_outbox).toEqual(pending);
    expect((await syncCall(page, 'status')).view!.replica_id).toBe(original.replica_id);
  }
  const recreated = await recreateDataset(page, drive, { pending, replica: original.replica_id });
  const history = recreated.snapshot.sync_learning!.history;
  for (const [index, op] of pending.slice().sort((a, b) => BigInt(a.seq) < BigInt(b.seq) ? -1 : 1).entries()) {
    const record = history.find((row) => row.record.payload.op_id === op.op_id)!.record;
    expect(record.payload).toMatchObject({ replica_id: recreated.view!.replica_id, seq: String(index + 1) });
  }
  const published = snapshot.sync_learning!.history.find((row) => row.local_operation === 'published-rating')!;
  expect(history.find((row) => row.record.payload.op_id === published.record.payload.op_id)?.record).toEqual(published.record);
  expect(recreated.snapshot.ratings).toEqual(snapshot.ratings);
  const synchronized = await syncCall(page, 'manual');
  expect(synchronized.ok, synchronized.error).toBe(true);
  const peerContext = await browser.newContext(); await drive.attach(peerContext);
  try {
    const peer = await peerContext.newPage(); await start(peer);
    await runtimeCall(peer, 'syncAction', { action: 'provider', provider });
    const recovered = await syncCall(peer, 'merge', recreated.view!.folder_id!);
    expect(recovered.ok, recovered.error).toBe(true);
    expect(recovered.snapshot.sync_learning?.history.map((row) => row.record)).toEqual(history.map((row) => row.record));
    expect(synchronized.snapshot.ratings).toEqual(snapshot.ratings);
    expect(synchronized.snapshot.progress).toEqual(snapshot.progress);
    expect(recovered.snapshot.progress.map(({ card_id, card }) => ({ card_id, card }))).toEqual(snapshot.progress.map(({ card_id, card }) => ({ card_id, card })));
    expect(recovered.snapshot.cards).toEqual(snapshot.cards);
  } finally { await peerContext.close(); }
});

for (const provider of ['google_drive', 'onedrive'] as const) test(`disconnecting an active epoch-two ${provider} Web replica resets pending publication`, async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
  await drive.attach(page); await start(page);
  await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'origine'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const peerContext = await browser.newContext(); await drive.attach(peerContext);
  try {
    const peer = await peerContext.newPage(); await start(peer);
    await runtimeCall(peer, 'syncAction', { action: 'provider', provider });
    const merged = await syncCall(peer, 'merge'); expect(merged.ok, merged.error).toBe(true);
    expect((await runtimeCall(page, 'syncAction', { action: 'retire_replica', replica_id: merged.view!.replica_id, confirmed: true })).ok).toBe(true);
    expect((await syncCall(page, 'status')).view!.epoch).toBe(2);
    await create(page, 'publié'); await save(page);
    expect((await syncCall(page, 'manual')).ok).toBe(true);
    await create(page, 'en attente'); await save(page);
    const pending = (await stored(page)).sync_outbox as { protocol_version: number; seq: string }[];
    expect(pending[0].protocol_version).toBe(2); expect(BigInt(pending[0].seq)).toBeGreaterThan(1n);
    const original = (await syncCall(page, 'status')).view!;
    expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
    const recreated = await syncCall(page, 'create'); expect(recreated.ok, recreated.error).toBe(true);
    expect(recreated.view!.epoch).toBe(1); expect(recreated.view!.replica_id).not.toBe(original.replica_id);
    expect(recreated.snapshot.records.map((row) => row.headword).sort()).toEqual(['en attente', 'origine', 'publié']);
    await create(page, 'suivant'); await save(page);
    expect(((await stored(page)).sync_outbox[0] as { seq: string }).seq).toBe(String(pending.length + 1));
    expect((await syncCall(page, 'manual')).ok).toBe(true);
  } finally { await peerContext.close(); }
});
