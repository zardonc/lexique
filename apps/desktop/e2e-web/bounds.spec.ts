import { test, expect } from '@playwright/test';
import { start, stored } from './helpers';
import type { WebRuntimeAdapter } from '../src/web/runtime';

test('vocabulary collection size is independent of the scheduling request limit', async ({ page }) => {
  await start(page);
  const result = await page.evaluate(async () => {
    const path = '/src/web/runtime.ts';
    const { WebRuntimeAdapter } = await import(path) as { WebRuntimeAdapter: new (onStatus: (message: string) => void) => WebRuntimeAdapter };
    const host = new WebRuntimeAdapter(() => {});
    try {
      for (let index = 0; index < 40; index++) await host.adapter.saveVocabulary({ operation: `size-${index}`, headword: `mot${index}`,
        notes: 'a'.repeat(20_000), example_fr: '', example_zh: '', example_sense: null, more_examples: [], id: null, revision: null });
      const records = await host.adapter.listVocabulary('', 'created-asc');
      return { count: records?.length, first: records?.[0].notes.length, last: records?.[39].notes.length, pending: await host.pendingCount() };
    } finally { await host.close(); }
  });
  expect(result).toEqual({ count: 40, first: 20_000, last: 20_000, pending: 40 });
});

test('a note exceeding the existing protocol line bound reports failure without committing', async ({ page }) => {
  await start(page);
  const error = await page.evaluate(async () => {
    const path = '/src/web/runtime.ts';
    const { WebRuntimeAdapter } = await import(path) as { WebRuntimeAdapter: new (onStatus: (message: string) => void) => WebRuntimeAdapter };
    const host = new WebRuntimeAdapter(() => {});
    try {
      await host.adapter.saveVocabulary({ operation: 'large-note', headword: 'école', notes: '', example_fr: '', example_zh: '',
        example_sense: null, more_examples: Array.from({ length: 100 }, () => ({ fr: 'a'.repeat(6000), zh: 'b'.repeat(6000) })), id: null, revision: null });
      return 'unexpected success';
    } catch (cause) { return String(cause); }
    finally { await host.close(); }
  });
  expect(error).toContain('too large to synchronize');
  const rows = await stored(page); expect(rows.vocabulary).toEqual([]); expect(rows.sync_outbox).toEqual([]);
});
