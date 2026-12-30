import { recordSchema, saveRequestSchema, saveResultSchema } from '../platform/vocabulary';
import type { SaveRequest, SaveResult, VocabularyRecord, VocabularySort } from '../platform/vocabulary';
import { commitWrites, StalePreparation } from './database';
import { admit, identityFor, makeIdentity, readState, WriteGroup } from './state';
import type { Identity, State, Membership, StoredCard, WebContext } from './state';
import type { LearningCore } from './wasm';

export const canonicalJson = (value: unknown): string => JSON.stringify(value, (_key, item: unknown) => item && typeof item === 'object' && !Array.isArray(item)
  ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b))) : item);
export const searchKey = (value: string) => value.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

function replayRequest(request: SaveRequest) {
  return canonicalJson({ ...request, headword: request.headword.normalize('NFC'), category_ids: request.category_ids ?? [],
    example_source: request.example_source ?? null,
    more_examples: request.more_examples.map((example) => ({ ...example, source: example.source ?? null, sense: example.sense ?? null })) });
}

function replayResult(state: State, request: SaveRequest): SaveResult | undefined {
  const replay = state.saves.find((row) => row.key === `save:${request.operation}`);
  if (replay) {
    if (replayRequest(replay.request) !== replayRequest(request)) throw new Error('Save operation was already used with different input');
    const record = state.records.find((r) => r.id === replay.result.record.id);
    if (!record) throw new Error('Replayed vocabulary record is missing');
    return { outcome: 'replayed', record };
  }
}

function priorResult(state: State, request: SaveRequest): SaveResult | undefined {
  const replay = replayResult(state, request);
  if (replay) return replay;
  const current = state.records.find((row) => request.id === null ? row.headword === request.headword : row.id === request.id);
  if (request.id === null && current) return { outcome: 'existing', record: current };
  if (request.id !== null && !current) throw new Error('Vocabulary record is missing');
  if (current && current.headword !== request.headword) throw new Error('Vocabulary headword cannot change');
  if (current && current.revision !== request.revision) return { outcome: 'conflict', record: current };
}

function recordContent(record: VocabularyRecord) {
  return { headword: record.headword, reference: record.reference, digest: record.digest, notes: record.notes,
    example_fr: record.example_fr, example_zh: record.example_zh, example_sense: record.example_sense, more_examples: record.more_examples,
    created_at: String(record.created_at), updated_at: String(record.updated_at),
    import_source: record.import_source ?? null, example_source: record.example_source ?? null };
}

export function memberships(state: State, record: { readonly id: number; readonly category_ids?: readonly number[] }, target: { readonly group: WriteGroup; readonly identity: Identity }) {
  const { group, identity } = target;
  const kind = identity.entity.entity_kind === 'grammar' ? 'grammar' : 'vocabulary';
  for (const category of state.categories) {
    const was = state.memberships.some((edge) => edge.record_id === record.id && edge.category_id === category.id);
    const present = record.category_ids?.includes(category.id) ?? false;
    if (was === present) continue;
    const edge: Membership = { key: `${kind}:${record.id}:${category.id}`, record_kind: kind, record_id: record.id, category_id: category.id };
    group.writes.push(present ? { store: 'memberships', value: edge } : { store: 'memberships', remove: edge.key });
    group.append(identityFor(state, 'category', category.id), { op_type: 'category.set_membership', payload: {
      record_kind: kind, record_sync_id: identity.entity.sync_id, category_sync_id: identityFor(state, 'category', category.id).entity.sync_id, present } });
  }
}

function editedRecord(state: State, request: SaveRequest) {
  const current = state.records.find((row) => row.id === request.id), now = Math.max(Date.now(), (current?.updated_at ?? 0) + 1);
  const saved = current ?? { reference: null, digest: [], revision: 0, created_at: now };
  return recordSchema.parse({ ...current, headword: request.headword, notes: request.notes, category_ids: request.category_ids,
    example_fr: request.example_fr, example_zh: request.example_zh, example_source: request.example_source, example_sense: request.example_sense,
    more_examples: request.more_examples, id: request.id ?? state.local.records + 1,
    reference: saved.reference, digest: saved.digest,
    revision: saved.revision + 1, created_at: saved.created_at, updated_at: now });
}

function prepareSave(state: State, request: SaveRequest, core: LearningCore) {
  const current = state.records.find((row) => row.id === request.id), record = editedRecord(state, request);
  const identity = current ? identityFor(state, 'vocabulary', current.id) : makeIdentity('vocabulary', record.id);
  const categories = state.categories.filter((category) => record.category_ids?.includes(category.id));
  admit(core, { records: [record], categories, identities: [identity, ...categories.map((c) => identityFor(state, 'category', c.id))] });
  const group = new WriteGroup(state, core);
  group.append(identity, { op_type: 'vocab.upsert', payload: recordContent(record) });
  memberships(state, record, { group, identity });
  const enrolled = state.autoEnroll ? ensureCards(state, record, { parent: identity, group }) : null;
  if (enrolled) admit(core, { records: [record], categories, cards: enrolled.cards, identities: [identity,
    ...categories.map((category) => identityFor(state, 'category', category.id)), ...enrolled.identities] });
  const result = saveResultSchema.parse({ outcome: current ? 'updated' : 'created', record });
  group.writes.push({ store: 'vocabulary', value: record }, { store: 'metadata', value: { key: `save:${request.operation}`, request, result } });
  return { result, writes: group.finish({ ...state.local, records: Math.max(state.local.records, record.id), cards: enrolled?.watermark ?? state.local.cards }) };
}

export async function saveVocabulary({ db, core, changed }: WebContext, input: SaveRequest) {
  const request = saveRequestSchema.parse({ ...input, headword: input.headword.normalize('NFC'), category_ids: input.category_ids ?? [] });
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(db), previous = priorResult(state, request);
    if (previous) return previous;
    const prepared = prepareSave(state, request, core);
    try { await commitWrites(db, state.local.revision, prepared.writes); changed(); return prepared.result; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Concurrent vocabulary update could not commit');
}

export async function listVocabulary(db: IDBDatabase, query: string, sort: VocabularySort) {
  const state = await readState(db), key = searchKey(query);
  const records = state.records.map((row) => recordSchema.parse(row)).filter((row) => [row.headword, row.notes, row.example_fr, row.example_zh,
    ...row.more_examples.flatMap((example) => [example.fr, example.zh])].some((value) => searchKey(value).includes(key)));
  if (sort === 'review-due-asc') {
    const due = new Map<number, number | null>();
    for (const { vocabulary_id, card } of state.cards) {
      const previous = due.get(vocabulary_id);
      due.set(vocabulary_id, card.due_at === null ? previous ?? null : Math.min(previous ?? card.due_at, card.due_at));
    }
    const group = (id: number) => !due.has(id) ? 2 : due.get(id) === null ? 1 : 0;
    return records.sort((a, b) => group(a.id) - group(b.id) || (due.get(a.id) ?? 0) - (due.get(b.id) ?? 0)
      || searchKey(a.headword).localeCompare(searchKey(b.headword)) || a.id - b.id);
  }
  const direction = sort.endsWith('-desc') ? -1 : 1;
  return records.sort((a, b) => direction * (sort.startsWith('headword') ? a.headword.localeCompare(b.headword, 'fr')
    : sort.startsWith('created') ? a.created_at - b.created_at : a.updated_at - b.updated_at) || a.id - b.id);
}

function ensureCards(state: State, record: VocabularyRecord, { parent, group }: { readonly parent: Identity; readonly group: WriteGroup }) {
  const id = record.id, existing = state.cards.filter((card) => card.vocabulary_id === id);
  let watermark = state.local.cards;
  const cards = [...existing], identities: Identity[] = [];
  for (const kind of ['recognition', 'listening'] as const) {
    if (existing.some((card) => card.kind === kind)) continue;
    const card: StoredCard = { id: ++watermark, vocabulary_id: id, kind, revision: 0,
      card: { phase: 'new', memory: null, last_review_at: null, due_at: null } };
    const identity = makeIdentity('card', card.id);
    group.append(identity, { op_type: 'card.ensure', payload: { record_kind: 'vocabulary', record_sync_id: parent.entity.sync_id, card_kind: kind } });
    group.writes.push({ store: 'cards', value: card }); cards.push(card); identities.push(identity);
  }
  return { cards, identities: [...existing.map((card) => identityFor(state, 'card', card.id)), ...identities], watermark };
}
function prepareCards(state: State, id: number, core: LearningCore) {
  const record = state.records.find((row) => row.id === id);
  if (!record) throw new Error('Vocabulary record is missing');
  const group = new WriteGroup(state, core), enrolled = ensureCards(state, record, { parent: identityFor(state, 'vocabulary', id), group });
  const { cards, watermark, identities } = enrolled;
  const categories = state.categories.filter((category) => record.category_ids?.includes(category.id));
  admit(core, { records: [record], categories, cards, identities: [identityFor(state, 'vocabulary', id),
    ...categories.map((c) => identityFor(state, 'category', c.id)), ...identities] });
  return { cards, writes: group.finish({ ...state.local, cards: watermark }), created: watermark !== state.local.cards };
}

export async function addReview({ db, core, changed }: WebContext, id: number) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(db), prepared = prepareCards(state, id, core);
    if (!prepared.created) return prepared.cards.map(({ id, kind }) => ({ id, kind }));
    try { await commitWrites(db, state.local.revision, prepared.writes); changed(); return prepared.cards.map(({ id, kind }) => ({ id, kind })); }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Concurrent card creation could not commit');
}
