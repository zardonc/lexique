import { test, expect } from '@playwright/test';
import { start, runtimeCall, create, save, openWord, stored } from './helpers';
import { GraphFixture } from './onedrive-fixture';
import { syncCall, rateRecognition, GoogleFixture } from './google-fixture';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cargoOutput } from '../../../scripts/cargo-output.mjs';
import type { WebRuntimeAdapter } from '../src/web/runtime';

test('Web can select OneDrive before binding a cloud library', async ({ page }) => {
  await new GraphFixture().attach(page);
  await start(page);
  const selected = await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' });
  expect(selected, JSON.stringify(selected)).toMatchObject({ ok: true, result: { kind: 'status', data: { provider: 'onedrive' } } });
});

test('OneDrive same-card and note conflicts retain both histories and converge through shared resolution', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const graph = new GraphFixture(); await graph.attach(page); await start(page);
  await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' });
  await create(page, 'école'); await save(page); await runtimeCall(page, 'addReview', 1);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await graph.attach(context);
  try {
    const other = await context.newPage(); await start(other); await runtimeCall(other, 'syncAction', { action: 'provider', provider: 'onedrive' });
    expect((await syncCall(other, 'merge')).ok).toBe(true);
    await openWord(page, 'école'); await page.locator('#personal-notes').fill('branch one'); await save(page); await rateRecognition(page, 'good', 'rate-one');
    expect((await syncCall(page, 'manual')).ok).toBe(true);
    await openWord(other, 'école'); await other.locator('#personal-notes').fill('branch two'); await save(other); await rateRecognition(other, 'easy', 'rate-two');
    const merged = await syncCall(other, 'manual'); expect(merged.ok, merged.error).toBe(true);
    const conflicts = await syncCall(other, 'conflicts'); if (conflicts.response?.kind !== 'conflicts') throw new Error('Missing shared conflicts');
    expect(conflicts.response.data.map((row) => row.conflict_kind).sort()).toEqual(['card_progress', 'note_content']);
    expect(merged.snapshot!.sync_learning!.history.filter((row) => row.record.record_type === 'rating')).toHaveLength(2);
    for (const conflict of conflicts.response.data) {
      const selected = conflict.branch_b;
      const result = await syncCall(other, 'resolve', { action: 'resolve', conflict_id: conflict.conflict_id, selected_op_id: selected.op_ids[0] });
      expect(result.ok, result.error).toBe(true);
    }
    expect((await syncCall(other, 'manual')).ok).toBe(true);
    const returned = await syncCall(page, 'manual'); expect(returned.ok, returned.error).toBe(true); expect(returned.view?.conflicts).toBe(0);
    expect(returned.snapshot!.sync_learning!.history.filter((row) => row.record.record_type === 'rating')).toHaveLength(2);
  } finally { await context.close(); }
});

test('explicit Google disconnect and OneDrive bootstrap retain notes, dual and grammar cards, ratings, undo and quotas', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const google = new GoogleFixture(), graph = new GraphFixture(); await google.attach(page); await graph.attach(page); await start(page);
  await create(page, 'migration'); await save(page); await runtimeCall(page, 'addReview', 1);
  await runtimeCall(page, 'createCategory', 'Shared');
  const note = await runtimeCall(page, 'saveGrammar', { operation: 'rule', id: null, revision: null, title: 'Article', body: 'le ou la', category_ids: [1] }); expect(note.ok).toBe(true);
  await runtimeCall(page, 'saveGrammarCard', { operation: 'rule-card', id: 2, revision: 1, question: 'Article?', answer: 'le' });
  await rateRecognition(page, 'good', 'migration-rating'); await runtimeCall(page, 'undoReview', 'migration-undo', 'migration-rating');
  const before = await syncCall(page, 'create'); expect(before.ok, before.error).toBe(true);
  expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' })).ok).toBe(false);
  expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
  expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' })).ok).toBe(true);
  const migrated = await syncCall(page, 'create'); expect(migrated.ok, migrated.error).toBe(true);
  expect(migrated.snapshot!.ratings).toEqual(before.snapshot!.ratings); expect(migrated.snapshot!.sync_learning!.history).toEqual(before.snapshot!.sync_learning!.history);
  const context = await browser.newContext(); await graph.attach(context);
  try {
    const other = await context.newPage(); await start(other); await runtimeCall(other, 'syncAction', { action: 'provider', provider: 'onedrive' });
    const restored = await syncCall(other, 'merge'); expect(restored.ok, restored.error).toBe(true);
    expect(restored.snapshot!.records.map((row) => row.headword)).toEqual(['migration']); expect(restored.snapshot!.grammar_records[0].body).toBe('le ou la');
    expect(restored.snapshot!.categories[0].name).toBe('Shared'); expect(restored.snapshot!.cards.map((row) => row.kind).sort()).toEqual(['grammar', 'listening', 'recognition']);
    const history = before.snapshot!.sync_learning!.history;
    expect(restored.snapshot!.ratings.map((row) => [row.operation, row.quota, row.undo_operation])).toEqual([[history[0].record.payload.op_id, 'new', history[1].record.payload.op_id]]);
    expect(restored.snapshot!.sync_learning!.history.map((row) => row.record)).toEqual(before.snapshot!.sync_learning!.history.map((row) => row.record));
    expect(restored.snapshot!.retained_review_usage).toEqual(before.snapshot!.retained_review_usage);
  } finally { await context.close(); }
  expect(google.published.length).toBeGreaterThan(0); expect(graph.published.length).toBeGreaterThan(0);
});

test('documented native Stored backup crosses OneDrive and validates again with the native format reader', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const graph = new GraphFixture(); await graph.attach(page); await start(page);
  const bytes = [...readFileSync('../../crates/core/tests/fixtures/documented-stored-backup.lexique-backup')];
  const original = await page.evaluate(async (bytes) => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {});
    try { const snapshot = await host.prepareSnapshot(new File([new Uint8Array(bytes)], 'native.lexique-backup'));
      await host.restoreSnapshot(snapshot, (await host.replacementCounts()).revision); return snapshot;
    } finally { await host.close(); }
  }, bytes);
  await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' }); expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await graph.attach(context);
  try { const other = await context.newPage(); await start(other); await runtimeCall(other, 'syncAction', { action: 'provider', provider: 'onedrive' });
    const imported = await syncCall(other, 'merge'); expect(imported.ok, imported.error).toBe(true);
    expect(imported.snapshot!.records).toEqual(original.records); expect(imported.snapshot!.ratings.map((row) => row.result)).toEqual(original.ratings.map((row) => row.result));
    const request = { entry: 7, input: JSON.stringify({ captured_at: Math.floor(Date.now() / 1000), snapshot: imported.snapshot }) };
    const { directory } = cargoOutput(['--profile', 'dev'], { cwd: fileURLToPath(new URL('../../../', import.meta.url)) });
    const executable = join(directory, 'examples', `learning${process.platform === 'win32' ? '.exe' : ''}`);
    const native = spawnSync(executable, [], { input: JSON.stringify(request) + '\n', encoding: 'utf8', timeout: 60_000, windowsHide: true });
    expect(native.error, executable).toBeUndefined();
    expect(native.status, native.stderr).toBe(0); const parsed = JSON.parse(native.stdout) as { Ok?: { records: unknown[] }; Err?: string };
    expect(parsed.Err).toBeUndefined(); expect(parsed.Ok?.records).toEqual(imported.snapshot!.records);
  } finally { await context.close(); }
});

test('OneDrive roundtrips immutable objects between actual IndexedDB/WASM replicas using metadata downloads', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const graph = new GraphFixture(); await graph.attach(page); await start(page);
  expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' })).ok).toBe(true);
  await create(page, 'bonjour'); await save(page); await runtimeCall(page, 'addReview', 1);
  await rateRecognition(page, 'good', 'first-rating');
  const published = await syncCall(page, 'create'); expect(published.ok, published.error).toBe(true);
  const context = await browser.newContext(); await graph.attach(context);
  try {
    const other = await context.newPage(); await start(other);
    await runtimeCall(other, 'syncAction', { action: 'provider', provider: 'onedrive' });
    const imported = await syncCall(other, 'merge'); expect(imported.ok, imported.error).toBe(true);
    expect(imported.snapshot!.records[0].headword).toBe('bonjour'); expect(imported.snapshot!.ratings).toHaveLength(1);
    await openWord(other, 'bonjour'); await other.locator('#personal-notes').fill('from the other endpoint'); await save(other);
    expect((await syncCall(other, 'manual')).ok).toBe(true);
    const returned = await syncCall(page, 'manual'); expect(returned.ok, returned.error).toBe(true);
    expect(returned.snapshot!.records[0].notes).toBe('from the other endpoint');
    expect((await stored(page)).sync_upload_sessions).toHaveLength(0);
  } finally { await context.close(); }
  expect(graph.requests.filter((row) => row.method !== 'OPTIONS' && row.url.startsWith('https://graph.microsoft.com')).every((row) => row.authorization === 'Bearer short-lived-microsoft-fixture')).toBe(true);
  expect(graph.requests.filter((row) => !row.url.startsWith('https://graph.microsoft.com')).every((row) => row.authorization === undefined)).toBe(true);
  expect(graph.requests.some((row) => row.url.includes('$select=') && row.url.includes('downloadUrl'))).toBe(true);
  expect(graph.requests.some((row) => row.url.endsWith('/content'))).toBe(false);
});
