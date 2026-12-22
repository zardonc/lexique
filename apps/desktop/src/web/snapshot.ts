import type { GrammarRecord, GrammarSaveRequest, GrammarCardRequest, LearningCategory } from '../platform/notes';
import type { VocabularyRecord, SaveRequest, VocabularySort } from '../platform/vocabulary';
import type { ReviewSettings, ReviewProgress } from '../platform/runtime';
import type { ReviewScope } from '../platform/review-scope';
import type { Identity, Oplog, StoredRating, State, WebContext, RetainedUsage, Scheduled } from './state';
import { makeIdentity, nowSeconds, randomId, readState } from './state';
import { STORES, readStores, commitWrites } from './database';
import type { StoreName, Write } from './database';
import { canonicalJson } from './vocabulary';
import { TEMPORARY_SESSION } from './device-session';

type CardState = ReviewProgress['card'];
interface HistoryPayload { readonly op_id: string;
  readonly replica_id: string; readonly seq: string; readonly card_sync_id: string; readonly parent_op_id: string | null;
  readonly active: boolean; readonly rating?: unknown; readonly undo?: unknown }
interface History { readonly local_operation: string; readonly record: { readonly record_type: 'rating' | 'undo'; readonly payload: HistoryPayload } }
interface Rating { readonly sequence: number; readonly operation: string; readonly card_id: number; readonly request: StoredRating['request'];
  readonly before_state: CardState; readonly result: Scheduled; readonly reviewed_at: number; readonly learning_day: string;
  readonly quota: StoredRating['quota']; readonly queue_before: unknown; readonly undo_operation: string | null; readonly undo_queue_rebuilt: boolean }
interface Saved<T> { readonly operation: string; readonly request: T; readonly outcome: string; readonly record_id: number }
export interface LearningSnapshot {
  readonly snapshot_version: number; readonly records: readonly VocabularyRecord[]; readonly grammar_records: readonly GrammarRecord[];
  readonly cards: readonly { readonly id: number; readonly kind: 'recognition' | 'listening' | 'grammar'; readonly vocabulary_id: number }[];
  readonly progress: readonly { readonly card_id: number; readonly revision: number; readonly card: CardState }[];
  readonly ratings: readonly Rating[]; readonly save_operations: readonly Saved<SaveRequest>[];
  readonly grammar_save_operations: readonly Saved<GrammarSaveRequest | GrammarCardRequest>[];
  readonly grammar_exchange_identities: readonly { readonly record_id: number; readonly exchange_id: string }[];
  readonly categories: readonly LearningCategory[]; readonly deleted_grammar_operations: readonly string[];
  readonly retained_review_usage: readonly Omit<RetainedUsage, 'key'>[]; readonly paused_vocabulary_ids: readonly number[];
  readonly identities: { readonly records: number; readonly cards: number; readonly categories: number } | null;
  readonly preferences: { readonly review: ReviewSettings; readonly review_scope: ReviewScope; readonly auto_enroll: boolean;
    readonly vocabulary_sort: VocabularySort; readonly grammar_sort: VocabularySort; readonly undo_blocked: boolean;
    readonly speech: unknown; readonly conjugation: unknown };
  readonly sync_learning: { readonly identities: readonly Omit<Identity, 'key'>[]; readonly history: readonly History[];
    readonly conflicts: readonly unknown[]; readonly aliases: readonly unknown[]; readonly tombstones: readonly unknown[]; readonly retained_usage: readonly unknown[] } | null;
  readonly [key: string]: unknown;
}
function withoutKey(row: unknown) { return Object.fromEntries(Object.entries(row as Record<string, unknown>).filter(([key]) => key !== 'key')); }
interface Metadata { readonly key: string; readonly value?: unknown; readonly rating?: StoredRating; readonly history?: History; readonly history_order?: number }
const wireCard = (card: CardState) => ({ ...card, last_review_at: card.last_review_at === null ? null : String(card.last_review_at), due_at: card.due_at === null ? null : String(card.due_at) });
function history(row: StoredRating): History[] {
  const convert = (record: Oplog, type: 'rating' | 'undo', operation: string): History => {
    const entity = record.entity as Identity['entity'], payload = (record.operation as { readonly payload: unknown }).payload;
    return { local_operation: operation, record: { record_type: type, payload: { op_id: record.op_id, replica_id: String(record.replica_id), seq: record.seq,
      card_sync_id: entity.sync_id, parent_op_id: entity.parent_op_id, active: type === 'rating' ? row.active && !row.undone : row.active, [type]: payload } } };
  };
  return [convert(row.sync_record, 'rating', row.key), ...row.undo_record && row.undo_operation ? [convert(row.undo_record, 'undo', row.undo_operation)] : []];
}
function saved<T>(rows: readonly { readonly request: T & { readonly operation: string }; readonly result: { readonly outcome: string; readonly record: { readonly id: number } } }[]): Saved<T>[] {
  return rows.map(({ request, result }) => ({ operation: request.operation, request, outcome: result.outcome, record_id: result.record.id }));
}
export async function exportSnapshot(context: WebContext, captured?: ReadonlyMap<StoreName, readonly unknown[]>): Promise<LearningSnapshot> {
  const rows = captured ?? await readStores(context.db, STORES), state = await readState(context.db, rows), metadata = rows.get('metadata') as readonly Metadata[];
  const all = [...state.ratings, ...metadata.flatMap((row) => row.rating ? [row.rating] : [])].sort((a, b) => a.order - b.order);
  const histories = new Map([...metadata].sort((a, b) => (a.history_order ?? 0) - (b.history_order ?? 0)).flatMap((row) => row.history ? [[row.history.record.payload.op_id, row.history] as const] : []));
  for (const row of all) for (const item of history(row)) histories.set(item.record.payload.op_id, item);
  const preference = (key: string, fallback: string) => metadata.find((row) => row.key === key)?.value ?? fallback;
  return context.core.call(8, { captured_at: nowSeconds(), snapshot: { ...metadata.find((row) => row.key === 'snapshot_extras')?.value as object,
    snapshot_version: 6, records: state.records,
    grammar_records: state.grammar, categories: state.categories, cards: state.cards.map(({ id, vocabulary_id, kind }) => ({ id, vocabulary_id, kind })),
    progress: state.cards.map(({ id, revision, card }) => ({ card_id: id, revision, card })),
    ratings: all.filter((row) => state.cards.some((card) => card.id === row.request.card_id)).map((row) => ({ sequence: row.order,
      operation: row.key, card_id: row.request.card_id, request: row.request, before_state: row.before_state, result: row.result,
      reviewed_at: row.request.now, learning_day: row.learning_day, quota: row.quota, queue_before: (row as StoredRating & { readonly queue_before?: unknown }).queue_before ?? null,
      undo_operation: row.undo_operation ?? null, undo_queue_rebuilt: (row as StoredRating & { readonly undo_queue_rebuilt?: boolean }).undo_queue_rebuilt ?? false })),
    save_operations: saved(state.saves), grammar_save_operations: saved(state.grammarSaves),
    grammar_exchange_identities: state.grammarExchanges.map(({ record_id, exchange_id }) => ({ record_id, exchange_id })),
    deleted_grammar_operations: state.deletedGrammarOperations,
    retained_review_usage: state.retained.map(({ learning_day, reviewed_at, new_cards, review_cards }) => ({ learning_day, reviewed_at, new_cards, review_cards })),
    queue: { context: null, entries: [] }, paused_vocabulary_ids: state.paused,
    identities: { records: state.local.records, cards: state.local.cards, categories: state.local.categories },
    preferences: { ...metadata.find((row) => row.key === 'snapshot_preferences')?.value as object, review: state.settings, review_scope: state.scope, auto_enroll: state.autoEnroll,
      vocabulary_sort: preference('vocabulary_sort', 'updated-desc'), grammar_sort: preference('grammar_sort', 'updated-desc'), undo_blocked: state.local.undo_blocked ?? false },
    sync_learning: { identities: state.identities.map(({ local_id, entity }) => ({ local_id, entity })), history: [...histories.values()],
      conflicts: rows.get('sync_conflicts')!.map(withoutKey),
      aliases: metadata.filter((row) => row.key.startsWith('alias:')).map((row) => row.value),
      tombstones: rows.get('sync_tombstones')!.map(withoutKey),
      retained_usage: [...state.retained.flatMap((row) => (row as RetainedUsage & { readonly sync_usage?: unknown }).sync_usage ? [(row as RetainedUsage & { readonly sync_usage: unknown }).sync_usage] : []),
        ...metadata.filter((row) => row.key.startsWith('sync-usage:')).map((row) => row.value)] } } });
}
export function readSnapshot(context: WebContext, bytes: Uint8Array): LearningSnapshot {
  const input = new Uint8Array(bytes.length + 8); new DataView(input.buffer).setBigInt64(0, BigInt(nowSeconds()), true); input.set(bytes, 8);
  return context.core.bytes(14, input);
}
function legacyHistory(state: State, rating: Rating, { identity, original }: { readonly identity: Identity; readonly original?: Oplog }): StoredRating {
  const op = original ?? { op_id: randomId(), seq: '0', replica_id: state.sync.replica_id, entity: identity.entity,
    operation: { op_type: 'card.rate', payload: { rating: rating.request.rating, reviewed_at: String(rating.reviewed_at), timezone: rating.request.timezone,
      learning_day: rating.learning_day, quota: rating.quota, before_state: wireCard(rating.before_state), result: { ...rating.result, card: wireCard(rating.result.card) } } } };
  return { key: rating.operation, request: rating.request, result: rating.result, before_state: rating.before_state, learning_day: rating.learning_day,
    quota: rating.quota, order: rating.sequence, active: true, undone: rating.undo_operation !== null, sync_record: op,
    ...rating.undo_operation && !rating.undo_operation.startsWith('sync-inactive:') ? { undo_operation: rating.undo_operation, undo_record: { ...op, op_id: randomId(), operation: { op_type: 'card.undo',
      payload: { rating_op_id: op.op_id, restored_state: wireCard(rating.before_state), undone_at: String(rating.reviewed_at) } } } } : {} };
}
function ratingRow(state: State, rating: Rating, { identities, histories }: { readonly identities: readonly Identity[]; readonly histories: readonly History[] }): StoredRating {
  const identity = identities.find((row) => row.key === `card:${rating.card_id}`)!;
  const original = histories.find((row) => row.local_operation === rating.operation && row.record.record_type === 'rating');
  const undo = histories.find((row) => row.local_operation === rating.undo_operation && row.record.record_type === 'undo');
  const oplog = (item: History): Oplog => ({ op_id: item.record.payload.op_id, seq: item.record.payload.seq, replica_id: item.record.payload.replica_id,
    entity: { ...identity.entity, sync_id: item.record.payload.card_sync_id, parent_op_id: item.record.payload.parent_op_id }, operation: { op_type: `card.${item.record.record_type === 'rating' ? 'rate' : 'undo'}`,
      payload: item.record.payload.rating ?? item.record.payload.undo } });
  const legacy = legacyHistory(state, rating, { identity, original: original ? oplog(original) : undefined });
  return { ...legacy, active: original ? original.record.payload.active || undo?.record.payload.active === true : true,
    sync_record: original ? oplog(original) : legacy.sync_record,
    ...rating.undo_operation ? { undo_operation: rating.undo_operation, ...undo ? { undo_record: oplog(undo) } : {} } : {} };
}
type Put = (store: StoreName, value: unknown) => void;
function snapshotIdentities(snapshot: LearningSnapshot): Identity[] {
  return snapshot.sync_learning?.identities.map(({ local_id, entity }) => ({ key: `${entity.entity_kind}:${local_id}`, local_id, entity }))
    ?? [...snapshot.records.map((row) => makeIdentity('vocabulary', row.id)), ...snapshot.grammar_records.map((row) => makeIdentity('grammar', row.id)),
      ...snapshot.cards.map((row) => makeIdentity('card', row.id)), ...snapshot.categories.map((row) => makeIdentity('category', row.id))];
}
function installRecords(snapshot: LearningSnapshot, put: Put) {
  for (const record of snapshot.records) put('vocabulary', { ...record, headword: record.headword.normalize('NFC') });
  for (const record of snapshot.grammar_records) put('grammar', record);
  for (const record of snapshot.categories) put('categories', record);
  installMemberships(snapshot, put);
  installCards(snapshot, put);
}
function installMemberships(snapshot: LearningSnapshot, put: Put) {
  for (const record of [...snapshot.records, ...snapshot.grammar_records]) for (const id of record.category_ids ?? []) put('memberships', {
    key: `${'headword' in record ? 'vocabulary' : 'grammar'}:${record.id}:${id}`, record_kind: 'headword' in record ? 'vocabulary' : 'grammar', record_id: record.id, category_id: id });
}
function installCards(snapshot: LearningSnapshot, put: Put) {
  for (const card of snapshot.cards) { const progress = snapshot.progress.find((row) => row.card_id === card.id);
    put('cards', { ...card, revision: progress?.revision ?? 0, card: progress?.card ?? { phase: 'new', memory: null, last_review_at: null, due_at: null } }); }
}
function installOperations(snapshot: LearningSnapshot, put: Put) {
  for (const item of snapshot.save_operations) put('metadata', { key: `save:${item.operation}`, request: { ...item.request, headword: item.request.headword.normalize('NFC'), category_ids: item.request.category_ids ?? [] },
    result: { outcome: item.outcome, record: snapshot.records.find((row) => row.id === item.record_id)! } });
  for (const item of snapshot.grammar_save_operations) put('metadata', { key: `grammar-save:${item.operation}`, request: item.request,
    result: { outcome: item.outcome, record: snapshot.grammar_records.find((row) => row.id === item.record_id)! } });
  for (const item of snapshot.grammar_exchange_identities) put('metadata', { key: `grammar-exchange:${item.record_id}`, ...item });
  for (const operation of snapshot.deleted_grammar_operations) put('metadata', { key: `deleted-grammar:${operation}` });
}
function installHistory(snapshot: LearningSnapshot, state: State, { put, identities, projected = false }: { readonly put: Put; readonly identities: readonly Identity[]; readonly projected?: boolean }) {
  const histories = snapshot.sync_learning?.history ?? [];
  for (const [index, item] of histories.entries()) put('metadata', { key: `sync-history:${item.record.payload.op_id}`, history: item, history_order: index });
  for (const item of snapshot.ratings) { const progress = snapshot.progress.find((row) => row.card_id === item.card_id);
    put('ratings', { ...ratingRow(state, item, { identities, histories }), queue_before: item.queue_before, undo_queue_rebuilt: item.undo_queue_rebuilt,
      ...projected && progress && canonicalJson(progress.card) === canonicalJson(item.result.card) ? { projected_revision: progress.revision } : {} }); }
  snapshot.retained_review_usage.forEach((row, index) => put('retained_usage', { key: `restored:${index}`, ...row }));
  installSyncMetadata(snapshot, put);
}
function installSyncMetadata(snapshot: LearningSnapshot, put: Put) {
  for (const [index, row] of (snapshot.sync_learning?.retained_usage ?? []).entries()) put('metadata', { key: `sync-usage:${index}`, value: row });
  for (const [index, row] of (snapshot.sync_learning?.aliases ?? []).entries()) put('metadata', { key: `alias:${index}`, value: row });
  installConflicts(snapshot, put);
}
function installConflicts(snapshot: LearningSnapshot, put: Put) {
  for (const [index, row] of (snapshot.sync_learning?.tombstones ?? []).entries()) put('sync_tombstones', { key: `restored:${index}`, ...(row as object) });
  for (const [index, row] of (snapshot.sync_learning?.conflicts ?? []).entries()) put('sync_conflicts', { key: `restored:${index}`, ...(row as object) });
}
function installPreferences(snapshot: LearningSnapshot, { put, replica }: { readonly put: Put; readonly replica: string }) {
  const meta = (key: string, value: unknown) => put('metadata', { key, value });
  for (const id of snapshot.paused_vocabulary_ids) meta(`pause:${id}`, true);
  meta('review_settings', snapshot.preferences.review); meta('review_scope', snapshot.preferences.review_scope);
  meta('review_auto_enroll', snapshot.preferences.auto_enroll); meta('vocabulary_sort', snapshot.preferences.vocabulary_sort); meta('grammar_sort', snapshot.preferences.grammar_sort);
  meta('snapshot_preferences', { speech: snapshot.preferences.speech, conjugation: snapshot.preferences.conjugation });
  meta('snapshot_extras', Object.fromEntries(['batches', 'speech_sources', 'speech_owners', 'speech_tasks', 'audio_versions', 'audio_selections',
    'audio_imports', 'legacy_audio', 'audio_operations', 'audio_publications', 'audio_repairs', 'dictionary_catalog'].map((key) => [key, snapshot[key]])));
  for (const key of ['retention_percent', 'new_limit', 'review_limit', 'new_cards_ignore_review_limit', 'review_auto_enroll']) put('sync_settings_clock', { key, hlc_ms: '0', hlc_counter: '0', replica_id: replica });
}
function watermarks(snapshot: LearningSnapshot) {
  return snapshot.identities ?? { records: [...snapshot.records, ...snapshot.grammar_records].reduce((max, row) => Math.max(max, row.id), 0),
    cards: snapshot.cards.reduce((max, row) => Math.max(max, row.id), 0), categories: snapshot.categories.reduce((max, row) => Math.max(max, row.id), 0) };
}
export async function restoreSnapshot(context: WebContext, snapshot: LearningSnapshot, expectedRevision: number): Promise<void> {
  const state = await readState(context.db), replica = randomId(), writes: Write[] = STORES.filter((store) => store !== 'metadata').map((store) => ({ store, clear: true }));
  const old = (await readStores(context.db, ['metadata'])).get('metadata') as readonly Metadata[];
  for (const row of old) if (!['interface', 'browser_speech', TEMPORARY_SESSION].includes(row.key)) writes.push({ store: 'metadata', remove: row.key });
  const put: Put = (store, value) => { writes.push({ store, value }); }, identities = snapshotIdentities(snapshot);
  for (const identity of identities) put('sync_identities', identity);
  for (const record of snapshot.grammar_records) if (!snapshot.grammar_exchange_identities.some((item) => item.record_id === record.id)) put('metadata', {
    key: `grammar-exchange:${record.id}`, record_id: record.id, exchange_id: identities.find((identity) => identity.key === `grammar:${record.id}`)!.entity.sync_id });
  installRecords(snapshot, put); installOperations(snapshot, put); installHistory(snapshot, { ...state, sync: { ...state.sync, replica_id: replica } }, { put, identities }); installPreferences(snapshot, { put, replica });
  put('metadata', { key: 'state', ...watermarks(snapshot), revision: expectedRevision + 1, rating_order: snapshot.ratings.reduce((max, row) => Math.max(max, row.sequence), 0), undo_blocked: snapshot.preferences.undo_blocked });
  put('sync_state', { key: 'local', dataset_id: randomId(), replica_id: replica, epoch: 1, next_seq: '1' });
  await commitWrites(context.db, expectedRevision, writes); context.listening?.cancel(); context.changed();
}

/** Sync installs one admitted view while preserving transport, outbox and local preferences. */
export async function installSyncedSnapshot(context: WebContext, snapshot: LearningSnapshot, options: {
  readonly revision: number; readonly sync: State['sync']; readonly extra: readonly Write[]; readonly replace?: boolean;
}): Promise<void> {
  const admitted = context.core.call<LearningSnapshot>(8, { captured_at: nowSeconds(), snapshot }), state = await readState(context.db);
  const stores = ['vocabulary', 'grammar', 'categories', 'memberships', 'cards', 'ratings', 'retained_usage', 'sync_identities', 'sync_tombstones', 'sync_conflicts', 'sync_settings_clock'] as const;
  const writes: Write[] = stores.map((store) => ({ store, clear: true })), old = (await readStores(context.db, ['metadata'])).get('metadata') as readonly Metadata[];
  const prefixes = ['save:', 'grammar-save:', 'grammar-exchange:', 'deleted-grammar:', 'history:', 'sync-history:', 'alias:', 'sync-usage:', 'pause:'];
  for (const row of old) if (prefixes.some((prefix) => row.key.startsWith(prefix))) writes.push({ store: 'metadata', remove: row.key });
  const put: Put = (store, value) => { writes.push({ store, value }); }, identities = snapshotIdentities(admitted);
  for (const identity of identities) put('sync_identities', identity);
  installRecords(admitted, put); installOperations(admitted, put); installHistory(admitted, state, { put, identities, projected: true });
  installPreferences(admitted, { put, replica: options.sync.replica_id });
  if (!options.replace) for (const clock of state.clocks) put('sync_settings_clock', clock);
  put('metadata', { key: 'state', ...watermarks(admitted), revision: options.revision + 1,
    rating_order: admitted.ratings.reduce((max, row) => Math.max(max, row.sequence), 0), undo_blocked: admitted.preferences.undo_blocked });
  put('sync_state', options.sync);
  if (options.replace) for (const store of ['sync_outbox', 'sync_batches', 'sync_applied_ops', 'sync_remote_frontiers', 'sync_upload_sessions'] as const) writes.push({ store, clear: true });
  writes.push(...options.extra); await commitWrites(context.db, options.revision, writes);
  if (options.replace) context.listening?.cancel(); context.changed();
}
