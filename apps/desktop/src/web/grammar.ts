import { JsonEntry } from './wasm';
import { grammarRecordSchema, grammarSaveRequestSchema, grammarCardRequestSchema } from '../platform/notes';
import type { GrammarRecord, GrammarSaveRequest, GrammarCardRequest, GrammarSaveResult } from '../platform/notes';
import type { VocabularySort } from '../platform/vocabulary';
import { commitWrites, StalePreparation } from './database';
import { admit, identityFor, makeIdentity, nowSeconds, readState, WriteGroup } from './state';
import type { Identity, State, StoredCard, WebContext } from './state';
import { canonicalJson, memberships, searchKey } from './vocabulary';
import { latestRating } from './learning';

function prior(state: State, request: GrammarSaveRequest | GrammarCardRequest): GrammarSaveResult | undefined {
  if (state.deletedGrammarOperations.includes(request.operation)) throw new Error('Save operation belongs to a deleted grammar note');
  const replay = state.grammarSaves.find((row) => row.key === `grammar-save:${request.operation}`);
  if (replay) {
    if (canonicalJson(replay.request) !== canonicalJson(request)) throw new Error('Save operation was already used with different input');
    const record = state.grammar.find((row) => row.id === replay.result.record.id);
    if (!record) throw new Error('Grammar record is missing');
    return { outcome: 'replayed', record };
  }
  if (request.id !== null) {
    const record = state.grammar.find((row) => row.id === request.id);
    if (!record) throw new Error('Grammar record is missing');
    if (record.revision !== request.revision) return { outcome: 'conflict', record };
  }
}

function recordBase(state: State, current: GrammarRecord | undefined): GrammarRecord {
  const now = Math.max(Date.now(), (current?.updated_at ?? 0) + 1);
  return { ...current ?? { id: state.local.records + 1, title: '', body: '', category_ids: [], card: null, created_at: now, revision: 0, updated_at: now },
    revision: (current?.revision ?? 0) + 1, updated_at: now };
}
function editedCard(state: State, base: GrammarRecord, request: GrammarCardRequest): GrammarRecord {
  return grammarRecordSchema.parse({ ...base, card: { id: base.card?.id ?? state.local.cards + 1, question: request.question, answer: request.answer } });
}
function initialCard(record: GrammarRecord): StoredCard {
  return { id: record.card!.id, vocabulary_id: record.id, kind: 'grammar', revision: 0,
    card: { phase: 'new', memory: null, last_review_at: null, due_at: null } };
}
function writeCard(state: State, record: GrammarRecord, { group, identity, card }: { readonly group: WriteGroup; readonly identity: Identity; readonly card: Identity }) {
  if (!state.cards.some((row) => row.id === record.card!.id)) {
    group.append(card, { op_type: 'card.ensure', payload: { record_kind: 'grammar', record_sync_id: identity.entity.sync_id, card_kind: 'grammar' } });
    group.writes.push({ store: 'cards', value: initialCard(record) });
  }
  group.append(identity, { op_type: 'grammar.upsert_card', payload: { card_sync_id: card.entity.sync_id,
    question: record.card!.question, answer: record.card!.answer } });
}
function admitGrammar(state: State, record: GrammarRecord, { context, identity, card }: { readonly context: WebContext; readonly identity: Identity; readonly card: Identity | null }) {
  const categories = state.categories.filter((category) => record.category_ids.includes(category.id));
  const cards = record.card ? [state.cards.find((row) => row.id === record.card!.id) ?? initialCard(record)] : [];
  admit(context.core, { records: [], grammar: [record], grammarExchanges: [exchangeIdentity(state, record, identity)], categories, cards, identities: [identity,
    ...categories.map((category) => identityFor(state, 'category', category.id)), ...card ? [card] : []] });
}
function exchangeIdentity(state: State, record: GrammarRecord, identity: Identity) {
  const saved = state.grammarExchanges.find((row) => row.record_id === record.id);
  return { record_id: record.id, exchange_id: saved?.exchange_id ?? identity.entity.sync_id };
}
function prepare(state: State, context: WebContext, request: GrammarSaveRequest | GrammarCardRequest) {
  const current = state.grammar.find((row) => row.id === request.id), base = recordBase(state, current), group = new WriteGroup(state, context.core);
  const record = 'title' in request ? grammarRecordSchema.parse({ ...base, title: request.title.trim(), body: request.body, category_ids: request.category_ids }) : editedCard(state, base, request);
  const identity = current ? identityFor(state, 'grammar', record.id) : makeIdentity('grammar', record.id);
  const card = record.card ? state.cards.some((row) => row.id === record.card!.id) ? identityFor(state, 'card', record.card.id) : makeIdentity('card', record.card.id) : null;
  group.append(identity, { op_type: 'grammar.upsert', payload: { title: record.title, body: record.body,
    created_at: String(record.created_at), updated_at: String(record.updated_at) } });
  if ('title' in request) {
    memberships(state, record, { group, identity });
  } else writeCard(state, record, { group, identity, card: card! });
  admitGrammar(state, record, { context, identity, card });
  const result: GrammarSaveResult = { outcome: current ? 'updated' : 'created', record };
  group.writes.push({ store: 'grammar', value: record }, { store: 'metadata', value: { key: `grammar-save:${request.operation}`, request, result } });
  group.writes.push({ store: 'metadata', value: { key: `grammar-exchange:${record.id}`, ...exchangeIdentity(state, record, identity) } });
  return { result, writes: group.finish({ ...state.local, records: Math.max(state.local.records, record.id), cards: Math.max(state.local.cards, record.card?.id ?? 0) }) };
}

export async function saveGrammar(context: WebContext, input: GrammarSaveRequest | GrammarCardRequest) {
  const request = 'title' in input ? grammarSaveRequestSchema.parse(input) : grammarCardRequestSchema.parse(input);
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db), previous = prior(state, request);
    if (previous) return previous;
    const prepared = prepare(state, context, request);
    try { await commitWrites(context.db, state.local.revision, prepared.writes); context.changed(); return prepared.result; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Concurrent grammar update could not commit');
}

export async function listGrammar(db: IDBDatabase, query: string, sort: VocabularySort) {
  const state = await readState(db), key = searchKey(query), direction = sort.endsWith('-desc') ? -1 : 1;
  const records = state.grammar.map((row) => grammarRecordSchema.parse(row)).filter((row) => searchKey(`${row.title}\n${row.body}`).includes(key));
  if (sort === 'review-due-asc') {
    const due = (record: GrammarRecord) => state.cards.find((card) => card.id === record.card?.id)?.card.due_at;
    const group = (record: GrammarRecord) => !record.card ? 2 : due(record) === null ? 1 : 0;
    return records.sort((a, b) => group(a) - group(b) || (due(a) ?? 0) - (due(b) ?? 0) || searchKey(a.title).localeCompare(searchKey(b.title)) || a.id - b.id);
  }
  return records.sort((a, b) => direction * (sort.startsWith('headword') ? a.title.localeCompare(b.title, 'fr')
    : sort.startsWith('created') ? a.created_at - b.created_at : a.updated_at - b.updated_at) || a.id - b.id);
}

function prepareDeletion(context: WebContext, state: State, id: number) {
  const group = new WriteGroup(state, context.core), identity = identityFor(state, 'grammar', id), at = nowSeconds();
  const cards = state.cards.filter((row) => row.vocabulary_id === id), ids = new Set(cards.map((card) => card.id));
  const operations = state.grammarSaves.filter((row) => row.result.record.id === id).map((row) => row.request.operation);
  const retained = state.ratings.filter((row) => ids.has(row.request.card_id) && row.active && !row.undone).map((row) => {
    const counts = context.core.call<{ readonly new_cards: number; readonly review_cards: number }>(JsonEntry.learningUsage, { day: row.learning_day,
      now: row.request.now, settings: state.settings, usage: [], ratings: [{ learning_day: row.learning_day, reviewed_at: row.request.now,
        quota: row.quota, before_state: row.before_state, timezone: row.request.timezone, active: true, undone: false }] });
    const wire = { usage_id: `usage-${row.sync_record.op_id}`, learning_day: row.learning_day, reviewed_at: String(row.request.now),
      new_cards: String(counts.new_cards), review_cards: String(counts.review_cards), source_op_id: row.sync_record.op_id };
    group.writes.push({ store: 'retained_usage', value: { key: `deleted:${row.key}`, learning_day: row.learning_day,
      reviewed_at: row.request.now, new_cards: counts.new_cards, review_cards: counts.review_cards, sync_usage: wire } });
    return wire;
  });
  const deleted = group.append(identity, { op_type: 'grammar.delete', payload: { deleted_at: String(at),
    retained_review_usage: retained, deleted_grammar_operations: operations } });
  const tombstone = (value: typeof identity) => ({ key: value.key, entity_kind: value.entity.entity_kind, sync_id: value.entity.sync_id,
    generation: value.entity.generation, deleted_by_op: deleted.entity.parent_op_id, deleted_at: String(at), context: null });
  group.writes.push({ store: 'grammar', remove: id }, { store: 'sync_identities', remove: identity.key },
    { store: 'sync_tombstones', value: tombstone(identity) }, { store: 'metadata', remove: `pause:${id}` }, { store: 'metadata', remove: `grammar-exchange:${id}` });
  for (const card of cards) {
    const identity = identityFor(state, 'card', card.id);
    group.writes.push({ store: 'cards', remove: card.id }, { store: 'sync_identities', remove: identity.key }, { store: 'sync_tombstones', value: tombstone(identity) });
  }
  for (const row of state.ratings.filter((row) => ids.has(row.request.card_id))) group.writes.push({ store: 'ratings', remove: row.key },
    { store: 'metadata', value: { key: `history:${row.key}`, rating: { ...row, active: false } } });
  for (const edge of state.memberships.filter((row) => row.record_id === id)) group.writes.push({ store: 'memberships', remove: edge.key });
  for (const operation of operations) group.writes.push({ store: 'metadata', remove: `grammar-save:${operation}` },
    { store: 'metadata', value: { key: `deleted-grammar:${operation}` } });
  const latest = latestRating(state);
  return group.finish({ ...state.local, undo_blocked: state.local.undo_blocked || Boolean(latest && ids.has(latest.request.card_id)) });
}
export async function deleteGrammar(context: WebContext, id: number, revision: number) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db), record = state.grammar.find((row) => row.id === id);
    if (!record) throw new Error('Grammar record is missing');
    if (record.revision !== revision) throw new Error('Another editor changed this grammar record');
    try { await commitWrites(context.db, state.local.revision, prepareDeletion(context, state, id)); context.changed(); return; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Concurrent grammar deletion could not commit');
}
