import { test, expect } from '@playwright/test';
import { start, create, save, runtimeCall, openWord, failWrite } from './helpers';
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
