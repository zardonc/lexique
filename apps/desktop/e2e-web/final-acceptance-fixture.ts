import { expect, test } from '@playwright/test';
import type { Browser, BrowserContext, Page } from '@playwright/test';
import { readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import type { LearningSnapshot } from '../src/web/snapshot';
import type { GcReplacement } from '../src/web/sync-gc';
import { start, create, save, runtimeCall, stored } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';
import { activeFiles, gcCall, retainedHistory } from './gc-fixture';

interface Measurement { readonly stage: string; readonly objects: number; readonly bytes: number; readonly requests: number; readonly elapsed_ms: number }
export interface Scenario {
  readonly a: Page; readonly b: Page; readonly c: Page; readonly drive: GoogleFixture | GraphFixture;
  readonly contexts: readonly BrowserContext[]; readonly provider: 'google_drive' | 'onedrive'; readonly choice: 'merge' | 'replace';
  readonly measurements: Measurement[];
}
export function measure(scenario: Scenario, stage: string, started: number) {
  const files = activeFiles(scenario.drive);
  scenario.measurements.push({ stage, objects: files.length, bytes: files.reduce((sum, file) => sum + Buffer.byteLength(file.text), 0),
    requests: scenario.drive.requests.length, elapsed_ms: performance.now() - started });
}
export async function prepareScenario(a: Page, options: { readonly browser: Browser; readonly provider: Scenario['provider']; readonly choice: Scenario['choice'] }): Promise<Scenario> {
  const drive = options.provider === 'google_drive' ? new GoogleFixture() : new GraphFixture(), contexts: BrowserContext[] = [];
  try {
    await drive.attach(a); await start(a); await runtimeCall(a, 'syncAction', { action: 'provider', provider: options.provider });
    await create(a, 'école'); await save(a);
    const created = await syncCall(a, 'create'); expect(created.ok, created.error).toBe(true);
    await retainedHistory(a);
    const pages: Page[] = [];
    for (let index = 0; index < 2; index++) {
      const context = await options.browser.newContext(); contexts.push(context); await drive.attach(context);
      const page = await context.newPage(); pages.push(page); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider: options.provider });
      const joined = await syncCall(page, 'merge'); expect(joined.ok, joined.error).toBe(true);
    }
    return { a, b: pages[0], c: pages[1], drive, contexts, provider: options.provider, choice: options.choice, measurements: [] };
  } catch (cause) { for (const context of contexts) await context.close(); throw cause; }
}
export async function retireAndRejoin(scenario: Scenario) {
  const { a, b, c, drive } = scenario, original = (await syncCall(c, 'status')).view!, started = performance.now();
  await stored(c); await scenario.contexts[1].setOffline(true); await create(c, 'retour'); await save(c);
  const late = await stored(c);
  expect((await runtimeCall(b, 'syncAction', { action: 'retire_replica', replica_id: original.replica_id, confirmed: true })).ok).toBe(true);
  await scenario.contexts[1].setOffline(false); const publications = drive.published.length;
  expect((await syncCall(c, 'manual')).ok).toBe(false); expect((await syncCall(c, 'status')).view!.state).toBe('replica_retired');
  expect(drive.published).toHaveLength(publications); expect((await stored(c)).sync_outbox).toEqual(late.sync_outbox);
  await c.reload(); await expect(c.getByTestId('web-storage')).toBeVisible();
  expect((await syncCall(c, 'status')).view!.replica_id).toBe(original.replica_id);
  await protectedRejoin(scenario);
  const rejoined = await syncCall(c, 'status'); expect(rejoined.view!.replica_id).not.toBe(original.replica_id); expect(rejoined.view!.epoch).toBe(2);
  expect((await stored(c)).sync_outbox).toHaveLength(0);
  for (const page of [a, b]) { const result = await syncCall(page, 'manual'); expect(result.ok, result.error).toBe(true); }
  const merged = (await syncCall(a, 'snapshot')).snapshot!;
  expect(merged.records.some((record) => record.headword === 'retour')).toBe(scenario.choice === 'merge');
  measure(scenario, 'protected-rejoin', started);
}
async function protectedRejoin(scenario: Scenario) {
  const page = scenario.c, before = (await syncCall(page, 'snapshot')).snapshot!;
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: scenario.choice === 'merge' ? 'Keep local data and merge with cloud' : 'Replace local data with latest cloud state', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Reconfigure this replica' }); await expect(dialog).toContainText('Pending operations');
  const downloading = page.waitForEvent('download'); await dialog.getByRole('button', { name: 'Download backup and continue', exact: true }).click();
  const download = await downloading, path = test.info().outputPath('late-replica-backup.json'); await download.saveAs(path);
  const backup = JSON.parse(readFileSync(path, 'utf8')) as LearningSnapshot;
  expect(backup.records).toEqual(before.records); expect(backup.cards).toEqual(before.cards); expect(backup.ratings).toEqual(before.ratings);
  expect(backup.grammar_records).toEqual(before.grammar_records); expect(backup.sync_learning).toEqual(before.sync_learning);
  await dialog.getByRole('button', { name: 'I saved the downloaded backup — continue', exact: true }).click(); await expect(dialog).not.toBeVisible();
}
export async function acknowledgedCheckpoints(scenario: Scenario) {
  const { a, b, c, drive } = scenario, started = performance.now();
  if (drive instanceof GoogleFixture) {
    const descriptor = [...drive.files.values()].find((file) => file.name === 'dataset.json')!;
    drive.files.set('unmanaged', { id: 'unmanaged', name: 'personal-notes.txt', parents: descriptor.parents, mimeType: 'text/plain', bytes: 'unmanaged fixture survives' });
  } else {
    const descriptor = [...drive.files.values()].find((file) => file.name === 'dataset.json')!;
    drive.files.set('unmanaged', { id: 'unmanaged', name: 'personal-notes.txt', parent: descriptor.parent, folder: false, bytes: Buffer.from('unmanaged fixture survives') });
  }
  for (const word of ['deuxième', 'troisième', 'quatrième']) {
    await create(a, word); await save(a); const published = await syncCall(a, 'manual'); expect(published.ok, published.error).toBe(true);
    const checkpoint = await gcCall(a, 'checkpoint'); expect(checkpoint.ok, checkpoint.error).toBe(true);
    const deleted = drive.deleted.length, waiting = await gcCall(a, 'collect'); expect(waiting.ok, waiting.error).toBe(true);
    expect(drive.deleted).toHaveLength(deleted);
    for (const page of [b, c]) { const result = await syncCall(page, 'manual'); expect(result.ok, result.error).toBe(true); }
  }
  measure(scenario, 'acknowledged-checkpoints', started);
}
export async function collectAndRecover(scenario: Scenario, browser: Browser) {
  const expected = await gcCall(scenario.a, 'wire'), before = (await syncCall(scenario.a, 'snapshot')).snapshot!, started = performance.now();
  expect(expected.ok, expected.error).toBe(true); expect(before.sync_learning!.retained_usage.length).toBeGreaterThan(0);
  let result = await gcCall(scenario.a, 'collect'); expect(result.ok, result.error).toBe(true); expect(result.report!.paused).toBeNull();
  while (result.report!.remaining > 0) { result = await gcCall(scenario.a, 'collect'); expect(result.ok, result.error).toBe(true); expect(result.report!.paused).toBeNull(); }
  expect(scenario.drive.deleted.length).toBeGreaterThan(0);
  const proof = activeFiles(scenario.drive).map((file) => { try { return JSON.parse(file.text) as GcReplacement; } catch { return null; } }).filter((value) => value?.cleanup_frontier).at(-1)!;
  expect(proof.epoch).toBe(2); expect(proof.active_replicas).toHaveLength(3);
  expect(proof.acknowledgments.map((ack) => ack.replica_id).sort()).toEqual([...proof.active_replicas].sort());
  expect(activeFiles(scenario.drive).find((file) => file.path === 'personal-notes.txt')!.text).toBe('unmanaged fixture survives');
  measure(scenario, 'completed-gc', started); scenario.drive.corruptPath = proof.latest.objects[0].path;
  const context = await browser.newContext(); await scenario.drive.attach(context);
  try {
    const page = await context.newPage(); await start(page); await runtimeCall(page, 'syncAction', { action: 'provider', provider: scenario.provider });
    const requests = scenario.drive.requests.length, recoveryStarted = performance.now(), recovered = await syncCall(page, 'merge'); expect(recovered.ok, recovered.error).toBe(true);
    const recoveryElapsed = performance.now() - recoveryStarted, recoveryRequests = scenario.drive.requests.length - requests;
    const actual = await gcCall(page, 'wire'); expect(actual.ok, actual.error).toBe(true); expect(actual.wire).toEqual(expected.wire); expect(actual.frontier).toEqual(expected.frontier);
    writeFileSync(test.info().outputPath('acceptance.json'), JSON.stringify({ provider: scenario.provider, choice: scenario.choice, source_sha: process.env.LEXIQUE_ACCEPTANCE_SHA,
      source_tree: process.env.LEXIQUE_ACCEPTANCE_TREE, measurements: scenario.measurements, recovery: { requests: recoveryRequests, elapsed_ms: recoveryElapsed },
      records: before.records.length, cards: before.cards.length, grammar: before.grammar_records.length, ratings: before.ratings.length,
      retained_usage: before.sync_learning!.retained_usage.length, proof, expected, actual, expected_snapshot: before, recovered_snapshot: recovered.snapshot }, null, 2));
    // Device-local numeric record IDs may change during rejoin; wire equality above
    // compares the stable card/record IDs and their complete progress and histories.
    expect(recovered.snapshot!.cards.map((card) => card.kind).sort()).toEqual(before.cards.map((card) => card.kind).sort());
    expect(recovered.snapshot!.sync_learning!.history.map((entry) => entry.record)).toEqual(before.sync_learning!.history.map((entry) => entry.record));
    await nativeRoundTrip(page, recovered.snapshot!);
  } finally { await context.close(); }
}
async function nativeRoundTrip(page: Page, snapshot: LearningSnapshot) {
  const executable = process.env.LEXIQUE_SNAPSHOT_NATIVE_EXECUTABLE!, input = test.info().outputPath('recovered-browser.json'), output = test.info().outputPath('recovered-desktop.lexique-backup');
  writeFileSync(input, JSON.stringify(snapshot)); const bytes = readFileSync(executable), before = createHash('sha256').update(bytes).digest('hex');
  const native = spawnSync(executable, ['recovery_tests::browser_snapshot_exchange_fixture', '--exact', '--ignored', '--nocapture'], {
    env: { ...process.env, LEXIQUE_SNAPSHOT_INPUT: input, LEXIQUE_SNAPSHOT_OUTPUT: output }, encoding: 'utf8', timeout: 60_000, windowsHide: true,
  });
  const after = createHash('sha256').update(readFileSync(executable)).digest('hex');
  writeFileSync(test.info().outputPath('native-exchange.log'), native.stdout + native.stderr);
  writeFileSync(test.info().outputPath('native-executable.json'), JSON.stringify({ executable, bytes: bytes.length, before, after, exit: native.status, error: native.error?.message }));
  expect(native.status, native.stderr + native.stdout).toBe(0); expect(after).toBe(before);
  await page.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByLabel('Restore JSON or desktop backup', { exact: true }).setInputFiles(output);
  const dialog = page.getByRole('dialog'); await expect(dialog).toBeVisible(); await dialog.getByRole('checkbox').check(); await dialog.getByRole('button', { name: 'Overwrite without backup' }).click();
  await expect(page.getByText('Library restored', { exact: true })).toBeVisible();
  const roundTrip = (await runtimeCall(page, 'exportLearningSnapshot')).result as LearningSnapshot;
  for (const key of ['records', 'cards', 'progress', 'ratings', 'grammar_records', 'categories'] as const) expect(roundTrip[key], key).toEqual(snapshot[key]);
  const tombstones = (value: LearningSnapshot) => [...value.sync_learning!.tombstones] as { readonly entity_kind: string; readonly sync_id: string }[];
  const byIdentity = (a: { readonly entity_kind: string; readonly sync_id: string }, b: { readonly entity_kind: string; readonly sync_id: string }) =>
    a.entity_kind.localeCompare(b.entity_kind) || a.sync_id.localeCompare(b.sync_id);
  // Tombstones form an identity set; every payload is compared, while rating and
  // undo history retain their original order in the complete sync snapshot.
  expect({ ...roundTrip.sync_learning, tombstones: tombstones(roundTrip).sort(byIdentity) }).toEqual({ ...snapshot.sync_learning, tombstones: tombstones(snapshot).sort(byIdentity) });
  expect(roundTrip.preferences.review).toEqual(snapshot.preferences.review);
}
