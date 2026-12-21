import { test, expect } from '@playwright/test';
import { start, create, save, stored, failWrite, runtimeCall, grammar } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';
import { readFile } from 'node:fs/promises';
import type { WebRuntimeAdapter } from '../src/web/runtime';
import type { Page } from '@playwright/test';
import type { LearningSnapshot } from '../src/web/snapshot';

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
