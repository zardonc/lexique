import { test, expect } from '@playwright/test';
import { start, create, save, openWord, stored, runtimeCall, failWrite } from './helpers';
import { GoogleFixture, syncCall, rateRecognition } from './google-fixture';
import type { WebRuntimeAdapter } from '../src/web/runtime';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cargoOutput } from '../../../scripts/cargo-output.mjs';

test('Web review subscribes to actual disconnected sync status', async ({ page }) => {
  test.setTimeout(60_000);
  await new GoogleFixture().attach(page);
  await start(page);
  const result = await page.evaluate(async () => {
    const path = '/src/web/runtime.ts';
    const { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {}), states: string[] = [];
    try {
      const unlisten = await host.adapter.onSyncStatus((view) => { states.push(view.state); }, (cause) => { throw cause; });
      const view = await host.adapter.syncStatus();
      unlisten(); return { states, state: view?.state };
    } finally { await host.close(); }
  });
  expect(result.state).toBe('disconnected'); expect(result.states.length).toBeGreaterThan(0);
  expect(result.states.every((state) => state === 'disconnected')).toBe(true);
});

test('manual sync preserves latest rating undo and original quota', async ({ page }) => {
  test.setTimeout(90_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'bonjour'); await save(page);
  await runtimeCall(page, 'addReview', 1); expect((await syncCall(page, 'create')).ok).toBe(true);
  await rateRecognition(page, 'good', 'rating-before-sync'); const synced = await syncCall(page, 'manual'); expect(synced.ok, synced.error).toBe(true);
  expect(await runtimeCall(page, 'undoTarget')).toMatchObject({ ok: true, result: 'rating-before-sync' });
  expect(await runtimeCall(page, 'undoReview', 'undo-after-sync', 'rating-before-sync')).toMatchObject({ ok: true });
  const snapshot = (await syncCall(page, 'snapshot')).snapshot!;
  expect(snapshot.progress.find((row) => snapshot.cards.find((card) => card.id === row.card_id)?.kind === 'recognition')?.card.phase).toBe('new');
  expect(snapshot.ratings[0].undo_operation).toBe('undo-after-sync');
});

test('concurrent notes and card ratings retain both branches and converge after selection', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'école'); await save(page);
  await runtimeCall(page, 'addReview', 1); expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try { const other = await context.newPage(); await start(other); expect((await syncCall(other, 'merge')).ok).toBe(true);
    await openWord(page, 'école'); await page.locator('#personal-notes').fill('desktop branch'); await save(page); await rateRecognition(page, 'good', 'rating-a');
    const published = await syncCall(page, 'manual'); expect(published.ok, published.error).toBe(true);
    await openWord(other, 'école'); await other.locator('#personal-notes').fill('web branch'); await save(other); await rateRecognition(other, 'easy', 'rating-b');
    const merged = await syncCall(other, 'manual'); expect(merged.ok, JSON.stringify(merged)).toBe(true);
    const conflicts = await syncCall(other, 'conflicts'); expect(conflicts.response?.kind).toBe('conflicts');
    if (conflicts.response?.kind !== 'conflicts') throw new Error('Missing conflict response');
    expect(conflicts.response.data.map((row) => row.conflict_kind).sort()).toEqual(['card_progress', 'note_content']);
    expect(merged.snapshot!.sync_learning!.history.filter((row) => row.record.record_type === 'rating')).toHaveLength(2);
    for (const conflict of conflicts.response.data) { const selected = conflict.conflict_kind === 'note_content'
      ? [conflict.branch_a, conflict.branch_b].find((branch) => branch.value.kind === 'vocabulary' && branch.value.value.notes === 'web branch')!
      : [conflict.branch_a, conflict.branch_b].find((branch) => branch.value.kind === 'card_progress' && branch.value.value.phase === 'review')!;
      const resolved = await syncCall(other, 'resolve', { action: 'resolve', conflict_id: conflict.conflict_id, selected_op_id: selected.op_ids[0] });
      expect(resolved.ok, JSON.stringify(resolved)).toBe(true);
    }
    const submitted = await syncCall(other, 'manual'); expect(submitted.ok, JSON.stringify(submitted)).toBe(true);
    expect(await runtimeCall(other, 'undoTarget')).toMatchObject({ ok: true, result: 'rating-b' });
    const final = await syncCall(page, 'manual'); expect(final.ok, JSON.stringify(final)).toBe(true);
    expect(final.view?.conflicts).toBe(0); expect(final.snapshot!.records[0].notes).toBe('web branch');
    expect(final.snapshot!.sync_learning!.history.filter((row) => row.record.record_type === 'rating' && row.record.payload.active)).toHaveLength(1);
  } finally { await context.close(); }
});

test('cloud replacement requires the shared backup flow and preserves data on a damaged remote', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'cloud'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try {
    const other = await context.newPage(); await start(other); await create(other, 'local'); await save(other);
    const root = [...drive.files.values()].find((row) => row.parents[0] === 'root')!;
    const bypass = await runtimeCall(other, 'syncAction', { action: 'connect', choice: 'replace_local', folder_id: root.id }); expect(bypass.ok).toBe(false);
    await other.getByRole('button', { name: 'Settings', exact: true }).click();
    await other.getByRole('button', { name: 'Load cloud datasets', exact: true }).click();
    await other.getByLabel('Dataset', { exact: true }).selectOption(root.id);
    await other.getByRole('button', { name: 'Use cloud library', exact: true }).click();
    await expect(other.getByRole('dialog')).toBeVisible();
    const download = other.waitForEvent('download'); await other.getByRole('button', { name: 'Download backup and continue', exact: true }).click();
    expect((await download).suggestedFilename()).toMatch(/lexique-learning/);
    drive.corruptPath = drive.published.find((path) => path.startsWith('snapshots/'))!;
    await other.getByRole('button', { name: 'I saved the downloaded backup — continue', exact: true }).click();
    await expect(other.getByRole('dialog').getByRole('alert')).toBeVisible(); expect((await syncCall(other, 'snapshot')).snapshot!.records[0].headword).toBe('local');
    drive.corruptPath = ''; await other.getByRole('button', { name: 'I saved the downloaded backup — continue', exact: true }).click();
    await expect(other.getByRole('dialog')).toBeHidden(); expect((await syncCall(other, 'snapshot')).snapshot!.records[0].headword).toBe('cloud');
  } finally { await context.close(); }
});

test('new Google dataset publishes immutable segments before commits and reopens on a new replica', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page);
  await create(page, 'école'); await page.locator('#personal-notes').fill('local learning'); await save(page);
  drive.loseResponsePath = 'oplogs/';
  const created = await syncCall(page, 'create'); expect(created.ok, JSON.stringify(created)).toBe(true); expect(created.view?.state).toBe('synced');
  const root = [...drive.files.values()].find((row) => row.parents[0] === 'root')!;
  expect(root.appProperties).toEqual({ lexique_role: 'dataset_root', lexique_dataset_id: created.view!.dataset_id });
  const nested = [...drive.files.values()].filter((row) => row.id !== root.id);
  expect(nested.length).toBeGreaterThan(0);
  for (const row of nested) {
    expect(row.appProperties).toEqual({ lexique_root: root.id });
    expect(row.description).toBe(drive.path(row));
  }
  const rows = await stored(page); expect(rows.sync_outbox).toHaveLength(0);
  expect(drive.published[0]).toBe('dataset.json'); expect(drive.published.findIndex((path) => path.startsWith('oplogs/'))).toBeLessThan(drive.published.findIndex((path) => path.startsWith('commits/')));
  await page.reload(); await openWord(page, 'école'); await expect(page.locator('#personal-notes')).toHaveValue('local learning');
  const context = await browser.newContext(); await drive.attach(context);
  try { const second = await context.newPage(); await start(second); const imported = await syncCall(second, 'merge');
    expect(imported.ok, JSON.stringify(imported)).toBe(true); expect(imported.snapshot?.records.map((row) => row.headword)).toEqual(['école']);
    expect(imported.snapshot?.records[0].notes).toBe('local learning');
  } finally { await context.close(); }
});

test('failed commit freezes original bytes across reopen and preserves later edits', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'durable'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await openWord(page, 'durable'); await page.locator('#personal-notes').fill('first frozen edit'); await save(page);
  drive.failPath = 'commits/'; const failed = await syncCall(page, 'manual'); expect(failed.ok).toBe(false);
  expect(failed.error).toContain('Drive upload failed (503)');
  const before = await stored(page); expect(before.sync_batches).toHaveLength(1); expect(before.sync_outbox.length).toBeGreaterThan(0);
  await page.reload(); await openWord(page, 'durable'); await page.locator('#personal-notes').fill('later edit'); await save(page);
  // Startup may retry automatically; keep commit failures active until corrupted bytes have been rejected.
  const segment = [...drive.files.values()].filter((row) => row.bytes && drive.path(row).startsWith('oplogs/')).at(-1)!, original = segment.bytes!;
  segment.bytes += 'changed'; const collision = await syncCall(page, 'manual'); expect(collision.ok).toBe(false); expect(collision.error).toContain('different bytes');
  expect((await stored(page)).sync_batches).toEqual(before.sync_batches); expect(segment.bytes).toBe(`${original}changed`);
  segment.bytes = original; drive.failPath = ''; expect((await syncCall(page, 'manual')).ok).toBe(true);
  expect((await syncCall(page, 'snapshot')).snapshot!.records[0].notes).toBe('later edit');
  expect((await syncCall(page, 'manual')).ok).toBe(true);
  const completed = await stored(page); expect(completed.sync_batches).toHaveLength(0); expect(completed.sync_outbox).toHaveLength(0);
  const context = await browser.newContext(); await drive.attach(context);
  try { const other = await context.newPage(); await start(other);
    const restored = await syncCall(other, 'merge'); expect(restored.ok, restored.error).toBe(true);
    expect(restored.snapshot!.records[0].notes).toBe('later edit');
  } finally { await context.close(); }
});

test('short-lived tokens renew only in memory and account changes block the bound library', async ({ page }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); drive.tokenLifetime = 30; await drive.attach(page); await start(page);
  await create(page, 'privé'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  expect(drive.tokenRequests).toBeGreaterThan(1);
  expect(JSON.stringify(await stored(page))).not.toContain(drive.token);
  expect(await page.evaluate(() => JSON.stringify({ ...localStorage }))).not.toContain(drive.token);
  const before = (await syncCall(page, 'snapshot')).snapshot!;
  drive.sub = 'google-account-B'; const changed = await syncCall(page, 'manual');
  expect(changed.ok).toBe(false); expect(changed.view).toBeNull(); expect(changed.snapshot!.records).toEqual(before.records);
  drive.sub = 'google-account-A'; drive.tokenFailure = true; const revoked = await syncCall(page, 'manual');
  expect(revoked.ok).toBe(false); expect(revoked.view).toBeNull(); expect(revoked.snapshot!.records).toEqual(before.records);
  drive.tokenFailure = false; drive.revokedPath = 'oplogs/'; const mediaRevoked = await syncCall(page, 'manual');
  expect(mediaRevoked.view?.state).toBe('reauthorization_needed');
});

test('frozen checkpoint survives reopen and excludes later edits from its immutable bytes', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'frozen checkpoint'); await save(page);
  drive.failCheckpoint = true; expect((await syncCall(page, 'create')).ok).toBe(false);
  const before = await stored(page), frozen = before.metadata.find((row) => (row as { key: string }).key === 'sync_checkpoint_batch'); expect(frozen).toBeTruthy();
  await page.reload(); await openWord(page, 'frozen checkpoint'); await page.locator('#personal-notes').fill('later than checkpoint'); await save(page);
  drive.failCheckpoint = false; expect((await syncCall(page, 'manual')).ok).toBe(true);
  const original = [...drive.files.values()].find((row) => row.bytes && drive.path(row).startsWith('snapshots/'))!;
  expect(original.bytes).not.toContain('later than checkpoint');
  expect((await syncCall(page, 'manual')).ok).toBe(true); expect((await stored(page)).sync_outbox).toHaveLength(0);
  // Automatic startup may already publish the later edit. Verify its committed outcome on an independent replica.
  const context = await browser.newContext(); await drive.attach(context);
  try { const other = await context.newPage(); await start(other);
    const restored = await syncCall(other, 'merge'); expect(restored.ok, restored.error).toBe(true);
    expect(restored.snapshot!.records[0].notes).toBe('later than checkpoint');
  } finally { await context.close(); }
});

test('damaged committed media preserves local edits and an invalid cursor scans again', async ({ page }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'intact'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await openWord(page, 'intact'); await page.locator('#personal-notes').fill('pending survives'); await save(page);
  const before = await stored(page); drive.corruptPath = drive.published.find((path) => path.startsWith('oplogs/'))!;
  const damaged = await syncCall(page, 'manual'); expect(damaged.view?.state).toBe('quarantined');
  expect(damaged.snapshot!.records[0].notes).toBe('pending survives'); expect((await stored(page)).sync_outbox).toEqual(before.sync_outbox);
  drive.corruptPath = ''; drive.invalidCursor = true; const recovered = await syncCall(page, 'manual'); expect(recovered.ok, recovered.error).toBe(true);
  expect(recovered.view?.state).toBe('synced'); const scansAfter410 = drive.requests.filter((row) => row.url.includes('startPageToken')).length;
  expect(scansAfter410).toBeGreaterThan(1);
  expect(drive.requests.some((row) => row.url.includes('pageToken='))).toBe(true);
  drive.invalidCursor400 = true; const recovered400 = await syncCall(page, 'manual'); expect(recovered400.ok, recovered400.error).toBe(true);
  expect(recovered400.view?.state).toBe('synced');
  expect(drive.requests.filter((row) => row.url.includes('startPageToken')).length).toBeGreaterThan(scansAfter410);
});

for (const location of [undefined, null, 'pageToken', 'q']) test(`Drive 400 cursor recovery with location ${String(location)}`, async ({ page }) => {
  const drive = new GoogleFixture(); await drive.attach(page); await start(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  expect((await syncCall(page, 'manual')).ok).toBe(true);
  const scansBefore = drive.requests.filter((row) => row.url.includes('startPageToken')).length;
  drive.invalidCursorLocation = location; drive.invalidCursor400 = true;
  const result = await syncCall(page, 'manual');
  expect(result.ok, result.error).toBe(location !== 'q');
  const scansAfter = drive.requests.filter((row) => row.url.includes('startPageToken')).length;
  if (location === 'q') expect(scansAfter).toBe(scansBefore); else expect(scansAfter).toBeGreaterThan(scansBefore);
  if (location !== 'q') expect(result.view!.state).toBe('synced');
});

test('same-origin tabs observe committed status and serialize simultaneous sync', async ({ page }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page.context()); await start(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const actor = await page.context().newPage();
  try { await start(actor); await create(actor, 'onglet'); await save(actor); expect((await syncCall(actor, 'create')).ok).toBe(true);
    await expect(page.getByTestId('web-sync-status')).toContainText('Synced');
    await openWord(actor, 'onglet'); await actor.locator('#personal-notes').fill('committed in one tab'); await save(actor);
    await expect(page.getByTestId('web-sync-status')).toContainText('Pending');
    const result = await Promise.all([syncCall(page, 'manual'), syncCall(actor, 'manual')]);
    for (const item of result) expect(item.ok, item.error).toBe(true);
    expect((await stored(page)).sync_outbox).toHaveLength(0); expect(new Set(drive.published).size).toBe(drive.published.length);
    await expect(page.getByTestId('web-sync-status')).toContainText('Synced');
  } finally { await actor.close(); }
});

test('checkpoint retry publishes every captured local operation before advertising its frontier', async ({ page }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'checkpoint'); await save(page);
  drive.failPath = 'commits/'; expect((await syncCall(page, 'create')).ok).toBe(false);
  await page.reload(); await openWord(page, 'checkpoint'); await page.locator('#personal-notes').fill('captured after failure'); await save(page);
  const outbox = (await stored(page)).sync_outbox as { op_id: string }[]; expect(outbox).toHaveLength(2);
  drive.failPath = ''; const retried = await syncCall(page, 'manual'); expect(retried.ok, retried.error).toBe(true);
  const published = [...drive.files.values()].filter((row) => row.bytes && drive.path(row).startsWith('oplogs/')).flatMap((row) => row.bytes!.trim().split('\n').map((line) => JSON.parse(line) as { op_id: string }));
  expect(published.map((row) => row.op_id).sort()).toEqual(outbox.map((row) => row.op_id).sort());
  expect((await stored(page)).sync_outbox).toHaveLength(0); expect(retried.snapshot!.records[0].notes).toBe('captured after failure');
});

for (const threshold of [2000, 50]) test(`checkpoint at ${threshold === 2000 ? '2000 operations' : '50 segments'} recovers complete rating history on a new replica`, async ({ page, browser }) => {
  test.setTimeout(240_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'frontier'); await save(page);
  await runtimeCall(page, 'addReview', 1); await rateRecognition(page, 'good', 'checkpoint-rating'); expect((await syncCall(page, 'create')).ok).toBe(true);
  drive.failCheckpoint = threshold === 50;
  page.on('console', (message) => { if (message.text().startsWith('[checkpoint]')) console.log(message.text()); });
  await page.evaluate(async (threshold) => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {});
    const syncSegment = async (index: number) => {
      try { await host.sync.manual(); } catch (cause) { if (index !== 49) throw cause; }
    };
    try { await host.speech.choose({ enabled: false, voice: 'local-private-voice' });
      for (let index = 0; index < threshold; index++) {
        await host.adapter.reviewAutoEnroll(index % 2 === 0); if (threshold === 50) await syncSegment(index);
        if ((index + 1) % 500 === 0) console.log(`[checkpoint] committed ${index + 1} operations`);
      }
      if (threshold === 2000) await host.sync.manual();
    } finally { await host.close(); }
  }, threshold);
  if (threshold === 50) {
    for (const enabled of [true, false]) { expect((await runtimeCall(page, 'reviewAutoEnroll', enabled)).ok).toBe(true); expect((await syncCall(page, 'manual')).ok).toBe(false); }
    drive.failCheckpoint = false; const retried = await syncCall(page, 'manual'); expect(retried.ok, retried.error).toBe(true);
    const progress = (await stored(page)).metadata.find((row) => (row as { key: string }).key === 'sync_checkpoint_progress') as { value: { segments: number } };
    expect(progress.value.segments).toBe(2);
  }
  expect([...drive.files.values()].filter((row) => row.bytes && drive.path(row).startsWith('snapshots/'))).toHaveLength(2);
  const context = await browser.newContext(); await drive.attach(context);
  try { const second = await context.newPage(); await start(second); const imported = await syncCall(second, 'merge'); expect(imported.ok, imported.error).toBe(true);
    expect(imported.snapshot!.records[0].headword).toBe('frontier'); expect(imported.snapshot!.ratings).toHaveLength(1);
    expect(imported.snapshot!.ratings[0].quota).toBe('new'); expect(imported.snapshot!.sync_learning!.history).toHaveLength(1);
    expect(JSON.stringify(imported.snapshot)).not.toContain('local-private-voice'); expect(imported.snapshot!.preferences.auto_enroll).toBe(false);
  } finally { await context.close(); }
});

test('first merge aliases equal headwords and keeps their content conflict', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'collision'); await page.locator('#personal-notes').fill('cloud notes'); await save(page);
  await runtimeCall(page, 'addReview', 1); await rateRecognition(page, 'good', 'cloud-merge-rating');
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try { const other = await context.newPage(); await start(other); await create(other, 'collision'); await page.locator('#personal-notes').fill('local notes'); await save(other);
    await runtimeCall(other, 'addReview', 1); await rateRecognition(other, 'easy', 'local-merge-rating');
    const merged = await syncCall(other, 'merge'); expect(merged.ok, merged.error).toBe(true); expect(merged.snapshot!.records).toHaveLength(1);
    const conflicts = await syncCall(other, 'conflicts'); expect(conflicts.response?.kind).toBe('conflicts');
    if (conflicts.response?.kind !== 'conflicts') throw new Error('Missing conflicts');
    expect(merged.snapshot!.cards).toHaveLength(2); expect(merged.snapshot!.sync_learning!.history).toHaveLength(2);
    expect(conflicts.response.data.map((row) => row.conflict_kind).sort()).toEqual(['card_progress', 'headword_merge']);
    const conflict = conflicts.response.data.find((row) => row.conflict_kind === 'headword_merge')!, selected = conflict.branch_a;
    const resolution = await syncCall(other, 'resolve', { action: 'resolve', conflict_id: conflict.conflict_id, selected_op_id: selected.op_ids[0] }); expect(resolution.ok, resolution.error).toBe(true);
  } finally { await context.close(); }
});

test('concurrent category rename is a shared conflict and deletion blocks late grammar edits', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page);
  expect((await runtimeCall(page, 'createCategory', 'Base')).ok).toBe(true);
  expect((await runtimeCall(page, 'saveGrammar', { operation: 'original-grammar', id: null, revision: null, title: 'Rule', body: 'Original', category_ids: [] })).ok).toBe(true);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try { const other = await context.newPage(); await start(other); expect((await syncCall(other, 'merge')).ok).toBe(true);
    expect((await runtimeCall(page, 'renameCategory', 1, 'Left')).ok).toBe(true); expect((await runtimeCall(other, 'renameCategory', 1, 'Right')).ok).toBe(true);
    expect((await runtimeCall(page, 'deleteGrammar', 1, 1)).ok).toBe(true);
    expect((await runtimeCall(other, 'saveGrammar', { operation: 'late-grammar', id: 1, revision: 1, title: 'Rule', body: 'Late change', category_ids: [] })).ok).toBe(true);
    expect((await runtimeCall(other, 'saveGrammarCard', { operation: 'late-card', id: 1, revision: 2, question: 'Q?', answer: 'A' })).ok).toBe(true);
    expect((await runtimeCall(other, 'rateReview', { operation: 'deleted-card-rating', card_id: 1, expected_revision: 0, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
    expect((await syncCall(page, 'manual')).ok).toBe(true); const merged = await syncCall(other, 'manual'); expect(merged.ok, merged.error).toBe(true);
    expect(merged.snapshot!.grammar_records).toHaveLength(0); expect(merged.snapshot!.sync_learning!.tombstones).toHaveLength(2);
    expect(merged.snapshot!.retained_review_usage.reduce((count, row) => count + row.new_cards, 0)).toBe(1);
    const back = await syncCall(page, 'manual'); expect(back.ok, back.error).toBe(true); expect(back.snapshot!.sync_learning!.history).toHaveLength(1);
    const conflicts = await syncCall(other, 'conflicts'); if (conflicts.response?.kind !== 'conflicts') throw new Error('Missing conflicts');
    expect(conflicts.response.data.map((row) => row.conflict_kind).sort()).toEqual(['card_progress', 'category_rename', 'note_content']);
  } finally { await context.close(); }
});

test('scheduling HLC converges while browser speech remains local', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'horloge'); await save(page); expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try { const other = await context.newPage(); await start(other); expect((await syncCall(other, 'merge')).ok).toBe(true);
    const settings = { retention_percent: 80, new_limit: 5, review_limit: 200, new_cards_ignore_review_limit: false };
    expect((await runtimeCall(page, 'reviewSettings', settings)).ok).toBe(true); expect((await runtimeCall(other, 'reviewSettings', { ...settings, new_limit: 1 })).ok).toBe(true);
    expect((await syncCall(page, 'manual')).ok).toBe(true); expect((await syncCall(other, 'manual')).ok).toBe(true);
    const final = await syncCall(page, 'manual'); expect(final.ok, final.error).toBe(true); expect(final.snapshot!.preferences.review.new_limit).toBe(1);
    expect((await runtimeCall(other, 'reviewSettings')).result).toMatchObject({ new_limit: 1 });
  } finally { await context.close(); }
});

test('desktop Stored backup travels through Drive and returns to the native shared importer', async ({ page, browser }) => {
  test.setTimeout(120_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page);
  const bytes = [...readFileSync('../../crates/core/tests/fixtures/documented-stored-backup.lexique-backup')];
  const admitted = await page.evaluate(async (bytes) => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {});
    try { const snapshot = await host.prepareSnapshot(new File([new Uint8Array(bytes)], 'desktop.lexique-backup'));
      await host.restoreSnapshot(snapshot, (await host.replacementCounts()).revision); return snapshot;
    } finally { await host.close(); }
  }, bytes);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try { const second = await context.newPage(); await start(second); const imported = await syncCall(second, 'merge'); expect(imported.ok, imported.error).toBe(true);
    expect(imported.snapshot!.records.map((row) => row.headword)).toEqual(admitted.records.map((row) => row.headword));
    expect(imported.snapshot!.ratings.map((row) => row.result)).toEqual(admitted.ratings.map((row) => row.result));
    const request = { entry: 7, input: JSON.stringify({ captured_at: Math.floor(Date.now() / 1000), snapshot: imported.snapshot }) };
    const { directory } = cargoOutput(['--profile', 'dev'], { cwd: fileURLToPath(new URL('../../../', import.meta.url)) });
    const executable = join(directory, 'examples', `learning${process.platform === 'win32' ? '.exe' : ''}`);
    const native = spawnSync(executable, [], { input: JSON.stringify(request) + '\n', encoding: 'utf8', timeout: 60_000, windowsHide: true });
    expect(native.error, executable).toBeUndefined();
    expect(native.status, native.stderr).toBe(0); const result = JSON.parse(native.stdout) as { Ok?: { records: unknown[] }; Err?: string };
    expect(result.Err).toBeUndefined(); expect(result.Ok?.records).toEqual(imported.snapshot!.records);
  } finally { await context.close(); }
});

for (const cached of [false, true]) test(`repeated Drive ${cached ? 'changes' : 'listing'} pages fail visibly and retain committed local edits and outbox`, async ({ page }) => {
  test.setTimeout(60_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'pagination'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  if (cached) expect((await syncCall(page, 'manual')).ok).toBe(true);
  await openWord(page, 'pagination'); await page.locator('#personal-notes').fill('retained local edit'); await save(page);
  drive.repeatPages = true;
  let requests = 0;
  for (const path of ['changes', 'files']) await page.route(`https://www.googleapis.com/drive/v3/${path}?**`, async (route) => {
      if (++requests > 3) await route.fulfill({ status: 503, contentType: 'application/json', body: '{}' }); else await route.fallback();
    });
  const result = await syncCall(page, 'manual');
  expect(result.ok).toBe(false); expect(result.error).toContain('Repeated Drive page token'); expect(requests).toBeLessThanOrEqual(2);
  expect(result.snapshot!.records[0].notes).toBe('retained local edit'); expect((await stored(page)).sync_outbox).toHaveLength(1);
});

test('cyclic Drive folders fail without changing local learning or pending operations', async ({ page }) => {
  test.setTimeout(60_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'cycle'); await save(page);
  const created = await syncCall(page, 'create'); expect(created.ok, created.error).toBe(true);
  await openWord(page, 'cycle'); await page.locator('#personal-notes').fill('preserved'); await save(page);
  const root = drive.files.get(created.view!.folder_id!)!;
  drive.files.set('cycle-folder', { id: 'cycle-folder', name: 'cycle', mimeType: 'application/vnd.google-apps.folder', parents: [root.id] });
  root.parents = ['cycle-folder'];
  const result = await syncCall(page, 'manual'); expect(result.ok).toBe(false); expect(result.error).toContain('Drive folder cycle');
  expect(result.snapshot!.records[0].notes).toBe('preserved'); expect((await stored(page)).sync_outbox).toHaveLength(1);
});

for (const failure of ['network', 'malformed'] as const) test(`${failure} BFF renewal requires relogin and preserves the bound library`, async ({ page }) => {
  test.setTimeout(60_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'renewal'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await openWord(page, 'renewal'); await page.locator('#personal-notes').fill('confirmed local content'); await save(page);
  const before = await stored(page);
  await page.route('**/api/auth/google_drive/token', async (route) => {
    if (failure === 'network') await route.abort('failed'); else await route.fulfill({ status: 200, contentType: 'application/json', body: '{broken' });
  });
  const result = await syncCall(page, 'manual'); expect(result.ok).toBe(false); expect(result.view?.state).toBe('reauthorization_needed');
  expect(result.snapshot!.records[0].notes).toBe('confirmed local content'); expect((await stored(page)).sync_outbox).toEqual(before.sync_outbox);
});

test('revoked upload cannot be accepted as a lost response by immutable readback', async ({ page }) => {
  test.setTimeout(60_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'revocation'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await openWord(page, 'revocation'); await page.locator('#personal-notes').fill('pending content'); await save(page);
  drive.failPath = 'commits/'; expect((await syncCall(page, 'manual')).ok).toBe(false); const before = await stored(page);
  drive.failPath = ''; drive.revokedUploadPath = 'oplogs/';
  const result = await syncCall(page, 'manual'); expect(result.ok).toBe(false); expect(result.view?.state).toBe('reauthorization_needed');
  const after = await stored(page); expect(after.sync_outbox).toEqual(before.sync_outbox); expect(after.sync_batches).toEqual(before.sync_batches);
});

test('category deletion suppresses a concurrent rename in both exchange directions', async ({ page, browser }) => {
  test.setTimeout(90_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page);
  expect((await runtimeCall(page, 'createCategory', 'Original')).ok).toBe(true); expect((await syncCall(page, 'create')).ok).toBe(true);
  const context = await browser.newContext(); await drive.attach(context);
  try { const other = await context.newPage(); await start(other); expect((await syncCall(other, 'merge')).ok).toBe(true);
    expect((await runtimeCall(page, 'deleteCategory', 1)).ok).toBe(true); expect((await runtimeCall(other, 'renameCategory', 1, 'Concurrent')).ok).toBe(true);
    expect((await syncCall(page, 'manual')).ok).toBe(true);
    for (const current of [other, page]) {
      const result = await syncCall(current, 'manual'); expect(result.ok, result.error).toBe(true);
      expect(result.snapshot!.categories).toHaveLength(0); expect(result.snapshot!.sync_learning!.conflicts).toHaveLength(0);
    }
  } finally { await context.close(); }
});

for (const fault of ['abort', 'quota', 'unwritable'] as const) test(`${fault} during sync preserves committed learning and pending operations`, async ({ page }) => {
  test.setTimeout(60_000);
  const drive = new GoogleFixture(); await drive.attach(page); await start(page); await create(page, 'atomic sync'); await save(page);
  expect((await syncCall(page, 'create')).ok).toBe(true);
  await openWord(page, 'atomic sync'); await page.locator('#personal-notes').fill('committed local edit'); await save(page);
  const before = await stored(page); await failWrite(page, fault, 'vocabulary');
  const result = await syncCall(page, 'manual'); expect(result.ok).toBe(false);
  const after = await stored(page); expect(after.vocabulary).toEqual(before.vocabulary); expect(after.sync_outbox).toEqual(before.sync_outbox);
  expect(after.sync_state).toEqual(before.sync_state); expect(after.sync_batches).toEqual(before.sync_batches);
  const retry = await syncCall(page, 'manual'); expect(retry.ok, retry.error).toBe(true); expect(retry.snapshot!.records[0].notes).toBe('committed local edit');
});
