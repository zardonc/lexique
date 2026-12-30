import { test, expect } from '@playwright/test';
import { start, create, save, runtimeCall, openWord, failWrite, stored } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';

for (const provider of ['google_drive', 'onedrive'] as const) test(`actual Web ${provider} replicas acknowledge durable state and confirm retirement in settings`, async ({ page, browser }) => {
  test.setTimeout(120_000);
  const google = new GoogleFixture(), graph = new GraphFixture(), drive = provider === 'google_drive' ? google : graph;
  const files = () => provider === 'google_drive' ? [...google.files.values()].map((f) => ({ path: google.path(f), bytes: f.bytes }))
    : [...graph.files.values()].map((f) => ({ path: graph.path(f), bytes: f.bytes.toString('utf8') }));
  await drive.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider }); await create(page, 'bonjour'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const original = files().find((f) => f.path === 'dataset.json')!.bytes;
  const context = await browser.newContext(), activeContext = await browser.newContext(); await drive.attach(context); await drive.attach(activeContext);
  try {
    const other = await context.newPage(); await start(other); await runtimeCall(other, 'syncAction', { action: 'provider', provider });
    const joined = await syncCall(other, 'merge'); expect(joined.ok, JSON.stringify(joined)).toBe(true);
    const otherId = (await syncCall(other, 'status')).view!.replica_id;
    const active = await activeContext.newPage(); await start(active); await runtimeCall(active, 'syncAction', { action: 'provider', provider });
    expect((await syncCall(active, 'merge')).ok).toBe(true); const activeId = (await syncCall(active, 'status')).view!.replica_id;
    const synced = await syncCall(page, 'manual'); expect(synced.ok, synced.error).toBe(true);
    expect(synced.view!.replicas.some((r) => r.replica_id === otherId && r.platform === 'web' && r.active)).toBe(true);
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    const roster = page.getByRole('region', { name: 'Linked sync replicas' });
    await expect(roster).toContainText(otherId); await roster.getByRole('listitem').filter({ hasText: otherId }).getByRole('button', { name: 'Retire replica', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Confirm replica retirement' });
    await expect(dialog).toContainText('Older v1 clients require an upgrade');
    await expect(dialog.getByRole('button', { name: 'Confirm retirement', exact: true })).toBeDisabled();
    await dialog.getByRole('checkbox').check(); await dialog.getByRole('button', { name: 'Confirm retirement', exact: true }).click();
    await expect(dialog).not.toBeVisible(); await expect(roster).toContainText('Epoch: 2'); await expect(roster).toContainText('Retired');
    expect(files().find((f) => f.path === 'dataset.json')!.bytes).toBe(original);
    const followed = await syncCall(active, 'manual'); expect(followed.ok, followed.error).toBe(true); expect(followed.view!.epoch).toBe(2);
    await create(active, 'actif'); await save(active); expect((await syncCall(active, 'manual')).ok).toBe(true);
    const manifests = files().filter((f) => f.path.startsWith('commits/') && f.path.endsWith('.json')).map((f) => JSON.parse(f.bytes!));
    const activeCommit = manifests.find((m) => m.epoch === 2 && m.replica_id === activeId && m.commit_type === 'oplog_batch');
    expect(activeCommit.objects[0].start_seq).toBe('1');
    expect(activeCommit.parent_commit_ids.every((id: string) => manifests.some((m) => m.commit_id === id && m.epoch === 2))).toBe(true);
    const converged = await syncCall(page, 'manual'); expect(converged.ok, converged.error).toBe(true); expect(converged.snapshot!.records.some((r) => r.headword === 'actif')).toBe(true);
    await openWord(other, 'bonjour'); await other.locator('#personal-notes').fill('late offline learning'); await save(other);
    const failed = await syncCall(other, 'manual'); expect(failed.ok).toBe(false); expect(failed.view!.state).toBe('replica_retired');
    expect(failed.snapshot!.records[0].notes).toBe('late offline learning');
    const ackFiles = files().filter((f) => f.path.startsWith('acks/') && f.path.endsWith('.json'));
    expect(ackFiles.some((f) => { const ack = JSON.parse(f.bytes!); return ack.epoch === 2 && ack.platform === 'web'; })).toBe(true);
  } finally { await context.close(); await activeContext.close(); }
});

for (const provider of ['google_drive', 'onedrive'] as const) test(`active offline Web ${provider} replica rebases pending edits after another replica is retired`, async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
  await drive.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'shared'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  expect((await runtimeCall(page, 'addReview', 1)).ok).toBe(true); expect((await syncCall(page, 'manual')).ok).toBe(true);
  const retiredContext = await browser.newContext(), activeContext = await browser.newContext();
  await drive.attach(retiredContext); await drive.attach(activeContext);
  try {
    const retired = await retiredContext.newPage(), active = await activeContext.newPage();
    for (const peer of [retired, active]) {
      await start(peer); await runtimeCall(peer, 'syncAction', { action: 'provider', provider });
      expect((await syncCall(peer, 'merge')).ok).toBe(true);
    }
    const retiredId = (await syncCall(retired, 'status')).view!.replica_id;
    const activeId = (await syncCall(active, 'status')).view!.replica_id;
    expect((await syncCall(page, 'manual')).ok).toBe(true);
    await activeContext.setOffline(true);
    await openWord(active, 'shared'); await active.locator('#personal-notes').fill('offline retained edit'); await save(active);
    await create(active, 'offline new word'); await save(active);
    expect((await stored(active)).sync_outbox).toHaveLength(2);
    await active.getByRole('button', { name: 'Review', exact: true }).click();
    await active.getByRole('button', { name: 'Show answer', exact: true }).click();
    await active.getByRole('button', { name: 'Easy', exact: true }).click();
    await active.getByRole('button', { name: 'Undo last rating', exact: true }).click();
    await expect.poll(async () => (await stored(active)).sync_outbox.some((op: { operation: { op_type: string } }) => op.operation.op_type === 'card.undo')).toBe(true);
    const pending = (await stored(active)).sync_outbox;
    expect(pending.some((op: { operation: { op_type: string } }) => op.operation.op_type === 'card.rate')).toBe(true);
    expect(pending.some((op: { operation: { op_type: string } }) => op.operation.op_type === 'card.undo')).toBe(true);
    expect((await runtimeCall(page, 'syncAction', { action: 'retire_replica', replica_id: retiredId, confirmed: true })).ok).toBe(true);
    await activeContext.setOffline(false);
    const caught = await syncCall(active, 'manual'); expect(caught.ok, caught.error).toBe(true);
    expect(caught.view!.epoch).toBe(2); expect(caught.view!.replica_id).toBe(activeId); expect(caught.view!.pending).toBe(0);
    const remote = await syncCall(page, 'manual'); expect(remote.ok, remote.error).toBe(true);
    expect(remote.snapshot!.records.find((r) => r.headword === 'shared')!.notes).toBe('offline retained edit');
    expect(remote.snapshot!.records.some((r) => r.headword === 'offline new word')).toBe(true);
    const operations = [...drive.files.values()].filter((file) => file.name.endsWith('.jsonl')).flatMap((file) => String(file.bytes ?? '').trim().split('\n').map((line) => JSON.parse(line)))
      .filter((op: { epoch: number; op_id?: string }) => op.epoch === 2 && op.op_id);
    const appliedIds = operations.map((op: { op_id: string }) => op.op_id);
    expect(appliedIds).toEqual(expect.arrayContaining(pending.map((op: { op_id: string }) => op.op_id)));
    expect(new Set(appliedIds).size).toBe(appliedIds.length);
    expect(remote.snapshot!.sync_learning.history.map((row) => row.record)).toEqual(caught.snapshot!.sync_learning.history.map((row) => row.record));
    expect(remote.snapshot!.ratings).toHaveLength(1); expect(remote.snapshot!.ratings[0].undo_operation).toBeTruthy();
    await active.getByRole('button', { name: 'Notes', exact: true }).click();
    await create(active, 'after catchup'); await save(active); expect((await syncCall(active, 'manual')).ok).toBe(true);
    const followed = await syncCall(page, 'manual'); expect(followed.ok, followed.error).toBe(true);
    expect(followed.snapshot!.records.some((r) => r.headword === 'after catchup')).toBe(true);
  } finally { await retiredContext.close(); await activeContext.close(); }
});

for (const provider of ['google_drive', 'onedrive'] as const) test(`active Web ${provider} replica skips checkpoint-covered outbox after a lost publication response and two epochs`, async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
  await drive.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'shared'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  const peers = await Promise.all([browser.newContext(), browser.newContext(), browser.newContext()]);
  for (const context of peers) await drive.attach(context);
  try {
    const [first, second, active] = await Promise.all(peers.map((context) => context.newPage()));
    for (const peer of [first, second, active]) {
      await start(peer); await runtimeCall(peer, 'syncAction', { action: 'provider', provider });
      expect((await syncCall(peer, 'merge')).ok).toBe(true);
    }
    const firstId = (await syncCall(first, 'status')).view!.replica_id;
    const secondId = (await syncCall(second, 'status')).view!.replica_id;
    const identity = (await syncCall(active, 'status')).view!.replica_id;
    await create(active, 'covered'); await save(active);
    const covered = (await stored(active)).sync_outbox as { op_id: string }[];
    await active.evaluate((id) => {
      const original = IDBObjectStore.prototype.delete;
      IDBObjectStore.prototype.delete = function (key) {
        const request = original.call(this, key);
        if (this.name === 'sync_outbox' && key === id) {
          IDBObjectStore.prototype.delete = original;
          request.addEventListener('success', () => this.transaction.abort(), { once: true });
        }
        return request;
      };
    }, covered[0].op_id);
    expect((await syncCall(active, 'manual')).ok).toBe(false);
    expect((await stored(active)).sync_outbox).toHaveLength(covered.length);
    await create(active, 'offline pending'); await save(active);
    const pending = ((await stored(active)).sync_outbox as { op_id: string }[]).filter((op) => !covered.some((old) => old.op_id === op.op_id));
    expect((await runtimeCall(page, 'syncAction', { action: 'retire_replica', replica_id: firstId, confirmed: true })).ok).toBe(true);
    await openWord(page, 'covered'); await page.locator('#personal-notes').fill('latest cloud note'); await save(page);
    expect((await syncCall(page, 'manual')).ok).toBe(true);
    expect((await runtimeCall(page, 'syncAction', { action: 'retire_replica', replica_id: secondId, confirmed: true })).ok).toBe(true);
    const caught = await syncCall(active, 'manual'); expect(caught.ok, caught.error).toBe(true);
    expect(caught.view!.epoch).toBe(3); expect(caught.view!.replica_id).toBe(identity); expect(caught.view!.pending).toBe(0);
    const operations = [...drive.files.values()].filter((file) => file.name.endsWith('.jsonl')).flatMap((file) => String(file.bytes ?? '').trim().split('\n').map((line) => JSON.parse(line)))
      .filter((op: { epoch: number; op_id?: string }) => op.epoch === 3 && op.op_id);
    const ids = operations.map((op: { op_id: string }) => op.op_id);
    expect(ids).toEqual(expect.arrayContaining(pending.map((op) => op.op_id)));
    expect(ids.some((id: string) => covered.some((old) => old.op_id === id))).toBe(false);
    expect(caught.snapshot!.records.find((row) => row.headword === 'covered')!.notes).toBe('latest cloud note');
    expect(caught.view!.conflicts).toBe(0);
    expect((await syncCall(page, 'manual')).ok).toBe(true);
  } finally { for (const context of peers) await context.close(); }
});

for (const provider of ['google_drive', 'onedrive'] as const) test(`failed Web ${provider} membership publication retains the epoch, active member and learning`, async ({ page, browser }) => {
  const drive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
  await drive.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
  await create(page, 'retained'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try {
    const other = await context.newPage(); await start(other); await runtimeCall(other, 'syncAction', { action: 'provider', provider });
    expect((await syncCall(other, 'merge')).ok).toBe(true); const id = (await syncCall(other, 'status')).view!.replica_id;
    expect((await syncCall(page, 'manual')).ok).toBe(true); drive.failPath = 'commits/';
    const failed = await runtimeCall(page, 'syncAction', { action: 'retire_replica', replica_id: id, confirmed: true }); expect(failed.ok).toBe(false);
    const retained = await syncCall(page, 'status'); expect(retained.view!.epoch).toBe(1);
    expect(retained.view!.replicas.some((r) => r.replica_id === id && r.active)).toBe(true); expect(retained.snapshot!.records[0].headword).toBe('retained');
  } finally { await context.close(); }
});

test('aborted durable checkpoint application publishes no replica acknowledgment', async ({ page, browser }) => {
  test.setTimeout(90_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'cloud'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try {
    const other = await context.newPage(); await start(other); const id = (await syncCall(other, 'status')).view!.replica_id;
    await failWrite(other, 'abort', 'vocabulary'); const failed = await syncCall(other, 'merge'); expect(failed.ok).toBe(false);
    expect([...drive.files.values()].some((f) => drive.path(f).startsWith(`acks/${id}/`))).toBe(false);
    expect(failed.snapshot!.records).toHaveLength(0);
  } finally { await context.close(); }
});
