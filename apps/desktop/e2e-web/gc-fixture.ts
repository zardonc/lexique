import { expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import type { WebContext } from '../src/web/state';
import type { Binding } from '../src/web/sync-types';
import type * as DatabaseModule from '../src/web/database';
import type * as WasmModule from '../src/web/wasm';
import type * as BatchesModule from '../src/web/sync-batches';
import type * as GoogleModule from '../src/web/google-drive';
import type * as GraphModule from '../src/web/onedrive';
import type * as MemberModule from '../src/web/sync-membership';
import type * as GcModule from '../src/web/sync-gc';
import type * as StateModule from '../src/web/state';
import type * as SnapshotModule from '../src/web/snapshot';
import type * as SyncSnapshotModule from '../src/web/sync-snapshot';
import { grammar, runtimeCall } from './helpers';
import { GoogleFixture, syncCall, rateRecognition } from './google-fixture';
import type { GraphFixture } from './onedrive-fixture';

export async function gcCall(page: Page, action: 'checkpoint' | 'collect' | 'wire') {
  return page.evaluate(async (action) => {
    const database = '/src/web/database.ts', wasm = '/src/web/wasm.ts', batches = '/src/web/sync-batches.ts', gc = '/src/web/sync-gc.ts',
      google = '/src/web/google-drive.ts', graph = '/src/web/onedrive.ts', member = '/src/web/sync-membership.ts';
    const { openDatabase, readStores } = await import(database) as typeof DatabaseModule;
    const { LearningCore } = await import(wasm) as typeof WasmModule;
    const { metadata, checkpoint, frontier } = await import(batches) as typeof BatchesModule;
    const context: WebContext = { db: await openDatabase(() => {}), core: await LearningCore.load(), changed: () => {} };
    try {
      const binding = metadata<Binding>(await readStores(context.db, ['metadata']), 'sync_binding')!;
      if (action === 'wire') {
        const statePath = '/src/web/state.ts', snapshotPath = '/src/web/snapshot.ts', syncSnapshotPath = '/src/web/sync-snapshot.ts', vocabularyPath = '/src/web/vocabulary.ts';
        const { readState } = await import(statePath) as typeof StateModule, { exportSnapshot } = await import(snapshotPath) as typeof SnapshotModule;
        const { wireSnapshot } = await import(syncSnapshotPath) as typeof SyncSnapshotModule;
        const { canonicalJson } = await import(vocabularyPath) as { canonicalJson: (value: unknown) => string };
        const captured = await readStores(context.db, [...context.db.objectStoreNames] as DatabaseModule.StoreName[]), state = await readState(context.db, captured);
        const wire = wireSnapshot(await exportSnapshot(context, captured), state, binding).map((r) => canonicalJson(r)).sort();
        return { ok: true, report: null, wire, frontier: Object.fromEntries(Object.entries(frontier(captured)).filter(([, s]) => BigInt(s) > 0n).sort()) };
      }
      const { GoogleDrive } = await import(google) as typeof GoogleModule;
      const { OneDrive } = await import(graph) as typeof GraphModule;
      const drive = binding.provider === 'google_drive' ? new GoogleDrive(context, binding.account_sub) : new OneDrive(context, binding.account_sub);
      if (action === 'checkpoint') { await checkpoint(context, drive, binding); const { acknowledge } = await import(member) as typeof MemberModule; await acknowledge(context, drive, binding); }
      const { collect } = await import(gc) as typeof GcModule;
      return { ok: true, report: action === 'collect' ? await collect(context, drive, binding) : null, wire: null, frontier: null };
    } catch (cause) { return { ok: false, error: String(cause), report: null, wire: null, frontier: null }; }
    finally { context.db.close(); }
  }, action);
}

export async function retainedHistory(page: Page) {
  expect((await runtimeCall(page, 'addReview', 1)).ok).toBe(true);
  await rateRecognition(page, 'good', 'gc-rating');
  expect((await runtimeCall(page, 'undoReview', 'gc-undo', 'gc-rating')).ok).toBe(true);
  await rateRecognition(page, 'good', 'gc-after-undo');
  await grammar(page, 'Le passé composé'); await grammar(page, 'Temporary grammar');
  const deleted = (await syncCall(page, 'snapshot')).snapshot!.grammar_records.find((r) => r.title === 'Temporary grammar')!;
  expect((await runtimeCall(page, 'rateReview', { operation: 'gc-deleted-rating', card_id: deleted.card!.id,
    expected_revision: 0, rating: 'good', timezone: 'UTC' })).ok).toBe(true);
  expect((await runtimeCall(page, 'deleteGrammar', deleted.id, deleted.revision)).ok).toBe(true);
  expect((await syncCall(page, 'manual')).ok).toBe(true);
}

export function activeFiles(drive: GoogleFixture | GraphFixture) {
  return drive instanceof GoogleFixture ? [...drive.files.values()].filter((f) => !f.trashed).map((f) => ({ path: drive.path(f), text: f.bytes ?? '' })) :
    [...drive.files.values()].filter((f) => !f.deleted).map((f) => ({ path: drive.path(f), text: f.bytes.toString('utf8') }));
}
