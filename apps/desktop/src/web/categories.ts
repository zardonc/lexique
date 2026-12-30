import { bulkRequestSchema, singleLineNameSchema } from '../platform/notes';
import type { LearningCategory, CategoryBulkRequest, CategoryBulkResult } from '../platform/notes';
import { admit, identityFor, makeIdentity, readState, WriteGroup } from './state';
import type { State, WebContext } from './state';
import { commitWrites, StalePreparation } from './database';
import type { LearningCore } from './wasm';
import { saveVocabulary } from './vocabulary';
import { saveGrammar } from './grammar';

const nameKey = (name: string) => name.trim().normalize('NFC').toLowerCase().normalize('NFC');
function prepareCategory(state: State, core: LearningCore, request: { readonly id: number | null; readonly input: string }) {
  const { id, input } = request;
  const name = singleLineNameSchema.parse(input).trim().normalize('NFC');
  const current = id === null ? undefined : state.categories.find((row) => row.id === id);
  if (id !== null && !current) throw new Error('Category is missing');
  const existing = state.categories.find((row) => nameKey(row.name) === nameKey(name));
  if (existing && existing.id !== id) {
    if (id === null) return { category: existing, writes: [] };
    throw new Error('Category name is already used');
  }
  const category: LearningCategory = { id: id ?? state.local.categories + 1, name };
  const identity = current ? identityFor(state, 'category', current.id) : makeIdentity('category', category.id);
  admit(core, { records: [], categories: [category], identities: [identity] });
  const group = new WriteGroup(state, core);
  group.append(identity, { op_type: current ? 'category.rename' : 'category.create', payload: { name, name_key: nameKey(name) } });
  group.writes.push({ store: 'categories', value: category });
  return { category, writes: group.finish({ ...state.local, categories: Math.max(state.local.categories, category.id) }) };
}

export async function saveCategory({ db, core, changed }: WebContext, id: number | null, input: string) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(db), prepared = prepareCategory(state, core, { id, input });
    if (!prepared.writes.length) return prepared.category;
    try { await commitWrites(db, state.local.revision, prepared.writes); changed(); return prepared.category; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Concurrent category update could not commit');
}

function prepareDelete(state: State, core: LearningCore, id: number) {
  const group = new WriteGroup(state, core), identity = identityFor(state, 'category', id);
  const deleted_at = String(Date.now());
  const entity = group.append(identity, { op_type: 'category.delete', payload: { deleted_at } });
  group.writes.push({ store: 'categories', remove: id }, { store: 'sync_identities', remove: identity.key },
    { store: 'sync_tombstones', value: { key: identity.key, entity_kind: 'category', sync_id: identity.entity.sync_id,
      generation: identity.entity.generation, deleted_by_op: entity.entity.parent_op_id, deleted_at, context: null } });
  for (const edge of state.memberships.filter((row) => row.category_id === id)) group.writes.push({ store: 'memberships', remove: edge.key });
  for (const record of state.records.filter((row) => row.category_ids?.includes(id))) {
    group.writes.push({ store: 'vocabulary', value: { ...record, category_ids: record.category_ids?.filter((value) => value !== id), revision: record.revision + 1, updated_at: Date.now() } });
  }
  for (const record of state.grammar.filter((row) => row.category_ids.includes(id))) group.writes.push({ store: 'grammar',
    value: { ...record, category_ids: record.category_ids.filter((value) => value !== id), revision: record.revision + 1, updated_at: Date.now() } });
  if (state.scope.kind === 'vocabulary' && state.scope.category_ids.includes(id)) {
    const scope = { ...state.scope, category_ids: state.scope.category_ids.filter((value) => value !== id) };
    group.writes.push({ store: 'metadata', value: { key: 'review_scope', value: scope.category_ids.length || scope.include_uncategorized ? scope : { kind: 'needs_selection' } } });
  }
  return group.finish(state.local);
}

export async function deleteCategory({ db, core, changed }: WebContext, id: number) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(db);
    if (!state.categories.some((row) => row.id === id)) throw new Error('Category is missing');
    try { await commitWrites(db, state.local.revision, prepareDelete(state, core, id)); changed(); return; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
}

export async function bulkClassify(context: WebContext, input: CategoryBulkRequest) {
  const request = bulkRequestSchema.parse(input);
  const { db } = context;
  const results: CategoryBulkResult[] = [];
  for (const id of request.ids) {
    try {
      const state = await readState(db), record = (request.record_kind === 'grammar' ? state.grammar : state.records).find((row) => row.id === id);
      if (!record) throw new Error('Learning record is missing');
      const category_ids = classifiedCategories(record.category_ids ?? [], request);
      const result = 'title' in record ? await saveGrammar(context, { operation: crypto.randomUUID(), id, revision: record.revision,
        title: record.title, body: record.body, category_ids }) : await saveVocabulary(context, { operation: crypto.randomUUID(), id, revision: record.revision, headword: record.headword,
        notes: record.notes, example_fr: record.example_fr, example_zh: record.example_zh, example_source: record.example_source,
        example_sense: record.example_sense, more_examples: record.more_examples, category_ids });
      if (result.outcome === 'conflict') throw new Error('Vocabulary changed during classification');
      results.push({ id, status: 'saved', error: null });
    } catch (cause) { results.push({ id, status: 'failed', error: cause instanceof Error ? cause.message : String(cause) }); }
  }
  return results;
}

function classifiedCategories(ids: readonly number[], request: CategoryBulkRequest) {
  return request.action === 'add' ? [...new Set([...ids, request.category_id])] : ids.filter((value) => value !== request.category_id);
}
