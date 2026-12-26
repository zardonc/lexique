import { JsonEntry } from './wasm';
import type { ReviewSettings } from '../platform/runtime';
import { reviewSettingsSchema } from '../platform/review-data';
import { reviewScopeSchema } from '../platform/review-scope';
import type { ReviewScope } from '../platform/review-scope';
import { commitWrites, StalePreparation } from './database';
import { identityFor, readState, WriteGroup } from './state';
import type { State, WebContext } from './state';

function scheduling(context: WebContext, state: State, values: Readonly<Partial<ReviewSettings & { readonly review_auto_enroll: boolean }>>) {
  const group = new WriteGroup(state, context.core);
  for (const [key, value] of Object.entries(values)) {
    const prior = key === 'review_auto_enroll' ? state.autoEnroll : state.settings[key as keyof ReviewSettings];
    if (prior === value) continue;
    const saved = state.clocks.find((clock) => clock.key === key);
    const clock = { ...context.core.call<{ readonly hlc_ms: string; readonly hlc_counter: string }>(JsonEntry.learningHost,
      { mode: 'clock', ms: Number(saved?.hlc_ms ?? 0), counter: Number(saved?.hlc_counter ?? 0), now: Date.now() }), replica_id: state.sync.replica_id };
    group.writes.push({ store: 'sync_settings_clock', value: { key, ...clock } });
    group.appendGlobal({ op_type: 'settings.set_scheduling', payload: { setting: { key, value }, clock } });
  }
  return group;
}
export async function settings(context: WebContext, input?: ReviewSettings) {
  const value = input === undefined ? undefined : reviewSettingsSchema.parse(input);
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db);
    if (!value) return state.settings;
    const group = scheduling(context, state, value);
    group.writes.push({ store: 'metadata', value: { key: 'review_settings', value } });
    try { await commitWrites(context.db, state.local.revision, group.finish(state.local)); context.changed(); return value; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Scheduling settings could not commit');
}
export async function autoEnroll(context: WebContext, enabled?: boolean) {
  if (enabled !== undefined && typeof enabled !== 'boolean') throw new Error('Invalid automatic enrollment setting');
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db);
    if (enabled === undefined) return state.autoEnroll;
    const group = scheduling(context, state, { review_auto_enroll: enabled });
    group.writes.push({ store: 'metadata', value: { key: 'review_auto_enroll', value: enabled } });
    try { await commitWrites(context.db, state.local.revision, group.finish(state.local)); context.changed(); return enabled; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Automatic enrollment could not commit');
}
function pauseIdentity(state: State, id: number) {
  const kind = state.grammar.some((row) => row.id === id) ? 'grammar' : 'vocabulary';
  if (!state.grammar.some((row) => row.id === id) && !state.records.some((row) => row.id === id)) throw new Error('Review record is missing');
  return identityFor(state, kind, id);
}
function validatePause(paused: boolean | undefined) {
  if (paused !== undefined && typeof paused !== 'boolean') throw new Error('Invalid pause setting');
}
export async function pause(context: WebContext, id: number, paused?: boolean) {
  validatePause(paused);
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db), identity = pauseIdentity(state, id);
    if (paused === undefined) return state.paused.includes(id);
    const group = new WriteGroup(state, context.core);
    group.append(identity, { op_type: identity.entity.entity_kind === 'grammar' ? 'grammar.set_paused' : 'vocab.set_paused', payload: { paused } });
    group.writes.push({ store: 'metadata', value: { key: `pause:${id}`, value: paused } });
    try { await commitWrites(context.db, state.local.revision, group.finish(state.local)); context.changed(); return paused; }
    catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Pause setting could not commit');
}
export async function scope(context: WebContext, input?: ReviewScope) {
  const value = input === undefined ? undefined : reviewScopeSchema.parse(input);
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db);
    if (!value) return state.scope;
    if (value.kind === 'vocabulary' && value.category_ids.some((id) => !state.categories.some((row) => row.id === id))) throw new Error('Review category is missing');
    try {
      await commitWrites(context.db, state.local.revision, [{ store: 'metadata', value: { key: 'review_scope', value } },
        { store: 'metadata', value: { ...state.local, revision: state.local.revision + 1 } }]); context.changed(); return value;
    } catch (cause) { if (!(cause instanceof StalePreparation) || attempt === 3) throw cause; }
  }
  throw new Error('Review scope could not commit');
}
