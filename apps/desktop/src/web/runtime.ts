import type { RuntimeAdapter } from '../platform/runtime';
import { interfacePreferencesSchema } from '../platform/interface';
import type { InterfacePreferences } from '../platform/interface';
import type { SaveRequest, VocabularySort } from '../platform/vocabulary';
import type { CategoryBulkRequest, GrammarSaveRequest, GrammarCardRequest } from '../platform/notes';
import { deleteDatabase, openDatabase, readStores, commitWrites, countRecords, StalePreparation } from './database';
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
import { BrowserSpeech } from './speech';
import { CloudSync } from './sync';
import { AutomaticSync } from './automatic-sync';
import { deviceDatabase, closeDeviceDatabase, markTemporary, TEMPORARY_SESSION } from './device-session';
import { accountSession, forgetCloudSession, ReloginRequired, AccountUnavailable } from './cloud-auth';
import type { Binding, CloudProvider } from './sync-types';
import { beginLogout, completeLogout, pendingLogout, logoutMessage } from './logout';

const mutations = new Set(['saveVocabulary', 'saveGrammar', 'saveGrammarCard', 'deleteGrammar', 'createCategory', 'renameCategory',
  'deleteCategory', 'bulkClassify', 'addReview', 'rateReview', 'undoReview', 'reviewSettings', 'reviewAutoEnroll', 'reviewPause', 'reviewScope', 'restoreLearningSnapshot']);

export class WebRuntimeAdapter {
  readonly adapter: RuntimeAdapter;
  readonly speech: BrowserSpeech;
  readonly sync: CloudSync;
  private automatic: AutomaticSync | undefined;
  private readonly channel = new BroadcastChannel('lexique-state');
  private readonly listeners = new Set<() => void>();
  private readonly ready: Promise<{ readonly db: IDBDatabase; readonly core: LearningCore }>;
  private readonly database: typeof this.ready;
  blocked = '';
  schemaBlocked = false;
  constructor(private readonly onStatus: (message: string) => void, private readonly onSyncStatus: (message: string) => void = onStatus) {
    window.addEventListener('storage', this.logoutChanged);
    this.database = deviceDatabase((message) => { if (message.includes('isolated') || message.includes('Reload this tab')) this.block(message, !message.includes('isolated')); else onStatus(message); })
      .then(async (db) => { try { if (pendingLogout()) this.block(logoutMessage); return { db, core: await LearningCore.load() }; } catch (cause) { closeDeviceDatabase(db); throw cause; } });
    this.ready = this.database.then(async (value) => { await this.checkAccount(); return value; });
    void this.ready.catch(() => {});
    this.sync = new CloudSync(() => this.context());
    this.speech = new BrowserSpeech((input) => this.preference('browser_speech', input, { enabled: false, voice: null }), () => this.notify());
    this.channel.onmessage = (event) => { if (event.data?.type === 'account-blocked') this.block(event.data.message); else this.notify(); };
    const supported = this.supported();
    this.adapter = new Proxy(supported, { get: (target, key) => key in target ? async (...args: never[]) => {
      if (this.blocked) throw new ReloginRequired(this.blocked);
      const result = await (target[key as keyof typeof target] as (...args: never[]) => unknown)(...args);
      if (mutations.has(String(key))) await this.automatic?.committed();
      return result;
    }
      : async () => { throw new Error(`Web capability is unavailable: ${String(key)}`); } }) as unknown as RuntimeAdapter;
  }
  private notify() { for (const listener of this.listeners) listener(); void this.sync.refresh().catch((cause: unknown) => this.sync.failed(cause)); }
  private changed = () => { this.notify(); this.channel.postMessage({ type: 'committed' }); };
  private async context() { const ready = await this.ready; if (this.blocked) throw new ReloginRequired(this.blocked);
    return { ...ready, changed: this.changed, listening: this.speech }; }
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
      try { const context = await this.context(), result = await rate(context, request);
        if (this.automatic) void queue(context).then((remaining) => {
          if (!remaining.queue.cards.length) this.automatic?.completed();
        }).catch((cause: unknown) => this.sync.failed(cause));
        return result; }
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
    if (!navigator.storage?.persisted) return 'best-effort';
    return await navigator.storage.persisted() ? 'persistent' : 'best-effort';
  }
  async requestPersistence() {
    await this.ready;
    return await navigator.storage?.persist?.() ? 'persistent' : 'best-effort';
  }
  async pendingCount() { return countRecords((await this.ready).db, 'sync_outbox'); }
  async pendingWork() {
    const rows = (await readStores((await this.ready).db, ['sync_outbox'])).get('sync_outbox') as readonly { op_id: string; operation: { op_type: string } }[];
    return { pending: rows.length, ratings: rows.filter((row) => row.operation.op_type === 'card.rate').length,
      signature: rows.map((row) => row.op_id).join(',') };
  }
  private block(message: string, schema = false) {
    if (schema && this.blocked && !this.schemaBlocked) return;
    this.blocked = message; this.schemaBlocked = schema;
    forgetCloudSession(); this.automatic?.close(); this.speech?.cancel(); this.onStatus(message);
  }
  private logoutChanged = () => { if (pendingLogout()) this.block(logoutMessage); };
  async checkAccount(): Promise<boolean> {
    if (this.blocked) throw new ReloginRequired(this.blocked);
    const { db } = await this.database, rows = await readStores(db, ['metadata']);
    const binding = (rows.get('metadata') as { key: string; value: Binding }[]).find((row) => row.key === 'sync_binding')?.value;
    if (!binding) return true;
    if (!navigator.onLine) return false;
    try {
      const session = await accountSession(binding.provider);
      if (binding.provider !== session.provider || binding.account_sub !== session.sub) {
        throw new ReloginRequired('The signed-in account differs from this device library. Protect your data before clearing or switching accounts.');
      }
      return true;
    } catch (cause) {
      if (cause instanceof AccountUnavailable) { this.onSyncStatus(cause.message); return false; }
      const message = String(cause); this.block(message); this.channel.postMessage({ type: 'account-blocked', message }); throw cause;
    }
  }
  async initialize() { await this.ready; }
  async startAutomatic() { this.automatic = new AutomaticSync(this, this.onSyncStatus, () => this.onSyncStatus('')); await this.automatic.start(); }
  async replacementCounts() {
    const { db } = await this.database;
    const [rows, vocabulary, grammar, cards, categories, pending] = await Promise.all([readStores(db, ['metadata']),
      countRecords(db, 'vocabulary'), countRecords(db, 'grammar'), countRecords(db, 'cards'), countRecords(db, 'categories'), countRecords(db, 'sync_outbox')]);
    const revision = (rows.get('metadata') as { key: string; revision?: number }[]).find((row) => row.key === 'state')?.revision ?? 0;
    return { revision, vocabulary, grammar, cards, categories, pending, nonempty: revision > 0 };
  }
  async exportSnapshot() { return exportSnapshot({ ...await this.database, changed: this.changed }); }
  async clearDevice(revision: number, mode: 'clear' | 'logout' | 'temporary') {
    const { db } = await this.database;
    const provider = pendingLogout() ?? await this.authProvider();
    const current = await readState(db);
    if (current.local.revision !== revision) throw new Error('Library changed. Cancel and prepare again.');
    if (mode === 'logout') beginLogout(provider);
    try { await commitWrites(db, revision, [{ store: 'metadata', value: { ...current.local, revision: revision + 1, cleanup_pending: true } }]); }
    catch (cause) { if (mode === 'logout') this.block(logoutMessage); throw cause; }
    const message = 'Device cleanup in progress. Learning data is isolated.';
    this.block(message); this.channel.postMessage({ type: 'account-blocked', message });
    closeDeviceDatabase(db); await deleteDatabase((message) => this.block(message));
    sessionStorage.removeItem(TEMPORARY_SESSION); forgetCloudSession();
    if (mode === 'temporary') { const fresh = await openDatabase(this.onStatus); try { await markTemporary(fresh); } finally { fresh.close(); } }
    if (mode === 'logout') {
      try { await this.finishLogout(provider); }
      catch (cause) { const message = 'Local data cleared. Server sign out failed; retry when online.'; this.block(message); throw new Error(message, { cause }); }
    }
  }
  async authProvider(): Promise<CloudProvider> {
    const rows = (await readStores((await this.database).db, ['metadata'])).get('metadata') as { key: string; value: unknown }[];
    const binding = rows.find((row) => row.key === 'sync_binding')?.value as Binding | undefined;
    return binding?.provider ?? (rows.find((row) => row.key === 'sync_provider')?.value === 'onedrive' ? 'onedrive' : 'google_drive');
  }
  async finishLogout(provider?: CloudProvider) {
    forgetCloudSession();
    if (pendingLogout()) await this.clearPendingLogout();
    provider ??= pendingLogout() ?? undefined;
    if (!provider) { provider = await this.authProvider().catch(() => 'google_drive' as const);
      const { db } = await this.database;
      try { const state = await readState(db); await commitWrites(db, state.local.revision, [{ store: 'sync_upload_sessions', clear: true }]); }
      catch (cause) { if (!(cause instanceof DOMException && cause.name === 'InvalidStateError')) throw cause; }
    }
    const response = await fetch(`/api/auth/${provider}/logout`, { method: 'POST', credentials: 'same-origin', cache: 'no-store',
      headers: { 'x-lexique-csrf': '1' }, redirect: 'error' });
    if (!response.ok) throw new Error(`Server sign out failed (${response.status}).`);
    completeLogout();
  }
  private async clearPendingLogout() {
    const db = await openDatabase(this.onStatus);
    try {
      const state = await readState(db);
      if (state.local.revision > 0 && !state.local.cleanup_pending) throw new Error('Local cleanup needs a new confirmation. Protect your data and clear this device again.');
    } finally { db.close(); }
    closeDeviceDatabase((await this.database).db);
    await deleteDatabase((message) => this.block(message));
    sessionStorage.removeItem(TEMPORARY_SESSION);
  }
  async temporaryMode() { return sessionStorage.getItem(TEMPORARY_SESSION) !== null; }
  async prepareSnapshot(file: File) {
    if (!file.size || file.size > 64 * 1024 * 1024 - 8) throw new Error('Backup must be nonempty and at most 64 MiB');
    return readSnapshot(await this.context(), new Uint8Array(await file.arrayBuffer()));
  }
  async restoreSnapshot(snapshot: LearningSnapshot, revision: number) { await restoreSnapshot(await this.context(), snapshot, revision); }
  async close() { window.removeEventListener('storage', this.logoutChanged); this.automatic?.close(); this.sync.close(); this.speech.close(); this.channel.close(); this.listeners.clear(); closeDeviceDatabase((await this.database).db); }
}
