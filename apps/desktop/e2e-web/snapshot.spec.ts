import { test, expect, chromium } from '@playwright/test';
import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { start, create, save, runtimeCall, grammar, stored, failWrite } from './helpers';

test('exports the complete portable library and restores its stable cards with a new replica', async ({ page }) => {
  await start(page); await create(page, 'cafe\u0301'); await save(page);
  expect((await runtimeCall(page, 'addReview', 1)).ok).toBe(true);
  const exported = await runtimeCall(page, 'exportLearningSnapshot');
  expect(exported.ok, exported.detail).toBe(true);
  const snapshot = exported.result as { snapshot_version: number; records: { headword: string }[]; cards: { id: number }[] };
  expect(snapshot.snapshot_version).toBe(6); expect(snapshot.records[0].headword).toBe('café');
  expect(snapshot.cards).toHaveLength(2);
  const restored = await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(snapshot), 3);
  expect(restored.ok, restored.detail).toBe(true);
  expect((await runtimeCall(page, 'findVocabulary', 'cafe\u0301')).result).toMatchObject({ id: 1, headword: 'café' });
  expect((await runtimeCall(page, 'reviewCards', 1)).result).toEqual([{ id: 1, kind: 'recognition' }, { id: 2, kind: 'listening' }]);
});

test('restores original grammar ratings, latest undo, categories and saved-operation replay', async ({ page }) => {
  await start(page); await grammar(page, 'Articles');
  expect((await runtimeCall(page, 'createCategory', 'Grammaire')).ok).toBe(true);
  const request = { operation: 'original-rating', card_id: 1, expected_revision: 0, rating: 'good', timezone: 'UTC' };
  expect((await runtimeCall(page, 'rateReview', request)).ok).toBe(true);
  const before = await stored(page), exported = await runtimeCall(page, 'exportLearningSnapshot');
  expect(exported.ok, exported.detail).toBe(true);
  const snapshot = exported.result as { ratings: unknown[]; sync_learning: { history: unknown[] } };
  expect(snapshot.ratings).toHaveLength(1); expect(snapshot.sync_learning.history).toHaveLength(1);
  const wire = snapshot.sync_learning.history[0] as { record: { payload: { card_sync_id: string } } }, alias = 'f'.repeat(32);
  const learning = snapshot.sync_learning as typeof snapshot.sync_learning & { aliases: unknown[] };
  learning.aliases = [{ entity_kind: 'card', alias_sync_id: alias, canonical_sync_id: wire.record.payload.card_sync_id, generation: '1' }];
  wire.record.payload.card_sync_id = alias;
  const revision = (before.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number }).revision;
  expect((await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(snapshot), revision)).ok).toBe(true);
  const after = await stored(page);
  expect(after.sync_state[0]).toMatchObject({ next_seq: '1' }); expect(after.sync_state[0]).not.toEqual(before.sync_state[0]);
  expect(after.sync_outbox).toHaveLength(0);
  const restoredSnapshot = await runtimeCall(page, 'exportLearningSnapshot'); expect(restoredSnapshot.ok, restoredSnapshot.detail).toBe(true);
  expect((restoredSnapshot.result as typeof snapshot).sync_learning.history).toEqual(snapshot.sync_learning.history);
  expect((await runtimeCall(page, 'undoTarget')).result).toBe('original-rating');
  expect((await runtimeCall(page, 'undoReview', 'restored-undo', 'original-rating')).ok).toBe(true);
  expect((await runtimeCall(page, 'reviewProgress', 1)).result).toMatchObject({ revision: 2, card: { phase: 'new' } });
  const saved = snapshot as unknown as { grammar_save_operations: { request: unknown }[] };
  expect((await runtimeCall(page, 'saveGrammar', saved.grammar_save_operations[0].request)).result).toMatchObject({ outcome: 'replayed' });
  expect((await runtimeCall(page, 'exportLearningSnapshot')).ok).toBe(true);
});

test('failed admission and strict replacement preserve both learning records and outbox', async ({ page }) => {
  await start(page); await create(page, 'destination'); await save(page);
  const exported = await runtimeCall(page, 'exportLearningSnapshot'), before = await stored(page);
  const revision = (before.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number }).revision;
  expect((await runtimeCall(page, 'restoreLearningSnapshot', '{broken', revision)).ok).toBe(false);
  expect((await runtimeCall(page, 'restoreLearningSnapshot', '[]', revision)).ok).toBe(false);
  expect((await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify({ ...exported.result as object, snapshot_version: 7 }), revision)).ok).toBe(false);
  expect(await stored(page)).toEqual(before);
  for (const fault of ['abort', 'quota', 'unwritable'] as const) {
    await failWrite(page, fault, 'vocabulary');
    expect((await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(exported.result), revision)).ok).toBe(false);
    expect(await stored(page)).toEqual(before);
  }
});

test('legacy nonempty grammar snapshot seeds portable history and supports undo after restore', async ({ page }) => {
  await start(page); await grammar(page, 'Legacy');
  expect((await runtimeCall(page, 'rateReview', { operation: 'legacy-rating', card_id: 1, expected_revision: 0, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
  const exported = await runtimeCall(page, 'exportLearningSnapshot'); expect(exported.ok, exported.detail).toBe(true);
  const snapshot = { ...exported.result as Record<string, unknown>, snapshot_version: 5 };
  delete snapshot.sync_learning;
  const rows = await stored(page), revision = (rows.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number }).revision;
  expect((await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(snapshot), revision)).ok).toBe(true);
  expect((await runtimeCall(page, 'undoTarget')).result).toBe('legacy-rating');
  const seeded = await runtimeCall(page, 'exportLearningSnapshot'); expect(seeded.ok, seeded.detail).toBe(true);
  expect((seeded.result as Record<string, unknown>).ratings).toEqual(snapshot.ratings);
  expect((await runtimeCall(page, 'undoReview', 'legacy-undo', 'legacy-rating')).ok).toBe(true);
  const undone = await runtimeCall(page, 'exportLearningSnapshot'); expect(undone.ok, undone.detail).toBe(true);
  expect((undone.result as { sync_learning: { history: unknown[] } }).sync_learning.history).toHaveLength(2);
});

test('restored Unicode records and duplicate grammar titles remain editable with original single-level undo', async ({ page }) => {
  await start(page); await create(page, 'café'); await save(page);
  await grammar(page, 'Articles'); await grammar(page, 'Articles');
  expect((await runtimeCall(page, 'createCategory', 'Syntax')).ok).toBe(true);
  expect((await runtimeCall(page, 'bulkClassify', { record_kind: 'grammar', ids: [2, 3], category_id: 1, action: 'add' })).ok).toBe(true);
  for (const [operation, card_id] of [['z-first', 1], ['a-last', 2]] as const) {
    expect((await runtimeCall(page, 'rateReview', { operation, card_id, expected_revision: 0, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
  }
  expect((await runtimeCall(page, 'undoReview', 'last-undo', 'a-last')).ok).toBe(true);
  const exported = await runtimeCall(page, 'exportLearningSnapshot'); expect(exported.ok, exported.detail).toBe(true);
  const snapshot = exported.result as { records: { headword: string }[]; ratings: unknown[]; sync_learning: { history: unknown[] }; save_operations: { request: Record<string, unknown> }[] };
  snapshot.records[0].headword = 'cafe\u0301'; snapshot.save_operations[0].request.headword = 'cafe\u0301';
  const rows = await stored(page), revision = (rows.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number }).revision;
  expect((await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(snapshot), revision)).ok).toBe(true);
  expect((await runtimeCall(page, 'undoTarget')).result).toBeNull();
  expect((await runtimeCall(page, 'saveVocabulary', snapshot.save_operations[0].request)).result).toMatchObject({ outcome: 'replayed' });
  const word = (await runtimeCall(page, 'findVocabulary', 'cafe\u0301')).result as { id: number; revision: number };
  expect(word).toMatchObject({ id: 1, headword: 'café' });
  expect((await runtimeCall(page, 'saveVocabulary', { ...snapshot.save_operations[0].request, operation: 'after-restore-edit', id: word.id, revision: word.revision, notes: 'edited after restore' })).result).toMatchObject({ outcome: 'updated' });
  expect((await runtimeCall(page, 'listGrammar', 'Articles', 'updated-desc')).result).toMatchObject([{ category_ids: [1] }, { category_ids: [1] }]);
  const again = await runtimeCall(page, 'exportLearningSnapshot'); expect(again.ok, again.detail).toBe(true);
  expect((again.result as typeof snapshot).ratings).toEqual(snapshot.ratings);
  expect((again.result as typeof snapshot).sync_learning.history).toEqual(snapshot.sync_learning.history);
  expect((await runtimeCall(page, 'rateReview', { operation: 'new-after-restore', card_id: 2, expected_revision: 2, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
  expect((await runtimeCall(page, 'undoTarget')).result).toBe('new-after-restore');
});

test('real JSON download and nonempty overwrite cancel, acknowledgment and backup continuation', async ({ page }) => {
  await start(page); await create(page, 'source'); await save(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const download = page.waitForEvent('download'); await page.getByRole('button', { name: 'Download JSON backup', exact: true }).click();
  const file = await download; await file.saveAs(test.info().outputPath('web-learning.json'));
  const before = await stored(page);
  await page.getByLabel('Restore JSON or desktop backup', { exact: true }).setInputFiles(test.info().outputPath('web-learning.json'));
  const dialog = page.getByRole('dialog'); await expect(dialog).toContainText('Pending operations: 1');
  await expect(dialog.getByRole('button', { name: 'Overwrite without backup' })).toBeDisabled();
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click(); expect(await stored(page)).toEqual(before);
  await page.getByLabel('Restore JSON or desktop backup', { exact: true }).setInputFiles(test.info().outputPath('web-learning.json'));
  const backup = page.waitForEvent('download'); await dialog.getByRole('button', { name: 'Download backup and continue' }).click();
  await (await backup).saveAs(test.info().outputPath('before-overwrite.json'));
  await dialog.getByRole('button', { name: 'I saved the downloaded backup — continue' }).click();
  await expect(page.getByText('Library restored', { exact: true })).toBeVisible();
  expect((await stored(page)).sync_outbox).toHaveLength(0);
});

test('restoring learning keeps device interface and browser speech preferences out of the download', async ({ page }) => {
  await start(page); await create(page, 'local'); await save(page);
  expect((await runtimeCall(page, 'interfacePreferences', { locale: 'en', theme: 'gray_eink' })).ok).toBe(true);
  const prepared = await page.evaluate(async () => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter } = await import(path);
    const host = new WebRuntimeAdapter(() => {});
    try { await host.speech.choose({ enabled: false, voice: 'device-only-voice' });
      return { snapshot: await host.exportSnapshot(), counts: await host.replacementCounts() };
    } finally { await host.close(); }
  });
  expect(JSON.stringify(prepared.snapshot)).not.toContain('device-only-voice');
  expect(JSON.stringify(prepared.snapshot)).not.toContain('browser_speech');
  expect((await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(prepared.snapshot), prepared.counts.revision)).ok).toBe(true);
  expect((await runtimeCall(page, 'interfacePreferences')).result).toEqual({ locale: 'en', theme: 'gray_eink' });
  expect((await stored(page)).metadata.find((row) => (row as { key: string }).key === 'browser_speech')).toMatchObject({ value: { enabled: false, voice: 'device-only-voice' } });
});

test('restoring an admitted snapshot keeps the original rating identity when seeding a missing undo history', async ({ page }) => {
  await start(page); await grammar(page, 'Historical undo');
  expect((await runtimeCall(page, 'rateReview', { operation: 'historical-rating', card_id: 1, expected_revision: 0, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
  expect((await runtimeCall(page, 'undoReview', 'historical-undo', 'historical-rating')).ok).toBe(true);
  const exported = await runtimeCall(page, 'exportLearningSnapshot'); expect(exported.ok, exported.detail).toBe(true);
  const snapshot = exported.result as { sync_learning: { history: { local_operation: string; record: { record_type: string; payload: { op_id: string; undo?: { rating_op_id: string } } } }[] } };
  snapshot.sync_learning.history = snapshot.sync_learning.history.filter((item) => item.record.record_type === 'rating');
  const original = snapshot.sync_learning.history[0], rows = await stored(page);
  const revision = (rows.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number }).revision;
  const restored = await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(snapshot), revision);
  expect(restored.ok, restored.detail).toBe(true);
  const reexport = await runtimeCall(page, 'exportLearningSnapshot'); expect(reexport.ok, reexport.detail).toBe(true);
  const history = (reexport.result as typeof snapshot).sync_learning.history;
  expect(history[0]).toEqual(original);
  expect(history[1]).toMatchObject({ local_operation: 'historical-undo', record: { payload: { undo: { rating_op_id: original.record.payload.op_id } } } });
  expect((await runtimeCall(page, 'undoTarget')).result).toBeNull();
});

test('deleted grammar retains history, consumed quota, watermarks and save barriers through restore', async ({ page }) => {
  await start(page); await grammar(page, 'Deleted');
  expect((await runtimeCall(page, 'rateReview', { operation: 'deleted-rating', card_id: 1, expected_revision: 0, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
  const original = await runtimeCall(page, 'exportLearningSnapshot');
  const note = (original.result as { grammar_records: { id: number; revision: number }[] }).grammar_records[0];
  expect((await runtimeCall(page, 'deleteGrammar', note.id, note.revision)).ok).toBe(true);
  const exported = await runtimeCall(page, 'exportLearningSnapshot'); expect(exported.ok, exported.detail).toBe(true);
  const snapshot = exported.result as { grammar_records: unknown[]; ratings: unknown[]; sync_learning: { history: unknown[]; retained_usage: unknown[] } };
  expect(snapshot.grammar_records).toHaveLength(0); expect(snapshot.ratings).toHaveLength(0);
  expect(snapshot.sync_learning.history).toHaveLength(1); expect(snapshot.sync_learning.retained_usage).toHaveLength(1);
  const rows = await stored(page), revision = (rows.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number }).revision;
  expect((await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(snapshot), revision)).ok).toBe(true);
  const replay = (original.result as { grammar_save_operations: { request: unknown }[] }).grammar_save_operations[0].request;
  expect((await runtimeCall(page, 'saveGrammar', replay)).ok).toBe(false);
  const reexport = await runtimeCall(page, 'exportLearningSnapshot'); expect(reexport.ok, reexport.detail).toBe(true);
  expect((reexport.result as typeof snapshot).sync_learning.retained_usage).toHaveLength(1);
  expect((await runtimeCall(page, 'undoTarget')).result).toBeNull();
});

test('browser JSON download enters real native preview and recoverable switch, desktop ZIP returns to browser', async ({ baseURL }) => {
  test.setTimeout(60_000);
  test.skip(!process.env.LEXIQUE_SNAPSHOT_NATIVE_EXECUTABLE, 'Native executable must be precompiled separately');
  const profile = test.info().outputPath('exchange-profile'), options = { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH, headless: true, timezoneId: 'UTC' };
  const first = await chromium.launchPersistentContext(profile, options), page = await first.newPage();
  try {
  await page.goto(baseURL!); await page.getByLabel('Language', { exact: true }).selectOption('en');
  await create(page, 'école'); await save(page); await runtimeCall(page, 'addReview', 1);
  await grammar(page, 'Articles');
  await runtimeCall(page, 'rateReview', { operation: 'exchange-rating', card_id: 3, expected_revision: 0, rating: 'good', timezone: 'UTC' });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const downloading = page.waitForEvent('download'); await page.getByRole('button', { name: 'Download JSON backup', exact: true }).click();
  const json = test.info().outputPath('browser-native.json'), zip = test.info().outputPath('desktop.lexique-backup');
  await (await downloading).saveAs(json);
  const native = spawnSync(process.env.LEXIQUE_SNAPSHOT_NATIVE_EXECUTABLE!, ['recovery_tests::browser_snapshot_exchange_fixture', '--exact', '--ignored', '--nocapture'], {
    env: { ...process.env, LEXIQUE_SNAPSHOT_INPUT: json, LEXIQUE_SNAPSHOT_OUTPUT: zip }, encoding: 'utf8', timeout: 60_000, windowsHide: true,
  });
  writeFileSync(test.info().outputPath('native-exchange.log'), native.stdout + native.stderr); expect(native.status, native.stderr + native.stdout).toBe(0);
  await page.getByLabel('Restore JSON or desktop backup', { exact: true }).setInputFiles(zip);
  await expect(page.getByRole('dialog')).toBeVisible();
  const dialog = page.getByRole('dialog'); await dialog.getByRole('checkbox').check();
  await dialog.getByRole('button', { name: 'Overwrite without backup' }).click();
  await expect(page.getByText('Library restored', { exact: true })).toBeVisible();
  expect((await runtimeCall(page, 'findVocabulary', 'e\u0301cole')).result).toMatchObject({ headword: 'école' });
  expect((await runtimeCall(page, 'undoTarget')).result).toBe('exchange-rating');
  const browser = first.browser()!, session = await browser.newBrowserCDPSession();
  const disconnected = new Promise<void>((done) => browser.once('disconnected', done));
  void session.send('Browser.crash').catch(() => {}); await disconnected;
  } finally { await first.close().catch(() => {}); }
  const second = await chromium.launchPersistentContext(profile, options);
  try { const reopened = await second.newPage(); await reopened.goto(baseURL!);
    expect((await runtimeCall(reopened, 'findVocabulary', 'e\u0301cole')).result).toMatchObject({ headword: 'école' });
    expect((await runtimeCall(reopened, 'undoTarget')).result).toBe('exchange-rating');
    expect((await runtimeCall(reopened, 'undoReview', 'exchange-undo', 'exchange-rating')).ok).toBe(true);
    expect((await runtimeCall(reopened, 'exportLearningSnapshot')).ok).toBe(true);
  } finally { await second.close(); }
});
