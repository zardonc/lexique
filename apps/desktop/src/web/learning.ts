import type { RateRequest, ReviewAvailability, ReviewProgress, QueueView } from '../platform/runtime';
import { RatingRejected, UndoRejected, rateRequestSchema } from '../platform/review-data';
import { CardRevisionConflict, commitWrites, StalePreparation } from './database';
import { identityFor, nowSeconds, readState, WriteGroup } from './state';
import type { Oplog, Scheduled, State, StoredCard, StoredRating, WebContext } from './state';
import { canonicalJson } from './vocabulary';

interface Usage { readonly new_cards: number; readonly review_cards: number; readonly remaining_new: number; readonly remaining_review: number }
interface Day { readonly learning_day: string; readonly next_day_at: number }
interface Decision { readonly reason: string | null; readonly available_at: number | null; readonly learning_day: string;
  readonly quota: 'new' | 'review'; readonly new_cards: number; readonly review_cards: number }
interface Ranked { readonly id: number; readonly rank: { readonly group: number; readonly key: string } | null;
  readonly reason: string | null; readonly available_at: number | null }

/** Batching is transport shaping; every batch is admitted by the same Rust rules. */
function batches<T>(rows: readonly T[], base: unknown): T[][] {
  const maximum = 12_288 - new TextEncoder().encode(JSON.stringify(base)).length;
  const result: T[][] = []; let batch: T[] = [], bytes = 0;
  for (const row of rows) {
    const size = new TextEncoder().encode(JSON.stringify(row)).length + 1;
    if (size > maximum) throw new Error('Learning fact exceeds the bounded core request');
    if (bytes + size > maximum) { result.push(batch); batch = []; bytes = 0; }
    batch.push(row); bytes += size;
  }
  if (batch.length) result.push(batch);
  return result;
}

export function usage(context: WebContext, state: State, { now, timezone }: { readonly now: number; readonly timezone: string }) {
  const day = context.core.call<Day>(13, { mode: 'context', now, timezone });
  const base = { day: day.learning_day, now, settings: state.settings };
  let total = context.core.call<Usage>(2, { ...base, usage: [], ratings: [] });
  const aggregate = () => ({ learning_day: day.learning_day, reviewed_at: now, new_cards: total.new_cards, review_cards: total.review_cards });
  const ratings = state.ratings.map((row) => ({ learning_day: row.learning_day, reviewed_at: row.request.now,
    quota: row.quota, before_state: row.before_state, timezone: row.request.timezone, active: row.active, undone: row.undone }));
  for (const rows of batches(ratings, base)) total = context.core.call<Usage>(2, { ...base, usage: [aggregate()], ratings: rows });
  const retained = state.retained.map(({ learning_day, reviewed_at, new_cards, review_cards }) => ({ learning_day, reviewed_at, new_cards, review_cards }));
  for (const rows of batches(retained, base)) total = context.core.call<Usage>(2, { ...base, usage: [aggregate(), ...rows], ratings: [] });
  return { ...day, ...total };
}

export function candidate(state: State, card: StoredCard) {
  const record = card.kind === 'grammar' ? state.grammar.find((row) => row.id === card.vocabulary_id) : state.records.find((row) => row.id === card.vocabulary_id);
  if (!record) throw new Error('Review record is missing');
  return { id: card.id, vocabulary_id: card.vocabulary_id, kind: card.kind, category_ids: record.category_ids ?? [],
    paused: state.paused.includes(card.vocabulary_id), locked: state.lockedCards.includes(card.id), card: card.card };
}
function latestTime(state: State): number | null {
  const times = [...state.ratings.filter((row) => row.active && !row.undone).map((row) => row.request.now), ...state.retained.map((row) => row.reviewed_at)];
  return times.length ? times.reduce((a, b) => Math.max(a, b)) : null;
}
function decision(context: WebContext, state: State, { card, now, timezone }: { readonly card: StoredCard; readonly now: number; readonly timezone: string }): Decision {
  const limits = usage(context, state, { now, timezone });
  return context.core.call(13, { mode: 'eligibility', candidate: candidate(state, card), scope: state.scope,
    now, timezone, latest: latestTime(state), settings: state.settings, used_new: limits.new_cards, used_review: limits.review_cards,
    deferred: card.kind === 'listening' && !context.listening?.canQueue() });
}
const progress = ({ revision, card }: StoredCard): ReviewProgress => ({ revision, card });
const wireCard = (card: ReviewProgress['card']) => ({ ...card, last_review_at: card.last_review_at === null ? null : String(card.last_review_at),
  due_at: card.due_at === null ? null : String(card.due_at) });

export async function availability(context: WebContext, id: number): Promise<ReviewAvailability> {
  const state = await readState(context.db), card = state.cards.find((row) => row.id === id);
  if (!card) throw new RatingRejected('invalid', 'Review card not found');
  const result = decision(context, state, { card, now: nowSeconds(), timezone: Intl.DateTimeFormat().resolvedOptions().timeZone });
  if (result.reason === 'sync_conflict') throw new RatingRejected('conflict', 'Resolve this card’s sync conflict before rating');
  return { progress: progress(card), reason: result.reason as ReviewAvailability['reason'], available_at: result.available_at };
}

function replay(state: State, request: RateRequest) {
  const previous = state.ratings.find((row) => row.key === request.operation);
  if (!previous) return;
  if (canonicalJson({ ...previous.request, now: undefined }) !== canonicalJson(request)) throw new RatingRejected('invalid', 'Rating operation already used for another request');
  if (previous.undone || !previous.active) throw new RatingRejected('conflict', 'Rating is no longer effective');
  return { revision: previous.request.expected_revision + 1, card: previous.result.card };
}

function prepareRating(context: WebContext, state: State, request: RateRequest & { readonly now: number }) {
  const card = state.cards.find((row) => row.id === request.card_id);
  if (!card) throw new RatingRejected('invalid', 'Review card not found');
  if (card.revision !== request.expected_revision) throw new RatingRejected('conflict', 'Another tab changed this review card');
  const eligible = decision(context, state, { card, now: request.now, timezone: request.timezone });
  if (eligible.reason) throw new RatingRejected(eligible.reason === 'sync_conflict' ? 'conflict' : eligible.reason as RatingRejected['code'], 'This card is unavailable for rating');
  if (card.kind === 'listening' && !context.listening?.canRate(card.id)) throw new RatingRejected('deferred', 'Play this listening card before rating');
  const result = context.core.call<Scheduled>(1, { card: card.card, rating: request.rating, now: request.now,
    timezone: request.timezone, latest_review_at: latestTime(state), retention_percent: state.settings.retention_percent });
  const group = new WriteGroup(state, context.core), identity = identityFor(state, 'card', card.id);
  group.append(identity, { op_type: 'card.rate', payload: { rating: request.rating, reviewed_at: String(request.now), timezone: request.timezone,
    learning_day: eligible.learning_day, quota: eligible.quota, before_state: wireCard(card.card), result: { ...result, card: wireCard(result.card) } } });
  const sync_record = group.writes.find((write) => write.store === 'sync_outbox')!.value as Oplog;
  const order = state.ratings.reduce((max, row) => Math.max(max, row.order), state.local.rating_order ?? 0) + 1;
  const rating: StoredRating = { key: request.operation, request, result, before_state: card.card, learning_day: eligible.learning_day,
    quota: eligible.quota, active: true, undone: false, order, sync_record };
  const updated = { ...card, revision: card.revision + 1, card: result.card };
  group.writes.push({ store: 'cards', value: updated }, { store: 'ratings', value: rating });
  return { card, updated, writes: group.finish({ ...state.local, rating_order: order, undo_blocked: false }) };
}

export async function rate(context: WebContext, input: RateRequest): Promise<ReviewProgress> {
  const request = rateRequestSchema.parse(input), original = { ...request, now: nowSeconds() };
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db), previous = replay(state, request);
    if (previous) return previous;
    const plan = prepareRating(context, state, original);
    try { await commitWrites(context.db, { revision: state.local.revision, card: plan.card }, plan.writes); context.changed(); return progress(plan.updated); }
    catch (cause) {
      if (cause instanceof CardRevisionConflict) throw new RatingRejected('conflict', cause.message);
      if (!(cause instanceof StalePreparation) || attempt === 3) throw cause;
    }
  }
  throw new RatingRejected('conflict', 'Concurrent rating could not commit');
}

export function latestRating(state: State) {
  return state.ratings.filter((row) => row.active).reduce<StoredRating | undefined>((latest, row) => !latest || row.order > latest.order ? row : latest, undefined);
}
export function undoTarget(state: State) {
  const latest = latestRating(state);
  if (state.local.undo_blocked || !latest || latest.undone) return null;
  const card = state.cards.find((row) => row.id === latest.request.card_id);
  return card && card.revision === (latest.projected_revision ?? latest.request.expected_revision + 1) && !state.lockedCards.includes(card.id) ? latest.key : null;
}
function prepareUndo(context: WebContext, state: State, { operation, ratingOperation }: { readonly operation: string; readonly ratingOperation: string }) {
  const retry = state.ratings.find((row) => row.undo_operation === operation);
  if (retry) {
    if (retry.key !== ratingOperation) throw new UndoRejected('Undo operation already used');
    return null;
  }
  if (undoTarget(state) !== ratingOperation) throw new UndoRejected('Rating is no longer available for undo');
  const latest = latestRating(state)!, card = state.cards.find((row) => row.id === latest.request.card_id)!;
  const group = new WriteGroup(state, context.core);
  group.append(identityFor(state, 'card', card.id), { op_type: 'card.undo', payload: { rating_op_id: latest.sync_record.op_id,
    restored_state: wireCard(latest.before_state), undone_at: String(nowSeconds()) } });
  const undo_record = group.writes.find((write) => write.store === 'sync_outbox')!.value as Oplog;
  group.writes.push({ store: 'cards', value: { ...card, revision: card.revision + 1, card: latest.before_state } },
    { store: 'ratings', value: { ...latest, undone: true, undo_operation: operation, undo_record } });
  return { card, writes: group.finish(state.local) };
}
export async function undo(context: WebContext, operation: string, ratingOperation: string) {
  if (![operation, ratingOperation].every((value) => typeof value === 'string' && value.length > 0 && value.length <= 128)) throw new UndoRejected('Invalid undo request');
  for (let attempt = 0; attempt < 4; attempt++) {
    const state = await readState(context.db), plan = prepareUndo(context, state, { operation, ratingOperation });
    if (!plan) return { queue_rebuilt: false };
    try { await commitWrites(context.db, { revision: state.local.revision, card: plan.card }, plan.writes); context.changed(); return { queue_rebuilt: false }; }
    catch (cause) {
      if (cause instanceof CardRevisionConflict) throw new UndoRejected(cause.message);
      if (!(cause instanceof StalePreparation) || attempt === 3) throw cause;
    }
  }
  throw new UndoRejected('Rating changed before undo');
}

function queueFacts(context: WebContext, state: State, { now, timezone, skipped }: { readonly now: number; readonly timezone: string; readonly skipped: readonly number[] }) {
  const base = { mode: 'candidates', now, timezone, scope: state.scope, latest: latestTime(state) };
  const ranked: Ranked[] = [];
  for (const rows of batches(state.cards.map((card) => candidate(state, card)), base)) {
    ranked.push(...context.core.call<Ranked[]>(13, { ...base, candidates: rows,
      deferred_ids: rows.filter((card) => (card.kind === 'listening' && !context.listening?.canQueue()) || skipped.includes(card.id)).map((card) => card.id) }));
  }
  const groups = [0, 1, 2, 3].map((group) => ranked.filter((row) => row.rank?.group === group)
    .sort((a, b) => a.rank!.key < b.rank!.key ? -1 : a.rank!.key > b.rank!.key ? 1 : 0));
  return { groups, blocked: blockedReasons(ranked) };
}
function blockedReasons(ranked: readonly Ranked[]) {
  const blocked = new Map<string, { reason: string; count: number; available_at: number | null }>();
  for (const row of ranked) {
    if (!row.reason) continue;
    const prior = blocked.get(row.reason);
    blocked.set(row.reason, { reason: row.reason, count: (prior?.count ?? 0) + 1,
      available_at: row.available_at === null ? prior?.available_at ?? null : Math.min(prior?.available_at ?? row.available_at, row.available_at) });
  }
  return blocked;
}
interface WindowPlan { readonly positions: readonly [number, number][]; readonly admitted_count: number;
  readonly reason: QueueView['queue']['reason']; readonly available_at: number | null }
function queueWindow(state: State, groups: readonly Ranked[][], selected: WindowPlan) {
  const cards = selected.positions.map(([group, index]) => state.cards.find((card) => card.id === groups[group][index].id)!);
  const window = cards.map((card) => ({ card: { id: card.id, vocabulary_id: card.vocabulary_id, kind: card.kind },
    record: (card.kind === 'grammar' ? state.grammar.find((row) => row.id === card.vocabulary_id) : state.records.find((row) => row.id === card.vocabulary_id))!,
    progress: progress(card), version: null, content_hash: null, audio: null }));
  return window;
}
export async function queue(context: WebContext, skipped: readonly number[] = []): Promise<QueueView> {
  const state = await readState(context.db), now = nowSeconds(), timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const limits = usage(context, state, { now, timezone }), { groups, blocked } = queueFacts(context, state, { now, timezone, skipped });
  const selected = context.core.call<WindowPlan>(13, { mode: 'window', counts: groups.map((group) => group.length), settings: state.settings,
    used_new: limits.new_cards, used_review: limits.review_cards, offset: 0, limit: 4, now, timezone, scope: state.scope, blocked: [...blocked.values()] });
  const window = queueWindow(state, groups, selected);
  if (!window.length && blocked.has('sync_conflict')) throw new RatingRejected('conflict', 'Resolve the card’s sync conflict before continuing review');
  return { queue: { cards: window.map((row) => row.card), reason: selected.reason,
    available_at: selected.available_at }, record: window[0]?.record ?? null,
    window, audio_pending: false, audio_error: null, audio_vocabulary_id: null,
    summary: { scope: state.scope, admitted_count: selected.admitted_count, audio_pending_count: 0, missing_vocabulary_ids: [],
      verification_pending: false, learning_day: limits.learning_day, timezone, revision: state.local.revision, unknown_legacy: false },
    delta: { before_revision: null, after_revision: state.local.revision, removed: [], order: window.map((entry) => entry.card.id) },
    metrics: { metadata_candidates: 0, strict_probes: 0, compressed_bytes: 0, payload_bytes: new TextEncoder().encode(JSON.stringify(window)).length,
      validation_wait_ms: 0, metadata_loaded_rows: state.cards.length, parsed_progress: state.cards.length, metadata_rebuilt: true,
      rebuild_reason: 'web_snapshot', database_ms: 0 } };
}
