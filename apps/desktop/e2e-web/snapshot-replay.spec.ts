import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import type { LearningSnapshot } from '../src/web/snapshot';
import { start, runtimeCall, stored } from './helpers';

function request(operation: string) {
  return { operation, headword: 'e\u0301cole', notes: 'original', example_fr: '', example_zh: '',
    example_sense: null, more_examples: [], category_ids: [], id: null, revision: null };
}
async function exportLibrary(page: Page) {
  const result = await runtimeCall(page, 'exportLearningSnapshot');
  expect(result.ok, result.detail).toBe(true);
  return result.result as LearningSnapshot;
}
async function restoreLibrary(page: Page, snapshot: LearningSnapshot) {
  const rows = await stored(page);
  const state = rows.metadata.find((row) => (row as { key: string }).key === 'state') as { revision: number };
  const result = await runtimeCall(page, 'restoreLearningSnapshot', JSON.stringify(snapshot), state.revision);
  expect(result.ok, result.detail).toBe(true);
}

test('restored source references without dictionary IDs remain readable and replayable', async ({ page }) => {
  await start(page);
  const original = { ...request('source-reference-save'), headword: 'école', example_source: { dictionary: 'legacy dictionary', version: '1',
    lookup_key: 'école', attribution: null, license: null, source_url: null, license_url: null, sha256: 'a'.repeat(64) } };
  expect((await runtimeCall(page, 'saveVocabulary', original)).ok).toBe(true);
  await restoreLibrary(page, await exportLibrary(page));
  await page.reload();
  const records = await runtimeCall(page, 'listVocabulary', '', 'updated-desc');
  expect(records.ok, records.detail).toBe(true);
  expect(records.result).toHaveLength(1);
  const replay = await runtimeCall(page, 'saveVocabulary', original);
  expect(replay.ok, replay.detail).toBe(true);
  expect(replay.result).toMatchObject({ outcome: 'replayed', record: { id: 1, headword: 'école' } });
  const changed = await runtimeCall(page, 'saveVocabulary', { ...original, example_source: { ...original.example_source, lookup_key: 'e\u0301cole' } });
  expect(changed.ok).toBe(false);
  expect(changed.detail).toContain('different input');
});

test('restored optional-source-free requests replay without adding records or pending work', async ({ page }) => {
  await start(page);
  const original = { ...request('optional-source-free-save'), more_examples: [{ fr: 'une école', zh: '学校' }] };
  expect((await runtimeCall(page, 'saveVocabulary', original)).ok).toBe(true);
  await restoreLibrary(page, await exportLibrary(page));
  const before = await stored(page);
  const replay = await runtimeCall(page, 'saveVocabulary', original);
  expect(replay.ok, replay.detail).toBe(true);
  expect(replay.result).toMatchObject({ outcome: 'replayed', record: { id: 1 } });
  expect((await runtimeCall(page, 'findVocabulary', 'e\u0301cole')).result).toEqual((await runtimeCall(page, 'findVocabulary', 'école')).result);
  const after = await stored(page);
  expect(after.vocabulary).toEqual(before.vocabulary);
  expect(after.sync_outbox).toEqual(before.sync_outbox);
  const changed = await runtimeCall(page, 'saveVocabulary', { ...original, notes: 'changed' });
  expect(changed.ok).toBe(false);
  expect(changed.detail).toContain('different input');
});

test('native decomposed save requests retain their original payload through Web restore and export', async ({ page }) => {
  await start(page);
  expect((await runtimeCall(page, 'saveVocabulary', request('native-roundtrip-save'))).ok).toBe(true);
  const snapshot = await exportLibrary(page);
  const original = { ...snapshot.save_operations[0].request, headword: 'e\u0301cole' };
  const nativeSnapshot = { ...snapshot, save_operations: [{ ...snapshot.save_operations[0], request: original }] };
  await restoreLibrary(page, nativeSnapshot);
  const roundtrip = await exportLibrary(page);
  expect(roundtrip.save_operations[0].request).toEqual(original);
  const replay = await runtimeCall(page, 'saveVocabulary', original);
  expect(replay.ok, replay.detail).toBe(true);
  expect(replay.result).toMatchObject({ outcome: 'replayed', record: { id: 1, headword: 'école' } });
});
