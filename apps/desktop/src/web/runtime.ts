import type { RuntimeAdapter } from '../platform/runtime';
import { interfacePreferencesSchema } from '../platform/interface';
import type { InterfacePreferences } from '../platform/interface';
import type { SaveRequest, VocabularySort } from '../platform/vocabulary';
import type { CategoryBulkRequest, GrammarSaveRequest, GrammarCardRequest } from '../platform/notes';
import { openDatabase, readStores, commitWrites, countRecords, StalePreparation } from './database';
import { LearningCore } from './wasm';
import { readState } from './state';
import { saveVocabulary, listVocabulary, addReview } from './vocabulary';
import { saveCategory, deleteCategory, bulkClassify } from './categories';
import { saveGrammar, listGrammar, deleteGrammar } from './grammar';
import { availability, rate, queue, undoTarget, undo } from './learning';
import { settings, autoEnroll, pause, scope } from './settings';
import type { RateRequest, ReviewSettings } from '../platform/runtime';
import type { ReviewScope } from '../platform/review-scope';
import { RatingRejected } from '../platform/review-data';
import { exportSnapshot, readSnapshot, restoreSnapshot } from './snapshot';
import type { LearningSnapshot } from './snapshot';
import { STORES } from './database';
import { BrowserSpeech } from './speech';
import { GoogleSync } from './sync';

export class WebRuntimeAdapter {
  readonly adapter: RuntimeAdapter;
  readonly speech: BrowserSpeech;
  readonly sync: GoogleSync;
  private readonly channel = new BroadcastChannel('lexique-state');
  private readonly listeners = new Set<() => void>();
  private readonly ready: Promise<{ readonly db: IDBDatabase; readonly core: LearningCore }>;
  constructor(onStatus: (message: string) => void) {
    this.ready = Promise.all([openDatabase(onStatus), LearningCore.load()]).then(([db, core]) => ({ db, core }));
    this.sync = new GoogleSync(() => this.context());
    this.speech = new BrowserSpeech((input) => this.preference('browser_speech', input, { enabled: false, voice: null }), () => this.notify());
    this.channel.onmessage = () => this.notify();
    const supported = this.supported();
    this.adapter = new Proxy(supported, { get: (target, key) => key in target ? target[key as keyof typeof target]
      : async () => { throw new Error(`Web capability is unavailable: ${String(key)}`); } }) as unknown as RuntimeAdapter;
  }
  private notify() { for (const listener of this.listeners) listener(); void this.sync.refresh().catch((cause: unknown) => this.sync.failed(cause)); }
  private changed = () => { this.notify(); this.channel.postMessage({ type: 'committed' }); };
  private async context() { const ready = await this.ready; return { ...ready, changed: this.changed, listening: this.speech }; }
  private supported() {
    return { findVocabulary: async (headword: string) => {
      const { db } = await this.ready; return (await readState(db)).records.find((r) => r.headword === headword.normalize('NFC')) ?? null;
    }, syncStatus: () => this.sync.status(), onSyncStatus: this.sync.subscribe.bind(this.sync), syncAction: this.sync.action.bind(this.sync),
    exportLearningSnapshot: async () => exportSnapshot(await this.context()),
    restoreLearningSnapshot: async (input: string, revision: number) => { const context = await this.context();
      await restoreSnapshot(context, readSnapshot(context, new TextEncoder().encode(input)), revision); },
    listVocabulary: async (query: string, sort: VocabularySort) => listVocabulary((await this.ready).db, query, sort),
    saveVocabulary: async (input: SaveRequest) => saveVocabulary(await this.context(), input),
    saveGrammar: async (input: GrammarSaveRequest) => saveGrammar(await this.context(), input),
    saveGrammarCard: async (input: GrammarCardRequest) => saveGrammar(await this.context(), input),
    listGrammar: async (query: string, sort: VocabularySort) => listGrammar((await this.ready).db, query, sort),
    getGrammar: async (id: number) => (await readState((await this.ready).db)).grammar.find((row) => row.id === id) ?? null,
    deleteGrammar: async (id: number, revision: number) => deleteGrammar(await this.context(), id, revision),
    grammarSort: (sort?: VocabularySort) => this.preference('grammar_sort', sort, 'updated-desc' as VocabularySort),
    vocabularySort: (sort?: VocabularySort) => this.preference('vocabulary_sort', sort, 'updated-desc' as VocabularySort),
    interfacePreferences: (input?: InterfacePreferences) => this.preference('interface', input && interfacePreferencesSchema.parse(input), { locale: 'zh', theme: 'neo_ink' } as InterfacePreferences),
    learningCategories: async () => (await readState((await this.ready).db)).categories,
    createCategory: async (name: string) => saveCategory(await this.context(), null, name),
    renameCategory: async (id: number, name: string) => saveCategory(await this.context(), id, name),
    deleteCategory: async (id: number) => deleteCategory(await this.context(), id),
    bulkClassify: async (request: CategoryBulkRequest) => bulkClassify(await this.context(), request),
    addReview: async (id: number) => addReview(await this.context(), id),
    reviewCards: async (id: number) => (await readState((await this.ready).db)).cards.filter((c) => c.vocabulary_id === id).map(({ id, kind }) => ({ id, kind })),
    reviewSettings: async (input?: ReviewSettings) => settings(await this.context(), input),
    reviewAutoEnroll: async (enabled?: boolean) => autoEnroll(await this.context(), enabled),
    reviewPause: async (id: number, paused?: boolean) => pause(await this.context(), id, paused),
    reviewScope: async (input?: ReviewScope) => scope(await this.context(), input),
    reviewQueue: async (skipped?: readonly number[]) => queue(await this.context(), skipped),
    reviewProgress: async (id: number) => {
      const card = (await readState((await this.ready).db)).cards.find((row) => row.id === id);
      if (!card) throw new Error('Review card not found'); return { revision: card.revision, card: card.card };
    },
    reviewAvailability: async (id: number) => availability(await this.context(), id),
    rateReview: async (request: RateRequest) => {
      try { return await rate(await this.context(), request); }
      catch (cause) { if (cause instanceof RatingRejected && cause.code === 'conflict') this.notify(); throw cause; }
    },
    undoTarget: async () => undoTarget(await readState((await this.ready).db)),
    undoReview: async (operation: string, ratingOperation: string) => undo(await this.context(), operation, ratingOperation),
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
  async pendingCount() { return countRecords((await this.ready).db, 'sync_outbox'); }
  async replacementCounts() {
    const rows = await readStores((await this.ready).db, STORES), state = await readState((await this.ready).db, rows);
    return { revision: state.local.revision, vocabulary: state.records.length, grammar: state.grammar.length,
      cards: state.cards.length, categories: state.categories.length, pending: rows.get('sync_outbox')!.length,
      nonempty: state.local.revision > 0 };
  }
  async exportSnapshot() { return exportSnapshot(await this.context()); }
  async prepareSnapshot(file: File) {
    if (!file.size || file.size > 64 * 1024 * 1024 - 8) throw new Error('Backup must be nonempty and at most 64 MiB');
    return readSnapshot(await this.context(), new Uint8Array(await file.arrayBuffer()));
  }
  async restoreSnapshot(snapshot: LearningSnapshot, revision: number) { await restoreSnapshot(await this.context(), snapshot, revision); }
  async close() { this.sync.close(); this.speech.close(); this.channel.close(); this.listeners.clear(); (await this.ready).db.close(); }
}
