import { test, expect } from '@playwright/test';
import { start, create, save, runtimeCall } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';

for (const provider of ['google_drive', 'onedrive'] as const) {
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
