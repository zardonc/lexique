import type { VocabularyRecord, SaveRequest, SaveResult } from '../platform/vocabulary';
import type { LearningCategory } from '../platform/notes';
import type { ReviewCard, ReviewProgress } from '../platform/runtime';
import type { Write } from './database';
import { readStores } from './database';
import type { LearningCore } from './wasm';

export interface WebContext { readonly db: IDBDatabase; readonly core: LearningCore; readonly changed: () => void }

export interface Identity {
  readonly key: string; readonly local_id: number;
  readonly entity: { readonly entity_kind: 'vocabulary' | 'category' | 'card'; readonly sync_id: string;
    readonly generation: string; readonly parent_op_id: string | null };
}
export interface LocalState { readonly key: 'state'; readonly revision: number; readonly records: number; readonly cards: number; readonly categories: number }
export interface SyncState { readonly key: 'local'; readonly dataset_id: string; readonly replica_id: string; readonly epoch: number; readonly next_seq: string }
export interface StoredCard extends ReviewCard { readonly vocabulary_id: number; readonly revision: number;
  readonly card: ReviewProgress['card'] }
export interface SavedOperation { readonly key: string; readonly request: SaveRequest; readonly result: SaveResult }
export interface Membership { readonly key: string; readonly record_kind: 'vocabulary'; readonly record_id: number; readonly category_id: number }
export interface State {
  readonly local: LocalState; readonly sync: SyncState; readonly records: readonly VocabularyRecord[];
  readonly categories: readonly LearningCategory[]; readonly cards: readonly StoredCard[]; readonly identities: readonly Identity[];
  readonly memberships: readonly Membership[]; readonly saves: readonly SavedOperation[];
}
export const randomId = () => crypto.randomUUID().replaceAll('-', '');
export const nowSeconds = () => Math.floor(Date.now() / 1000);

export async function readState(db: IDBDatabase): Promise<State> {
  const rows = await readStores(db, ['metadata', 'sync_state', 'vocabulary', 'categories', 'cards', 'sync_identities', 'memberships']);
  const metadata = rows.get('metadata') as readonly (LocalState | SavedOperation)[];
  return { local: metadata.find((row) => row.key === 'state') as LocalState ?? { key: 'state', revision: 0, records: 0, cards: 0, categories: 0 },
    sync: (rows.get('sync_state') as readonly SyncState[])[0] ?? { key: 'local', dataset_id: randomId(), replica_id: randomId(), epoch: 1, next_seq: '1' },
    records: rows.get('vocabulary') as readonly VocabularyRecord[], categories: rows.get('categories') as readonly LearningCategory[],
    cards: rows.get('cards') as readonly StoredCard[], identities: rows.get('sync_identities') as readonly Identity[],
    memberships: rows.get('memberships') as readonly Membership[], saves: metadata.filter((row) => row.key.startsWith('save:')) as readonly SavedOperation[] };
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
  append(identity: Identity, operation: Operation): Identity {
    identity = this.updated.get(identity.key) ?? identity;
    const record = this.core.call<Oplog>(12, { host: { now: nowSeconds(), id: randomId() }, ...this.state.sync,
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
  readonly cards?: readonly StoredCard[]; readonly identities: readonly Identity[] }) {
  const cards = facts.cards ?? [];
  return core.call(8, { captured_at: nowSeconds(), snapshot: {
    snapshot_version: 6, records: facts.records, categories: facts.categories, save_operations: [],
    cards: cards.map(({ id, kind, vocabulary_id }) => ({ id, kind, vocabulary_id })),
    progress: cards.map(({ id, revision, card }) => ({ card_id: id, revision, card })), ratings: [],
    queue: { context: null, entries: [] }, paused_vocabulary_ids: [], grammar_records: [], grammar_save_operations: [],
    deleted_grammar_operations: [], retained_review_usage: [],
    identities: { records: facts.records.reduce((max, r) => Math.max(max, r.id), 0), cards: cards.reduce((max, c) => Math.max(max, c.id), 0),
      categories: facts.categories.reduce((max, c) => Math.max(max, c.id), 0) },
    sync_learning: { identities: facts.identities.map(({ local_id, entity }) => ({ local_id, entity })), history: [], conflicts: [], aliases: [], tombstones: [], retained_usage: [] },
    preferences: { review: { retention_percent: 80, new_limit: 20, review_limit: 200, new_cards_ignore_review_limit: false },
      review_scope: { kind: 'all' }, auto_enroll: false, vocabulary_sort: 'updated-desc', grammar_sort: 'updated-desc' },
  } });
}
