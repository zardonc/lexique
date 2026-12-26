import { JsonEntry } from './wasm';
import type { LearningSnapshot } from './snapshot';
import type { Identity, State } from './state';
import type { LearningCore } from './wasm';
import type { Binding, Entity, WireRecord, HistoryRecord } from './sync-types';
import { categoryNameKey } from '../platform/notes';
import { recordSchema } from '../platform/vocabulary';
import { canonicalJson } from './vocabulary';
import { wireCard } from './state';

export interface LearningRow { readonly entity: Entity; readonly content: Record<string, unknown>; readonly review_paused?: boolean }
export interface WireCard { readonly entity: Entity; readonly record: { readonly record_kind: 'vocabulary' | 'grammar'; readonly record_sync_id: string; readonly card_kind: 'recognition' | 'listening' | 'grammar' };
  readonly question: string | null; readonly answer: string | null; readonly paused: boolean; readonly progress: { readonly last_review_at: string | null; readonly due_at: string | null; readonly [key: string]: unknown } | null }
export const payload = <T>(row: WireRecord): T => row.payload as T;
export function entityOf(row: WireRecord): Entity | undefined {
  return ['vocabulary', 'grammar', 'category', 'card'].includes(row.record_type) ? (row.payload as { entity?: Entity }).entity : undefined;
}
export const entityKey = (entity: Pick<Entity, 'entity_kind' | 'sync_id'>) => `${entity.entity_kind}:${entity.sync_id}`;
const record = (record_type: string, payload: unknown): WireRecord => ({ record_type, payload: payload as WireRecord['payload'] });

export function wireSnapshot(snapshot: LearningSnapshot, state: State, binding: Binding): WireRecord[] {
  const identity = identityLookup(snapshot);
  const rows: WireRecord[] = [];
  for (const row of snapshot.records) rows.push(record('vocabulary', { entity: identity('vocabulary', row.id), review_paused: snapshot.paused_vocabulary_ids.includes(row.id),
    content: vocabularyContent(row) }));
  for (const row of snapshot.grammar_records) rows.push(record('grammar', { entity: identity('grammar', row.id), review_paused: snapshot.paused_vocabulary_ids.includes(row.id),
    content: { title: row.title, body: row.body, created_at: String(row.created_at), updated_at: String(row.updated_at) } }));
  for (const row of snapshot.categories) rows.push(record('category', { entity: identity('category', row.id), content: { name: row.name, name_key: categoryNameKey(row.name) } }));
  rows.push(...wireMemberships(snapshot, identity), ...wireCards(snapshot, identity));
  appendHistory(rows, snapshot); appendSettings(rows, state, binding);
  return rows;
}
type IdentityLookup = (kind: Entity['entity_kind'], id: number) => Entity;
function identityLookup(snapshot: LearningSnapshot): IdentityLookup {
  const identities = snapshot.sync_learning?.identities ?? [];
  return (kind, id) => { const found = identities.find((row) => row.entity.entity_kind === kind && row.local_id === id);
    if (!found) throw new Error('Snapshot has no stable entity identity'); return found.entity; };
}
function wireMemberships(snapshot: LearningSnapshot, identity: IdentityLookup) {
  const rows: WireRecord[] = [];
  for (const row of [...snapshot.records, ...snapshot.grammar_records]) for (const category of row.category_ids ?? []) rows.push(record('membership', {
    record_kind: 'headword' in row ? 'vocabulary' : 'grammar', record_sync_id: identity('headword' in row ? 'vocabulary' : 'grammar', row.id).sync_id,
    category_sync_id: identity('category', category).sync_id, present: true }));
  return rows;
}
function wireCards(snapshot: LearningSnapshot, identity: IdentityLookup) {
  return snapshot.cards.map((row) => record('card', { entity: identity('card', row.id), record: { record_kind: row.kind === 'grammar' ? 'grammar' : 'vocabulary',
    record_sync_id: identity(row.kind === 'grammar' ? 'grammar' : 'vocabulary', row.vocabulary_id).sync_id, card_kind: row.kind },
    question: snapshot.grammar_records.find((note) => note.card?.id === row.id)?.card?.question ?? null,
    answer: snapshot.grammar_records.find((note) => note.card?.id === row.id)?.card?.answer ?? null,
    paused: snapshot.paused_vocabulary_ids.includes(row.vocabulary_id), progress: wireCard(snapshot.progress.find((p) => p.card_id === row.id)!.card) }));
}
export function vocabularyContent(row: LearningSnapshot['records'][number]): Record<string, unknown> {
  return { headword: row.headword, reference: row.reference, digest: row.digest, notes: row.notes, example_fr: row.example_fr, example_zh: row.example_zh,
    example_sense: row.example_sense, more_examples: row.more_examples, example_source: row.example_source ?? null, import_source: row.import_source ?? null,
    created_at: String(row.created_at), updated_at: String(row.updated_at) };
}
function appendHistory(rows: WireRecord[], snapshot: LearningSnapshot) {
  const sync = snapshot.sync_learning ?? { identities: [], history: [], conflicts: [], aliases: [], tombstones: [], retained_usage: [] };
  for (const item of sync.history) rows.push(record(item.record.record_type, item.record.payload));
  for (const item of sync.conflicts) if ((item as { resolved_by_op: string | null }).resolved_by_op === null) rows.push(record('conflict', (item as { conflict: unknown }).conflict));
  for (const item of sync.aliases) rows.push(record('identity_alias', item));
  for (const item of sync.tombstones) rows.push(record('sync_tombstone', item));
  for (const item of sync.retained_usage) rows.push(record('retained_review_usage', item));
  for (const item of snapshot.deleted_grammar_operations) rows.push(record('deleted_grammar_operation', item));
}
function appendSettings(rows: WireRecord[], state: State, binding: Binding) {
  const values: Record<string, unknown> = { ...state.settings, review_auto_enroll: state.autoEnroll };
  for (const [key, value] of Object.entries(values)) {
    const current = state.clocks.find((row) => row.key === key);
    rows.push(record('settings', { setting: { key, value }, clock: current ? { hlc_ms: current.hlc_ms, hlc_counter: current.hlc_counter, replica_id: current.replica_id }
      : { hlc_ms: '0', hlc_counter: '0', replica_id: binding.dataset_id } }));
  }
}
export function localCard(card: WireCard['progress']): LearningSnapshot['progress'][number]['card'] {
  return { ...card, last_review_at: card?.last_review_at === null ? null : Number(card?.last_review_at), due_at: card?.due_at === null ? null : Number(card?.due_at) } as LearningSnapshot['progress'][number]['card'];
}
interface Projection { readonly ids: readonly Omit<Identity, 'key'>[]; readonly id: (entity: Entity) => number; readonly rows: readonly WireRecord[]; readonly prior: LearningSnapshot }
function identities(rows: readonly WireRecord[], prior: LearningSnapshot) {
  const ids: Omit<Identity, 'key'>[] = [], marks = { ...prior.identities ?? { records: 0, cards: 0, categories: 0 } };
  for (const row of rows) {
    const entity = entityOf(row); if (!entity) continue;
    const previous = previousIdentity(entity, { rows, prior });
    const key = watermarkKey(entity.entity_kind);
    const local_id = previous?.local_id ?? ++marks[key]; ids.push({ local_id, entity });
  }
  const id = (entity: Entity) => { const found = ids.find((row) => entityKey(row.entity) === entityKey(entity)); if (!found) throw new Error('Remote object references a missing identity'); return found.local_id; };
  return { ids, marks, id };
}
function watermarkKey(kind: Entity['entity_kind']) { return kind === 'card' ? 'cards' : kind === 'category' ? 'categories' : 'records'; }
function previousIdentity(entity: Entity, context: { rows: readonly WireRecord[]; prior: LearningSnapshot }) {
  const aliases = context.rows.filter((row) => row.record_type === 'identity_alias').map((row) => payload<{ entity_kind: string; alias_sync_id: string; canonical_sync_id: string }>(row));
  return context.prior.sync_learning?.identities.find((item) => item.entity.entity_kind === entity.entity_kind &&
    (item.entity.sync_id === entity.sync_id || aliases.some((alias) => alias.entity_kind === entity.entity_kind && alias.alias_sync_id === item.entity.sync_id && alias.canonical_sync_id === entity.sync_id)));
}
function categoryIds(entity: Entity, projection: Projection) {
  return projection.rows.filter((row) => row.record_type === 'membership').map((row) => payload<{ record_kind: string; record_sync_id: string; category_sync_id: string; present: boolean }>(row))
    .filter((edge) => edge.present && edge.record_kind === entity.entity_kind && edge.record_sync_id === entity.sync_id)
    .map((edge) => projection.id({ entity_kind: 'category', sync_id: edge.category_sync_id, generation: '1', parent_op_id: null }));
}
function vocabulary(row: WireRecord, projection: Projection): LearningSnapshot['records'][number] {
  const { entity, content } = payload<LearningRow>(row), id = projection.id(entity), old = projection.prior.records.find((item) => item.id === id);
  return keepUnchangedRevision(recordSchema.parse({ ...localVocabulary(content), id, revision: (old?.revision ?? 0) + 1, headword: String(content.headword).normalize('NFC'),
    category_ids: categoryIds(entity, projection), created_at: Number(content.created_at), updated_at: Number(content.updated_at) }), old);
}
function localReference(value: unknown) {
  if (!value) return value; const row = { ...value as Record<string, unknown> };
  if (row.dictionary_id === null) delete row.dictionary_id; return row;
}
function localVocabulary(content: Record<string, unknown>) {
  const row = { ...content, reference: localReference(content.reference), example_source: localReference(content.example_source) };
  const result: Record<string, unknown> = { ...row };
  if (result.import_source === null) delete result.import_source;
  result.digest = (content.digest as Record<string, unknown>[]).map((item) => { const entry = { ...item }; if (entry.core === null) delete entry.core; return entry; });
  result.more_examples = (content.more_examples as Record<string, unknown>[]).map((item) => { const entry = { ...item, source: localReference(item.source) } as Record<string, unknown>; if (entry.sense === null) delete entry.sense; return entry; });
  return result;
}
function grammar(row: WireRecord, projection: Projection): LearningSnapshot['grammar_records'][number] {
  const { entity, content } = payload<LearningRow>(row), id = projection.id(entity), old = projection.prior.grammar_records.find((item) => item.id === id);
  const card = projection.rows.filter((row) => row.record_type === 'card').map((row) => payload<WireCard>(row))
    .find((card) => card.record.record_kind === 'grammar' && card.record.record_sync_id === entity.sync_id);
  return keepUnchangedRevision({ id, title: String(content.title), body: String(content.body), revision: 0,
    created_at: Number(content.created_at), updated_at: Number(content.updated_at), category_ids: categoryIds(entity, projection),
    card: card ? { id: projection.id(card.entity), question: card.question!, answer: card.answer! } : null }, old);
}
function keepUnchangedRevision<T extends { readonly revision: number; readonly category_ids?: readonly number[] }>(record: T, old: T | undefined): T {
  const content = (value: T) => canonicalJson({ ...value, revision: 0, category_ids: [...value.category_ids ?? []].sort((a, b) => a - b) });
  return { ...record, revision: old && content(record) === content(old) ? old.revision : (old?.revision ?? 0) + 1 };
}
function historySnapshot(rows: readonly WireRecord[], projection: Projection, core: LearningCore) {
  const records = rows.filter((row) => ['rating', 'undo'].includes(row.record_type)) as unknown as readonly HistoryRecord[];
  const previous = projection.prior.sync_learning?.history ?? [], names = new Map(previous.map((row) => [row.record.payload.op_id, row.local_operation]));
  const operation = (id: string) => names.get(id) ?? id;
  const history = records.map((row) => ({ local_operation: operation(row.payload.op_id), record: row }));
  const projected = core.call<{ ratings: { rating: Extract<HistoryRecord, { record_type: 'rating' }>['payload']; undo_operation: string | null }[] }>(JsonEntry.syncDecision, { action: 'history', records });
  const ratings = projected.ratings.flatMap(({ rating, undo_operation }, index) => ratingSnapshot({ rating, undo_operation, index }, { projection, operation }))
    .sort((a, b) => a.sequence - b.sequence).map((row, index) => ({ ...row, sequence: index + 1 }));
  return { history, ratings };
}
function ratingSnapshot(input: { rating: Extract<HistoryRecord, { record_type: 'rating' }>['payload']; undo_operation: string | null; index: number }, context: {
  projection: Projection; operation: (id: string) => string;
}): LearningSnapshot['ratings'] {
  const { rating, undo_operation, index } = input, { projection, operation } = context;
  const identity = projection.ids.find((row) => row.entity.entity_kind === 'card' && row.entity.sync_id === rating.card_sync_id); if (!identity) return [];
  const old = projection.prior.ratings.find((row) => row.operation === operation(rating.op_id)), data = rating.rating;
  return [{ sequence: ratingSequence(old, { projection, index }),
    operation: operation(rating.op_id), card_id: identity.local_id, request: old?.request ?? { operation: operation(rating.op_id), card_id: identity.local_id,
      expected_revision: 0, rating: data.rating, timezone: data.timezone, now: Number(data.reviewed_at) }, before_state: localCard(data.before_state),
    result: { ...data.result, card: localCard(data.result.card) }, reviewed_at: Number(data.reviewed_at), learning_day: data.learning_day, quota: data.quota,
    queue_before: old?.queue_before ?? null, undo_operation: undo_operation ? operation(undo_operation) : null, undo_queue_rebuilt: old?.undo_queue_rebuilt ?? false }];
}
function ratingSequence(old: LearningSnapshot['ratings'][number] | undefined, context: { projection: Projection; index: number }) {
  return old?.sequence ?? context.projection.prior.ratings.reduce((max, row) => Math.max(max, row.sequence), 0) + context.index + 1;
}
export function learningSnapshot(rows: readonly WireRecord[], prior: LearningSnapshot, core: LearningCore): LearningSnapshot {
  const { ids, marks, id } = identities(rows, prior), projection: Projection = { ids, id, rows, prior };
  const cards = rows.filter((row) => row.record_type === 'card').map((row) => payload<WireCard>(row));
  const histories = historySnapshot(rows, projection, core), records = rows.filter((row) => row.record_type === 'vocabulary').map((row) => vocabulary(row, projection));
  const grammar_records = rows.filter((row) => row.record_type === 'grammar').map((row) => grammar(row, projection));
  const categories = rows.filter((row) => row.record_type === 'category').map((row) => { const item = payload<LearningRow>(row); return { id: id(item.entity), name: String(item.content.name) }; });
  return { ...prior, records, grammar_records, categories, identities: marks, ratings: histories.ratings,
    cards: cards.map((card) => ({ id: id(card.entity), kind: card.record.card_kind, vocabulary_id: id({ entity_kind: card.record.record_kind, sync_id: card.record.record_sync_id, generation: '1', parent_op_id: null }) })),
    progress: cards.map((card) => projectedProgress(card, projection)),
    grammar_exchange_identities: grammar_records.map((row) => ({ record_id: row.id, exchange_id: ids.find((identity) => identity.local_id === row.id && identity.entity.entity_kind === 'grammar')!.entity.sync_id })),
    save_operations: prior.save_operations.filter((op) => records.some((row) => row.id === op.record_id)), grammar_save_operations: prior.grammar_save_operations.filter((op) => grammar_records.some((row) => row.id === op.record_id)),
    paused_vocabulary_ids: rows.filter((row) => ['vocabulary', 'grammar'].includes(row.record_type) && payload<LearningRow>(row).review_paused).map((row) => id(payload<LearningRow>(row).entity)),
    ...extraSnapshot(rows, projection), sync_learning: { identities: ids, history: histories.history,
      conflicts: rows.filter((row) => row.record_type === 'conflict').map((row) => ({ conflict: row.payload, resolved_by_op: null })),
      aliases: rows.filter((row) => row.record_type === 'identity_alias').map((row) => row.payload),
      tombstones: rows.filter((row) => row.record_type === 'sync_tombstone').map((row) => row.payload), retained_usage: rows.filter((row) => row.record_type === 'retained_review_usage').map((row) => row.payload) } };
}
function projectedProgress(card: WireCard, projection: Projection) {
  const card_id = projection.id(card.entity), old = projection.prior.progress.find((row) => row.card_id === card_id);
  const previous = projection.prior.sync_learning?.identities.find((row) => row.entity.entity_kind === 'card' && row.local_id === card_id);
  const state = card.progress ? localCard(card.progress) : { phase: 'new' as const, memory: null, last_review_at: null, due_at: null };
  const unchanged = old && canonicalJson(old.card) === canonicalJson(state) && previous?.entity.parent_op_id === card.entity.parent_op_id;
  return { card_id, revision: unchanged ? old.revision : (old?.revision ?? 0) + 1, card: state };
}
function extraSnapshot(rows: readonly WireRecord[], projection: Projection) {
  const settings: Record<string, unknown> = {};
  for (const row of rows.filter((row) => row.record_type === 'settings')) { const { setting } = payload<{ setting: { key: string; value: unknown } }>(row); settings[setting.key] = setting.value; }
  const retained = rows.filter((row) => row.record_type === 'retained_review_usage').map((row) => row.payload as { learning_day: string; reviewed_at: string; new_cards: number; review_cards: number });
  return { preferences: { ...projection.prior.preferences, review: { ...projection.prior.preferences.review, ...Object.fromEntries(Object.entries(settings).filter(([key]) => key !== 'review_auto_enroll')) },
    review_scope: projectedReviewScope(projection), auto_enroll: Boolean(settings.review_auto_enroll ?? projection.prior.preferences.auto_enroll) },
    retained_review_usage: retained.map((row) => ({ learning_day: row.learning_day, reviewed_at: Number(row.reviewed_at), new_cards: Number(row.new_cards), review_cards: Number(row.review_cards) })),
    deleted_grammar_operations: deletedGrammarOperations(rows, projection) };
}
function projectedReviewScope(projection: Projection): LearningSnapshot['preferences']['review_scope'] {
  const scope = projection.prior.preferences.review_scope;
  if (scope.kind !== 'vocabulary') return scope;
  const categories = new Set(projection.ids.filter((row) => row.entity.entity_kind === 'category').map((row) => row.local_id));
  const category_ids = scope.category_ids.filter((id) => categories.has(id));
  return category_ids.length || scope.include_uncategorized ? { ...scope, category_ids } : { kind: 'needs_selection' };
}
function deletedGrammarOperations(rows: readonly WireRecord[], projection: Projection) {
  const live = new Set(rows.filter((row) => row.record_type === 'grammar').map((row) => projection.id(payload<LearningRow>(row).entity)));
  return [...new Set([...projection.prior.deleted_grammar_operations,
    ...projection.prior.grammar_save_operations.filter((row) => !live.has(row.record_id)).map((row) => row.operation),
    ...rows.filter((row) => row.record_type === 'deleted_grammar_operation').map((row) => String(row.payload))])];
}
