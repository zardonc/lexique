import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { start, create, save, runtimeCall, stored, failWrite } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';
import { activeFiles } from './gc-fixture';

async function loseConfirmation(page: Page) {
  await page.evaluate(() => {
    const original = IDBObjectStore.prototype.delete;
    IDBObjectStore.prototype.delete = function (key) {
      const request = original.call(this, key);
      if (this.name === 'sync_outbox') {
        IDBObjectStore.prototype.delete = original;
        request.addEventListener('success', () => this.transaction.abort(), { once: true });
      }
      return request;
    };
  });
}
async function alterPendingContent(page: Page, opId: string) {
  await page.evaluate(async (opId) => {
    const db = await new Promise<IDBDatabase>((resolve) => { const request = indexedDB.open('lexique_learning_v1'); request.onsuccess = () => resolve(request.result); });
    try {
      await new Promise<void>((resolve, reject) => {
        const tx = db.transaction('sync_outbox', 'readwrite', { durability: 'strict' }); tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error);
        const store = tx.objectStore('sync_outbox'), request = store.get(opId);
        request.onsuccess = () => { const op = request.result; store.put({ ...op, operation: { ...op.operation, payload: { ...op.operation.payload, notes: 'Changed pending content' } } }); };
      });
    } finally { db.close(); }
  }, opId);
}

for (const provider of ['google_drive', 'onedrive'] as const) {
  test(`${provider} confirms a returned operation retained only in the previous epoch checkpoint`, async ({ page, browser }) => {
    test.setTimeout(120_000);
    const first = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    const second = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    const peers = await Promise.all([browser.newContext(), browser.newContext()]);
    try {
      await first.attach(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
      await create(page, 'first library'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
      const originalReplica = (await syncCall(page, 'status')).view!.replica_id;
      const owner = await peers[0].newPage(); await first.attach(owner); await start(owner);
      await runtimeCall(owner, 'syncAction', { action: 'provider', provider }); expect((await syncCall(owner, 'merge')).ok).toBe(true);
      const other = await peers[1].newPage(); await second.attach(other); await start(other);
      await runtimeCall(other, 'syncAction', { action: 'provider', provider });
      await create(other, 'second library'); await save(other); expect((await syncCall(other, 'create')).ok).toBe(true);
      await create(page, 'unconfirmed edit'); await save(page);
      const pending = (await stored(page)).sync_outbox;
      const opId = (pending[0] as { readonly op_id: string }).op_id;
      await loseConfirmation(page); expect((await syncCall(page, 'manual')).ok).toBe(false);
      expect((await stored(page)).sync_outbox).toEqual(pending);
      await create(page, 'never published edit'); await save(page);
      const neverPublished = ((await stored(page)).sync_outbox as { readonly op_id: string }[])
        .filter((op) => !(pending as { readonly op_id: string }[]).some((old) => old.op_id === op.op_id));
      expect(neverPublished.length).toBeGreaterThan(0);
      expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
      second.failPath = 'oplogs/'; await second.attach(page); expect((await syncCall(page, 'merge')).ok).toBe(false);
      const retained = await stored(page);
      const origins = retained.metadata.filter((row) => (row as { readonly key: string }).key === 'sync_pending_origins');
      expect(origins).toHaveLength(1);
      await start(page);
      const reopened = await stored(page);
      expect(reopened.sync_outbox).toEqual(retained.sync_outbox);
      expect(reopened.metadata.filter((row) => (row as { readonly key: string }).key === 'sync_pending_origins')).toEqual(origins);
      expect((await runtimeCall(owner, 'syncAction', { action: 'retire_replica', replica_id: originalReplica, confirmed: true })).ok).toBe(true);
      expect((await syncCall(owner, 'status')).view!.epoch).toBe(2);
      expect(activeFiles(first).some((file) => file.path.startsWith('snapshots/') && file.text.includes(opId))).toBe(true);
      expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true); await first.attach(page);
      await failWrite(page, 'abort', 'sync_state'); expect((await syncCall(page, 'merge')).ok).toBe(false);
      const aborted = await stored(page);
      expect(aborted.sync_outbox).toEqual(retained.sync_outbox);
      expect(aborted.metadata.filter((row) => (row as { readonly key: string }).key === 'sync_pending_origins')).toEqual(origins);
      const returned = await syncCall(page, 'merge'); expect(returned.ok, returned.error).toBe(true);
      expect(returned.view!.epoch).toBe(2); expect(returned.view!.pending).toBe(0);
      const operations = activeFiles(first).filter((file) => file.path.startsWith('oplogs/') && file.path.endsWith('.jsonl')).flatMap((file) => file.text.trim().split('\n').map((line) => JSON.parse(line) as { readonly op_id: string }));
      expect(operations.filter((op) => op.op_id === opId)).toHaveLength(1);
      for (const op of neverPublished) expect(operations.filter((published) => published.op_id === op.op_id)).toHaveLength(1);
      expect((await stored(page)).metadata).toContainEqual({ key: 'sync_pending_origins', value: [] });
      expect(returned.snapshot!.records.map((row) => row.headword).sort()).toEqual(['first library', 'never published edit', 'second library', 'unconfirmed edit']);
      const converged = await syncCall(owner, 'manual'); expect(converged.ok, converged.error).toBe(true);
    } finally { for (const peer of peers) await peer.close(); }
  });

  for (const altered of [false, true]) test(`${provider} returns to a dataset after lost local confirmation and a failed switch upload (${altered ? 'rejects changed content' : 'preserves pending edits'})`, async ({ page, browser }) => {
    test.setTimeout(60_000);
    const first = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    const second = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    const peer = await browser.newContext();
    try {
      await first.attach(page); await start(page);
      await runtimeCall(page, 'syncAction', { action: 'provider', provider });
      await create(page, 'first library'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
      const owner = await peer.newPage(); await second.attach(owner); await start(owner);
      await runtimeCall(owner, 'syncAction', { action: 'provider', provider });
      await create(owner, 'second library'); await save(owner); expect((await syncCall(owner, 'create')).ok).toBe(true);
      await create(page, 'unconfirmed edit'); await save(page);
      const original = (await stored(page)).sync_outbox;
      const opId = (original[0] as { readonly op_id: string }).op_id;
      await loseConfirmation(page);
      const unconfirmed = await syncCall(page, 'manual'); expect(unconfirmed.ok).toBe(false);
      expect([...first.files.values()].some((file) => file.bytes?.toString().includes(opId))).toBe(true);
      expect((await stored(page)).sync_outbox).toEqual(original);
      await create(page, 'never published'); await save(page);
      expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
      second.failPath = 'oplogs/'; await second.attach(page);
      const switched = await syncCall(page, 'merge'); expect(switched.ok).toBe(false);
      expect((await stored(page)).sync_outbox).toHaveLength(2);
      expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
      await first.attach(page);
      if (altered) await alterPendingContent(page, opId);
      const pending = (await stored(page)).sync_outbox, returned = await syncCall(page, 'merge');
      if (altered) {
        expect(returned.ok).toBe(false); expect(returned.error).toContain('Operation identity collision');
        expect((await stored(page)).sync_outbox).toEqual(pending); return;
      }
      expect(returned.ok, returned.error).toBe(true);
      expect(returned.view!.pending).toBe(0);
      expect(returned.snapshot!.records.map((row) => row.headword).sort()).toEqual(['first library', 'never published', 'second library', 'unconfirmed edit']);
      const repeated = await syncCall(page, 'manual'); expect(repeated.ok, repeated.error).toBe(true);
      expect(repeated.view!.pending).toBe(0);
    } finally { await peer.close(); }
  });

  test(`${provider} merges back into a previously used dataset and publishes fresh operations`, async ({ page, browser }) => {
    test.setTimeout(120_000);
    const first = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    const second = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    const peer = await browser.newContext();
    try {
      await first.attach(page); await start(page);
      await runtimeCall(page, 'syncAction', { action: 'provider', provider });
      await create(page, 'first library'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
      const originalReplica = (await syncCall(page, 'status')).view!.replica_id;
      const owner = await peer.newPage(); await second.attach(owner); await start(owner);
      await runtimeCall(owner, 'syncAction', { action: 'provider', provider });
      await create(owner, 'second library'); await save(owner); expect((await syncCall(owner, 'create')).ok).toBe(true);
      expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
      await create(page, 'pending on first'); await save(page); await second.attach(page);
      const switched = await syncCall(page, 'merge'); expect(switched.ok, switched.error).toBe(true);
      await create(page, 'published on second'); await save(page);
      expect((await syncCall(page, 'manual')).ok).toBe(true);
      expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
      await first.attach(page);
      const returned = await syncCall(page, 'merge'); expect(returned.ok, returned.error).toBe(true);
      await create(page, 'published after return'); await save(page);
      const published = await syncCall(page, 'manual'); expect(published.ok, published.error).toBe(true);
      expect(published.view!.replica_id).not.toBe(originalReplica);
      expect(published.snapshot!.records.map((row) => row.headword).sort()).toEqual([
        'first library', 'pending on first', 'published after return', 'published on second', 'second library',
      ]);
      expect((await syncCall(page, 'manual')).ok).toBe(true);
    } finally { await peer.close(); }
  });

  for (const choice of ['merge', 'replace'] as const) {
    test(`${provider} switches from epoch two to another epoch one dataset with ${choice}`, async ({ page, browser }) => {
      test.setTimeout(120_000);
      const oldDrive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
      const newDrive = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
      const peers = await Promise.all([browser.newContext(), browser.newContext()]);
      await oldDrive.attach(page); await oldDrive.attach(peers[0]); await newDrive.attach(peers[1]);
      try {
        await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider });
        await create(page, 'old library'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
        const ghost = await peers[0].newPage(); await start(ghost);
        await runtimeCall(ghost, 'syncAction', { action: 'provider', provider });
        expect((await syncCall(ghost, 'merge')).ok).toBe(true);
        const replica = (await syncCall(ghost, 'status')).view!.replica_id;
        expect((await runtimeCall(page, 'syncAction', { action: 'retire_replica', replica_id: replica, confirmed: true })).ok).toBe(true);
        expect((await syncCall(page, 'status')).view!.epoch).toBe(2);
        await create(page, 'unpublished local'); await save(page);
        expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
        const owner = await peers[1].newPage(); await start(owner);
        await runtimeCall(owner, 'syncAction', { action: 'provider', provider });
        await create(owner, 'new library'); await save(owner); expect((await syncCall(owner, 'create')).ok).toBe(true);
        await newDrive.attach(page);
        const connected = await syncCall(page, choice);
        expect(connected.ok, connected.error).toBe(true); expect(connected.view!.epoch).toBe(1);
        expect(connected.snapshot!.records.map((row) => row.headword).sort()).toEqual(choice === 'merge'
          ? ['new library', 'old library', 'unpublished local'] : ['new library']);
        expect((await syncCall(page, 'manual')).ok).toBe(true);
        const converged = await syncCall(owner, 'manual'); expect(converged.ok, converged.error).toBe(true);
        expect(converged.snapshot!.records.map((row) => row.headword).sort())
          .toEqual(connected.snapshot!.records.map((row) => row.headword).sort());
      } finally { for (const peer of peers) await peer.close(); }
    });
  }
}

test('a failed dataset creation cannot redirect manual sync after merging another library', async ({ page, browser }) => {
  const cloud = new GoogleFixture();
  const owner = await browser.newPage();
  try {
    for (const peer of [owner, page]) {
      await cloud.attach(peer);
      await start(peer);
      await runtimeCall(peer, 'syncAction', { action: 'provider', provider: 'google_drive' });
    }
    await create(owner, 'original'); await save(owner);
    expect((await syncCall(owner, 'create')).ok).toBe(true);
    const blocked = '**/www.googleapis.com/**';
    await page.route(blocked, (route) => route.abort());
    expect((await syncCall(page, 'create')).ok).toBe(false);
    await page.unroute(blocked);
    const merged = await syncCall(page, 'merge');
    expect(merged.ok, merged.error).toBe(true);
    await create(page, 'edited'); await save(page);
    const synced = await syncCall(page, 'manual');
    expect(synced.ok, synced.error).toBe(true);
    expect(synced.view!.folder_id).toBe(merged.view!.folder_id);
    const result = await syncCall(owner, 'manual');
    expect(result.snapshot!.records.map((row) => row.headword)).toContain('edited');
  } finally { await owner.close(); }
});
