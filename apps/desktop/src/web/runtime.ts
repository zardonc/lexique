import type { RuntimeAdapter } from '../platform/runtime';
import { interfacePreferencesSchema } from '../platform/interface';
import type { InterfacePreferences } from '../platform/interface';
import type { SaveRequest, VocabularySort } from '../platform/vocabulary';
import type { CategoryBulkRequest } from '../platform/notes';
import { openDatabase, readStores, commitWrites, StalePreparation } from './database';
import { LearningCore } from './wasm';
import { readState } from './state';
import { saveVocabulary, listVocabulary, addReview } from './vocabulary';
import { saveCategory, deleteCategory, bulkClassify } from './categories';

export class WebRuntimeAdapter {
  readonly adapter: RuntimeAdapter;
  private readonly channel = new BroadcastChannel('lexique-state');
  private readonly listeners = new Set<() => void>();
  private readonly ready: Promise<{ readonly db: IDBDatabase; readonly core: LearningCore }>;
  constructor(onStatus: (message: string) => void) {
    this.ready = Promise.all([openDatabase(onStatus), LearningCore.load()]).then(([db, core]) => ({ db, core }));
    this.channel.onmessage = () => this.notify();
    const supported = this.supported();
    this.adapter = new Proxy(supported, { get: (target, key) => key in target ? target[key as keyof typeof target]
      : async () => { throw new Error(`Web capability is unavailable: ${String(key)}`); } }) as unknown as RuntimeAdapter;
  }
  private notify() { for (const listener of this.listeners) listener(); }
  private changed = () => { this.notify(); this.channel.postMessage({ type: 'committed' }); };
  private async context() { const ready = await this.ready; return { ...ready, changed: this.changed }; }
  private supported() {
    return { findVocabulary: async (headword: string) => {
      const { db } = await this.ready; return (await readState(db)).records.find((r) => r.headword === headword.normalize('NFC')) ?? null;
    }, listVocabulary: async (query: string, sort: VocabularySort) => listVocabulary((await this.ready).db, query, sort),
    saveVocabulary: async (input: SaveRequest) => saveVocabulary(await this.context(), input),
    vocabularySort: (sort?: VocabularySort) => this.preference('vocabulary_sort', sort, 'updated-desc' as VocabularySort),
    interfacePreferences: (input?: InterfacePreferences) => this.preference('interface', input && interfacePreferencesSchema.parse(input), { locale: 'zh', theme: 'neo_ink' } as InterfacePreferences),
    learningCategories: async () => (await readState((await this.ready).db)).categories,
    createCategory: async (name: string) => saveCategory(await this.context(), null, name),
    renameCategory: async (id: number, name: string) => saveCategory(await this.context(), id, name),
    deleteCategory: async (id: number) => deleteCategory(await this.context(), id),
    bulkClassify: async (request: CategoryBulkRequest) => bulkClassify(await this.context(), request),
    addReview: async (id: number) => addReview(await this.context(), id),
    reviewCards: async (id: number) => (await readState((await this.ready).db)).cards.filter((c) => c.vocabulary_id === id).map(({ id, kind }) => ({ id, kind })),
    onReviewChanged: async (callback: () => void) => { this.listeners.add(callback); return () => { this.listeners.delete(callback); }; },
    lookupFrequency: async () => null, lookupCefr: async () => null, cachedSpeech: async () => null,
    cefrLookup: async () => null,
    };
  }
  private async preference<T>(key: string, input: T | undefined, fallback: T): Promise<T> {
    const { db } = await this.ready;
    for (let attempt = 0; attempt < 4; attempt++) {
      const state = await readState(db), rows = await readStores(db, ['metadata']);
      if (input === undefined) return ((rows.get('metadata') as readonly { readonly key: string; readonly value: T }[]).find((r) => r.key === key)?.value) ?? fallback;
      try { await commitWrites(db, state.local.revision, [{ store: 'metadata', value: { key, value: input } },
        { store: 'metadata', value: { ...state.local, revision: state.local.revision + 1 } }]); this.changed(); return input; }
      catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
    }
    throw new Error('Interface preference could not commit');
  }
  async storageStatus() {
    await this.ready;
    if (!navigator.storage?.persist) return 'best-effort';
    return await navigator.storage.persist() ? 'persistent' : 'best-effort';
  }
  async pendingCount() { return (await readStores((await this.ready).db, ['sync_outbox'])).get('sync_outbox')!.length; }
  async close() { this.channel.close(); this.listeners.clear(); (await this.ready).db.close(); }
}
