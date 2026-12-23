import { test, expect } from '@playwright/test';
import { start, create, save, runtimeCall } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';

for (const [remaining, uncategorized, expected] of [
  [false, false, { kind: 'needs_selection' }],
  [true, false, { kind: 'vocabulary', category_ids: [2], include_uncategorized: false }],
  [false, true, { kind: 'vocabulary', category_ids: [], include_uncategorized: true }],
] as const) {
  test(`remote category deletion preserves review scope: remaining=${remaining}, uncategorized=${uncategorized}`, async ({ page, browser }) => {
    test.setTimeout(90_000);
    const drive = new GoogleFixture(); await drive.attach(page); await start(page);
    expect((await runtimeCall(page, 'createCategory', 'Selected category')).ok).toBe(true);
    if (remaining) expect((await runtimeCall(page, 'createCategory', 'Remaining category')).ok).toBe(true);
    await create(page, 'bonjour'); await save(page);
    expect((await runtimeCall(page, 'addReview', 1)).ok).toBe(true);
    expect((await syncCall(page, 'create')).ok).toBe(true);
    const scope = { kind: 'vocabulary', category_ids: remaining ? [1, 2] : [1], include_uncategorized: uncategorized };
    expect((await runtimeCall(page, 'reviewScope', scope)).ok).toBe(true);
    const context = await browser.newContext(); await drive.attach(context);
    try {
      const other = await context.newPage(); await start(other);
      expect((await syncCall(other, 'merge')).ok).toBe(true);
      expect((await runtimeCall(other, 'deleteCategory', 1)).ok).toBe(true);
      expect((await syncCall(other, 'manual')).ok).toBe(true);
      const pulled = await syncCall(page, 'manual');
      expect(pulled.ok, pulled.error).toBe(true);
      expect(pulled.snapshot?.categories.map((row) => row.name)).toEqual(remaining ? ['Remaining category'] : []);
      expect(pulled.snapshot?.preferences.review_scope).toEqual(expected);
      expect(pulled.snapshot?.records.map((row) => row.headword)).toEqual(['bonjour']);
      expect(pulled.snapshot?.cards).toHaveLength(2);
      expect(pulled.snapshot?.progress.every((row) => row.card.phase === 'new')).toBe(true);
      const repeated = await syncCall(page, 'manual');
      expect(repeated.ok, repeated.error).toBe(true);
      expect(repeated.snapshot?.preferences.review_scope).toEqual(expected);
    } finally { await context.close(); }
  });
}
