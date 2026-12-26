import { JsonEntry } from './wasm';
import type { VocabularyRecord, SaveRequest, SaveResult } from '../platform/vocabulary';
import type { GrammarRecord, GrammarSaveRequest, GrammarCardRequest, GrammarSaveResult, LearningCategory } from '../platform/notes';
import type { RateRequest, ReviewSettings, ReviewCard, ReviewProgress } from '../platform/runtime';
import type { ReviewScope } from '../platform/review-scope';
import type { Write, StoreName } from './database';
import { readStores } from './database';
import type { LearningCore } from './wasm';

export function wireCard(card: ReviewProgress['card']) {
  return { ...card, last_review_at: card.last_review_at === null ? null : String(card.last_review_at), due_at: card.due_at === null ? null : String(card.due_at) };
}

export interface WebContext { readonly db: IDBDatabase; readonly core: LearningCore; readonly changed: () => void;
  readonly listening?: { readonly canQueue: () => boolean; readonly canRate: (id: number) => boolean; readonly cancel: () => void } }

export interface Identity {
  readonly key: string; readonly local_id: number;
  readonly entity: { readonly entity_kind: 'vocabulary' | 'grammar' | 'category' | 'card'; readonly sync_id: string;
    readonly generation: string; readonly parent_op_id: string | null };
}
export interface LocalState { readonly key: 'state'; readonly revision: number; readonly records: number; readonly cards: number; readonly categories: number;
  readonly cleanup_pending?: boolean;
  readonly rating_order?: number; readonly undo_blocked?: boolean }
export interface SyncState { readonly key: 'local'; readonly dataset_id: string; readonly replica_id: string; readonly epoch: number; readonly next_seq: string }
export interface StoredCard extends ReviewCard { readonly vocabulary_id: number; readonly revision: number;
  readonly card: ReviewProgress['card'] }
export interface StoredRating {
  readonly key: string; readonly request: RateRequest & { readonly now: number }; readonly result: Scheduled;
  readonly before_state: ReviewProgress['card']; readonly learning_day: string; readonly quota: 'new' | 'review' | 'none';
  readonly active: boolean; readonly undone: boolean; readonly order: number; readonly sync_record: Oplog;
  readonly undo_operation?: string; readonly undo_record?: Oplog;
  readonly projected_revision?: number;
}
export interface Scheduled { readonly card: ReviewProgress['card']; readonly elapsed_days: number; readonly step_seconds: number | null;
  readonly interval_days: number | null; readonly model: unknown; readonly retention_percent: number; readonly timezone_database: string }
export interface RetainedUsage { readonly key: string; readonly learning_day: string; readonly reviewed_at: number; readonly new_cards: number; readonly review_cards: number }
export interface SettingsClock { readonly key: string; readonly hlc_ms: string; readonly hlc_counter: string; readonly replica_id: string }
interface StoredConflict { readonly conflict: { readonly entity: Identity['entity'] }; readonly resolved_by_op: string | null }
export interface SavedOperation { readonly key: string; readonly request: SaveRequest; readonly result: SaveResult }
export interface GrammarOperation { readonly key: string; readonly request: GrammarSaveRequest | GrammarCardRequest; readonly result: GrammarSaveResult }
export interface GrammarExchange { readonly key: string; readonly record_id: number; readonly exchange_id: string }
export interface Membership { readonly key: string; readonly record_kind: 'vocabulary' | 'grammar'; readonly record_id: number; readonly category_id: number }
export interface State {
  readonly local: LocalState; readonly sync: SyncState; readonly records: readonly VocabularyRecord[];
  readonly categories: readonly LearningCategory[]; readonly cards: readonly StoredCard[]; readonly identities: readonly Identity[];
  readonly memberships: readonly Membership[]; readonly saves: readonly SavedOperation[];
  readonly grammar: readonly GrammarRecord[]; readonly grammarSaves: readonly GrammarOperation[];
  readonly grammarExchanges: readonly GrammarExchange[];
  readonly deletedGrammarOperations: readonly string[];
  readonly ratings: readonly StoredRating[]; readonly retained: readonly RetainedUsage[]; readonly paused: readonly number[];
  readonly settings: ReviewSettings; readonly scope: ReviewScope; readonly autoEnroll: boolean; readonly clocks: readonly SettingsClock[];
  readonly lockedCards: readonly number[];
}
export const randomId = () => crypto.randomUUID().replaceAll('-', '');
export const nowSeconds = () => Math.floor(Date.now() / 1000);

export async function readState(db: IDBDatabase, captured?: ReadonlyMap<StoreName, readonly unknown[]>): Promise<State> {
  const rows = captured ?? await readStores(db, ['metadata', 'sync_state', 'vocabulary', 'grammar', 'categories', 'cards', 'ratings', 'retained_usage',
    'sync_settings_clock', 'sync_conflicts', 'sync_identities', 'memberships']);
  const metadata = rows.get('metadata') as readonly { readonly key: string }[];
  return { local: metadata.find((row) => row.key === 'state') as LocalState ?? { key: 'state', revision: 0, records: 0, cards: 0, categories: 0 },
    sync: (rows.get('sync_state') as readonly SyncState[])[0] ?? { key: 'local', dataset_id: randomId(), replica_id: randomId(), epoch: 1, next_seq: '1' },
    records: rows.get('vocabulary') as readonly VocabularyRecord[], categories: rows.get('categories') as readonly LearningCategory[],
    cards: rows.get('cards') as readonly StoredCard[], identities: rows.get('sync_identities') as readonly Identity[],
    memberships: rows.get('memberships') as readonly Membership[], saves: metadata.filter((row) => row.key.startsWith('save:')) as unknown as readonly SavedOperation[],
    grammar: rows.get('grammar') as readonly GrammarRecord[], grammarSaves: metadata.filter((row) => row.key.startsWith('grammar-save:')) as unknown as readonly GrammarOperation[],
    grammarExchanges: metadata.filter((row) => row.key.startsWith('grammar-exchange:')) as unknown as readonly GrammarExchange[],
    deletedGrammarOperations: metadata.filter((row) => row.key.startsWith('deleted-grammar:')).map((row) => row.key.slice('deleted-grammar:'.length)),
    ratings: rows.get('ratings') as readonly StoredRating[], retained: rows.get('retained_usage') as readonly RetainedUsage[],
    paused: metadata.filter((row) => row.key.startsWith('pause:') && (row as unknown as { readonly value: boolean }).value).map((row) => Number(row.key.slice(6))),
    settings: (metadata.find((row) => row.key === 'review_settings') as unknown as { readonly value: ReviewSettings })?.value
      ?? { retention_percent: 80, new_limit: 20, review_limit: 200, new_cards_ignore_review_limit: false },
    scope: (metadata.find((row) => row.key === 'review_scope') as unknown as { readonly value: ReviewScope })?.value ?? { kind: 'all' },
    autoEnroll: (metadata.find((row) => row.key === 'review_auto_enroll') as unknown as { readonly value: boolean })?.value ?? false,
    clocks: rows.get('sync_settings_clock') as readonly SettingsClock[],
    lockedCards: conflictCards(rows.get('sync_conflicts') as readonly StoredConflict[],
      rows.get('sync_identities') as readonly Identity[], rows.get('cards') as readonly StoredCard[]) };
}
function conflictCards(conflicts: readonly StoredConflict[], identities: readonly Identity[], cards: readonly StoredCard[]) {
  const ids = conflicts.filter((row) => row.resolved_by_op === null).map((row) => identities.find((identity) =>
    identity.entity.entity_kind === row.conflict.entity.entity_kind && identity.entity.sync_id === row.conflict.entity.sync_id
    && identity.entity.generation === row.conflict.entity.generation));
  return cards.filter((card) => ids.some((identity) => identity && (identity.entity.entity_kind === 'card'
    ? identity.local_id === card.id : ['vocabulary', 'grammar'].includes(identity.entity.entity_kind) && identity.local_id === card.vocabulary_id))).map((card) => card.id);
}

export function makeIdentity(kind: Identity['entity']['entity_kind'], id: number): Identity {
  return { key: `${kind}:${id}`, local_id: id, entity: { entity_kind: kind, sync_id: randomId(), generation: '1', parent_op_id: null } };
}
export function identityFor(state: State, kind: Identity['entity']['entity_kind'], id: number): Identity {
  const result = state.identities.find((row) => row.key === `${kind}:${id}`);
  if (!result) throw new Error('Committed learning identity is missing');
  return result;
}
export interface Operation { readonly op_type: string; readonly payload: unknown }
export interface Oplog { readonly op_id: string; readonly seq: string; readonly [key: string]: unknown }
export class WriteGroup {
  readonly writes: Write[] = [];
  private seq: bigint;
  private readonly group = randomId();
  private readonly updated = new Map<string, Identity>();
  constructor(private readonly state: State, private readonly core: LearningCore) { this.seq = BigInt(state.sync.next_seq); }
  appendGlobal(operation: Operation): Oplog {
    const record = this.core.call<Oplog>(JsonEntry.buildOperation, { host: { now: nowSeconds(), id: randomId() }, ...this.state.sync,
      key: undefined, next_seq: undefined, seq: String(this.seq++), tx_group_id: this.group, entity: null, operation });
    this.writes.push({ store: 'sync_outbox', value: record }); return record;
  }
  append(identity: Identity, operation: Operation): Identity {
    identity = this.updated.get(identity.key) ?? identity;
    const record = this.core.call<Oplog>(JsonEntry.buildOperation, { host: { now: nowSeconds(), id: randomId() }, ...this.state.sync,
      key: undefined, next_seq: undefined, seq: String(this.seq++), tx_group_id: this.group, entity: identity.entity, operation });
    const updated = { ...identity, entity: { ...identity.entity, parent_op_id: record.op_id } };
    this.updated.set(identity.key, updated);
    this.writes.push({ store: 'sync_outbox', value: record }, { store: 'sync_identities', value: updated });
    return updated;
  }
  finish(local: LocalState) {
    return [...this.writes, { store: 'metadata' as const, value: { ...local, revision: local.revision + 1 } },
      { store: 'sync_state' as const, value: { ...this.state.sync, next_seq: String(this.seq) } }];
  }
}

/** Validate only the affected records; collection size does not consume a scheduling ABI entry. */
export function admit(core: LearningCore, facts: { readonly records: readonly VocabularyRecord[]; readonly categories: readonly LearningCategory[];
  readonly cards?: readonly StoredCard[]; readonly identities: readonly Identity[]; readonly grammar?: readonly GrammarRecord[];
  readonly grammarExchanges?: readonly { readonly record_id: number; readonly exchange_id: string }[] }) {
  const cards = facts.cards ?? [];
  return core.call(JsonEntry.buildSnapshot, { captured_at: nowSeconds(), snapshot: {
    snapshot_version: 6, records: facts.records, categories: facts.categories, save_operations: [],
    cards: cards.map(({ id, kind, vocabulary_id }) => ({ id, kind, vocabulary_id })),
    progress: cards.map(({ id, revision, card }) => ({ card_id: id, revision, card })), ratings: [],
    queue: { context: null, entries: [] }, paused_vocabulary_ids: [], grammar_records: facts.grammar ?? [], grammar_save_operations: [],
    grammar_exchange_identities: facts.grammarExchanges ?? (facts.grammar ?? []).map((record) => ({ record_id: record.id,
      exchange_id: facts.identities.find((identity) => identity.key === `grammar:${record.id}`)!.entity.sync_id })),
    deleted_grammar_operations: [], retained_review_usage: [],
    identities: { records: [...facts.records, ...facts.grammar ?? []].reduce((max, r) => Math.max(max, r.id), 0), cards: cards.reduce((max, c) => Math.max(max, c.id), 0),
      categories: facts.categories.reduce((max, c) => Math.max(max, c.id), 0) },
    sync_learning: { identities: facts.identities.map(({ local_id, entity }) => ({ local_id, entity })), history: [], conflicts: [], aliases: [], tombstones: [], retained_usage: [] },
    preferences: { review: { retention_percent: 80, new_limit: 20, review_limit: 200, new_cards_ignore_review_limit: false },
      review_scope: { kind: 'all' }, auto_enroll: false, vocabulary_sort: 'updated-desc', grammar_sort: 'updated-desc' },
  } });
}
