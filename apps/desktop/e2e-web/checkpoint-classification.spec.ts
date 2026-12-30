import { test, expect } from '@playwright/test';
import { start, runtimeCall } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';

function request(operation: string, headword: string, category_ids: number[]) {
  return { operation, headword, notes: '', example_fr: '', example_zh: '', example_sense: null,
    more_examples: [], category_ids, id: null, revision: null };
}

for (const provider of ['google_drive', 'onedrive'] as const) {
  test(`${provider} first Merge retains disconnected membership removals in the published checkpoint`, async ({ page, browser }) => {
    const cloud = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    await cloud.attach(page); await start(page);
    expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
    expect((await runtimeCall(page, 'createCategory', 'Removed membership')).ok).toBe(true);
    expect((await runtimeCall(page, 'createCategory', 'Retained membership')).ok).toBe(true);
    const original = request('categorized-save', 'bonjour', [1, 2]);
    expect((await runtimeCall(page, 'saveVocabulary', original)).ok).toBe(true);
    expect((await runtimeCall(page, 'saveVocabulary', request('unchanged-save', 'salut', [1]))).ok).toBe(true);
    const created = await syncCall(page, 'create');
    expect(created.ok, created.error).toBe(true);
    expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
    const record = created.snapshot!.records.find(row => row.headword === 'bonjour')!;
    expect((await runtimeCall(page, 'saveVocabulary', { ...original, operation: 'remove-membership',
      id: record.id, revision: record.revision, category_ids: [2] })).ok).toBe(true);
    const before = await syncCall(page, 'snapshot');
    expect(before.snapshot!.records.find(row => row.headword === 'bonjour')!.category_ids).toEqual([2]);
    const merged = await syncCall(page, 'merge');
    expect(merged.ok, merged.error).toBe(true);
    expect(merged.snapshot!.records.find(row => row.headword === 'bonjour')!.category_ids).toEqual([2]);
    expect(merged.snapshot!.records.find(row => row.headword === 'salut')!.category_ids).toEqual([1]);
    const manual = await syncCall(page, 'manual');
    expect(manual.ok, manual.error).toBe(true);
    expect(manual.snapshot!.records.find(row => row.headword === 'bonjour')!.category_ids).toEqual([2]);
    expect(manual.view!.pending).toBe(0);
    const readerContext = await browser.newContext();
    try {
      await cloud.attach(readerContext);
      const reader = await readerContext.newPage(); await start(reader);
      expect((await runtimeCall(reader, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
      const reopened = await syncCall(reader, 'merge');
      expect(reopened.ok, reopened.error).toBe(true);
      expect(reopened.snapshot!.records.find(row => row.headword === 'bonjour')!.category_ids).toEqual([2]);
      expect(reopened.snapshot!.records.find(row => row.headword === 'salut')!.category_ids).toEqual([1]);
    } finally { await readerContext.close(); }
  });

  test(`${provider} first Merge retains disconnected category deletion and its membership cleanup`, async ({ page, browser }) => {
    const cloud = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    await cloud.attach(page); await start(page);
    expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
    expect((await runtimeCall(page, 'createCategory', 'Deleted category')).ok).toBe(true);
    expect((await runtimeCall(page, 'createCategory', 'Kept category')).ok).toBe(true);
    expect((await runtimeCall(page, 'saveVocabulary', request('categorized-save', 'bonjour', [1, 2]))).ok).toBe(true);
    expect((await runtimeCall(page, 'reviewScope', { kind: 'vocabulary', category_ids: [1, 2], include_uncategorized: false })).ok).toBe(true);
    const created = await syncCall(page, 'create');
    expect(created.ok, created.error).toBe(true);
    expect((await runtimeCall(page, 'syncAction', { action: 'disconnect' })).ok).toBe(true);
    expect((await runtimeCall(page, 'deleteCategory', 1)).ok).toBe(true);
    const merged = await syncCall(page, 'merge');
    expect(merged.ok, merged.error).toBe(true);
    expect(merged.snapshot!.categories.map(row => row.name)).toEqual(['Kept category']);
    expect(merged.snapshot!.records[0].category_ids).toEqual([2]);
    expect(merged.snapshot!.preferences.review_scope).toEqual({ kind: 'vocabulary', category_ids: [2], include_uncategorized: false });
    expect(merged.snapshot!.sync_learning!.tombstones).toHaveLength(1);
    expect(merged.view!.pending).toBe(0);
    const readerContext = await browser.newContext();
    try {
      await cloud.attach(readerContext);
      const reader = await readerContext.newPage(); await start(reader);
      expect((await runtimeCall(reader, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
      const reopened = await syncCall(reader, 'merge');
      expect(reopened.ok, reopened.error).toBe(true);
      expect(reopened.snapshot!.categories.map(row => row.name)).toEqual(['Kept category']);
      expect(reopened.snapshot!.records[0].category_ids).toEqual([reopened.snapshot!.categories[0].id]);
      expect(reopened.snapshot!.sync_learning!.tombstones).toHaveLength(1);
    } finally { await readerContext.close(); }
  });
}
