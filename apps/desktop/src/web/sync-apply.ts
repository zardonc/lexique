import { JsonEntry } from './wasm';
import type { LearningCore } from './wasm';
import type { Conflict, Entity, OperationRecord, WireRecord, HistoryRecord } from './sync-types';
import { entityOf, entityKey, payload, localCard } from './sync-snapshot';
import type { LearningRow, WireCard } from './sync-snapshot';
import { canonicalJson } from './vocabulary';

interface Decision { readonly blocked: boolean; readonly deactivate_incoming: boolean; readonly conflicts: readonly Conflict[] }
interface Alias { readonly entity_kind: Entity['entity_kind']; readonly alias_sync_id: string; readonly canonical_sync_id: string; readonly generation: string }
type SchedulingSetting = { readonly setting: { readonly key: string; readonly value: unknown }; readonly clock: unknown };
export function contentValue(row: WireRecord): { kind: string; value: unknown } | undefined {
  const item = row.payload as Record<string, unknown>;
  if (['vocabulary', 'grammar', 'category'].includes(row.record_type)) return { kind: row.record_type, value: item.content };
  if (row.record_type === 'card' && item.progress) return { kind: 'card_progress', value: item.progress };
}
export class Exchange {
  rows: WireRecord[];
  readonly operations: Map<string, OperationRecord>;
  constructor(readonly core: LearningCore, input: { readonly rows: readonly WireRecord[]; readonly operations: readonly OperationRecord[] }) {
    this.rows = structuredClone([...input.rows]); this.operations = new Map(input.operations.map((row) => [row.op_id, row]));
  }
  canonical(entity: Pick<Entity, 'entity_kind' | 'sync_id'>): string {
    let id = entity.sync_id; const seen = new Set<string>();
    for (;;) {
      if (seen.has(id)) throw new Error('Sync identity alias cycle'); seen.add(id);
      const alias = this.rows.filter((row) => row.record_type === 'identity_alias').map((row) => payload<Alias>(row))
        .find((row) => row.entity_kind === entity.entity_kind && row.alias_sync_id === id);
      if (!alias) return id; id = alias.canonical_sync_id;
    }
  }
  find(entity: Pick<Entity, 'entity_kind' | 'sync_id'>) {
    const id = this.canonical(entity);
    return this.rows.find((row) => { const e = entityOf(row); return e !== undefined && e.entity_kind === entity.entity_kind && e.sync_id === id; });
  }
  hasEquivalent(op: OperationRecord) { return this.same(op) !== undefined; }
  reference(row: WireRecord): WireRecord {
    if (row.record_type === 'card') { const p = payload<WireCard>(row); return { ...row, payload: { ...p, record: { ...p.record,
      record_sync_id: this.canonical({ entity_kind: p.record.record_kind, sync_id: p.record.record_sync_id }) } } }; }
    const p = row.payload as Record<string, unknown>;
    if (['rating', 'undo'].includes(row.record_type)) return { ...row, payload: { ...p, card_sync_id: this.canonical({ entity_kind: 'card', sync_id: String(p.card_sync_id) }) } };
    if (row.record_type === 'membership') return { ...row, payload: { ...p,
      record_sync_id: this.canonical({ entity_kind: p.record_kind as Entity['entity_kind'], sync_id: String(p.record_sync_id) }),
      category_sync_id: this.canonical({ entity_kind: 'category', sync_id: String(p.category_sync_id) }) } };
    return row;
  }
  context() {
    const baselines: Record<string, unknown[]> = {}, history: Record<string, WireRecord> = {};
    for (const row of this.rows) {
      const entity = entityOf(row), value = contentValue(row);
      if (entity?.parent_op_id && value) (baselines[entity.parent_op_id] ??= []).push(value);
      if (['rating', 'undo'].includes(row.record_type)) history[payload<{ op_id: string }>(row).op_id] = row;
    }
    return { operations: Object.fromEntries(this.operations), baselines, history, baseline_history: {} };
  }
  conflict(conflict: Conflict | null) {
    if (!conflict) return;
    this.rows = this.rows.filter((row) => row.record_type !== 'conflict' || payload<Conflict>(row).conflict_id !== conflict.conflict_id);
    this.rows.push({ record_type: 'conflict', payload: conflict as unknown as Record<string, unknown> });
  }
  apply(original: OperationRecord) {
    const op = original.entity ? { ...original, entity: { ...original.entity, sync_id: this.canonical(original.entity) } } : original;
    if (op.operation.op_type === 'settings.set_scheduling') { this.mergeSettings(op.operation.payload as SchedulingSetting); this.operations.set(op.op_id, original); return; }
    if (!op.entity) throw new Error('Remote operation needs an entity');
    if (op.operation.op_type === 'conflict.resolve') { this.resolve(op); this.operations.set(op.op_id, original); return; }
    if (this.deleted(op)) { this.operations.set(op.op_id, original); return; }
    const decision = this.detect(op);
    for (const conflict of decision.conflicts) this.conflict(conflict);
    if (op.operation.op_type === 'card.rate' || op.operation.op_type === 'card.undo') this.history(op, !decision.deactivate_incoming);
    if (!decision.blocked) this.write(op);
    this.operations.set(op.op_id, original);
  }
  private detect(op: OperationRecord) {
    const row = this.find(op.entity!), local = row ? entityOf(row) : undefined;
    return this.core.call<Decision>(JsonEntry.syncDecision, { action: 'conflict', context: this.context(), incoming: op, local: local ?? null,
      candidates: [...this.operations.values()].filter((candidate) => candidate.entity && candidate.entity.entity_kind === op.entity!.entity_kind && this.canonical(candidate.entity) === op.entity!.sync_id) });
  }
  tombstoneFor(entity: Pick<Entity, 'entity_kind' | 'sync_id'>) {
    return this.rows.filter((row) => row.record_type === 'sync_tombstone').map((row) => payload<Entity & { deleted_by_op: string }>(row))
      .find((row) => row.entity_kind === entity.entity_kind && this.canonical(row) === this.canonical(entity));
  }
  blockingTombstone(entity: Entity) {
    const tombstone = this.tombstoneFor(entity);
    return this.core.call<boolean>(JsonEntry.syncDecision, { action: 'delete', generation: entity.generation, deleted_generation: tombstone?.generation ?? null }) ? tombstone : undefined;
  }
  private deleted(op: OperationRecord): boolean {
    const tombstone = this.blockingTombstone(op.entity!);
    if (!tombstone) return false;
    if (['vocab.upsert', 'grammar.upsert', 'grammar.upsert_card', 'card.rate', 'card.undo'].includes(op.operation.op_type)) {
      this.conflict(this.core.call<Conflict | null>(JsonEntry.syncDecision, { action: 'deleted_conflict', context: this.context(), incoming: op, deletion: tombstone!.deleted_by_op }));
      if (['card.rate', 'card.undo'].includes(op.operation.op_type)) this.history(op, false);
      if (op.operation.op_type === 'card.rate') this.retainRating(op);
      if (op.operation.op_type === 'card.undo') this.removeUsage(String(op.operation.payload.rating_op_id));
    }
    return true;
  }
  mergeSettings(incoming: SchedulingSetting) {
    const current = this.rows.find((row) => row.record_type === 'settings' && payload<typeof incoming>(row).setting.key === incoming.setting.key);
    const wins = !current || this.core.call<{ incoming_wins: boolean }>(JsonEntry.syncDecision, { action: 'clock', incoming: incoming.clock,
      current: payload<typeof incoming>(current).clock, now: Date.now() }).incoming_wins;
    if (wins) { if (current) this.rows.splice(this.rows.indexOf(current), 1); this.rows.push({ record_type: 'settings', payload: incoming }); }
  }
  private facts(op: OperationRecord) {
    const e = op.entity!, p = op.operation.payload, local = this.find(e), index = (row: WireRecord | undefined) => row ? this.rows.indexOf(row) + 1 : null;
    const record = this.find({ entity_kind: p.record_kind as Entity['entity_kind'], sync_id: String(p.record_sync_id) });
    const category = this.find({ entity_kind: 'category', sync_id: String(p.category_sync_id) });
    const card = p.card_sync_id ? this.find({ entity_kind: 'card', sync_id: String(p.card_sync_id) }) : undefined;
    const same = this.same(op);
    return { local: index(local), same: index(same), record: index(record), category: index(category), record_deleted: this.hasTombstone(String(p.record_sync_id)),
      category_deleted: this.hasTombstone(String(p.category_sync_id)), owner_deletion: this.ownerDeletion(p), card: index(card), card_owner: card ? index(this.find({ entity_kind: 'grammar', sync_id: payload<WireCard>(card).record.record_sync_id })) : null,
      progress: local?.record_type === 'card' ? payload<WireCard>(local).progress : null, rating_ids: this.rows.filter((row) => row.record_type === 'rating').map((row) => payload<{ op_id: string }>(row).op_id) };
  }
  private ownerDeletion(p: Record<string, unknown>) {
    const row = this.rows.find((row) => row.record_type === 'sync_tombstone' && payload<Entity>(row).entity_kind === p.record_kind && payload<Entity>(row).sync_id === p.record_sync_id);
    if (!row) return null; const tombstone = payload<{ deleted_by_op: string; deleted_at: string }>(row); return [tombstone.deleted_by_op, Number(tombstone.deleted_at)];
  }
  private hasTombstone(id: string) { return this.rows.some((row) => row.record_type === 'sync_tombstone' && payload<{ sync_id: string }>(row).sync_id === id); }
  private same(op: OperationRecord): WireRecord | undefined {
    const p = op.operation.payload;
    if (op.operation.op_type === 'vocab.upsert') return this.rows.find((row) => row.record_type === 'vocabulary' && String(payload<LearningRow>(row).content.headword).normalize('NFC') === String(p.headword).normalize('NFC'));
    if (['category.create', 'category.rename'].includes(op.operation.op_type)) return this.rows.find((row) => row.record_type === 'category' && payload<LearningRow>(row).content.name_key === p.name_key);
    if (op.operation.op_type === 'card.ensure') return this.rows.find((row) => row.record_type === 'card' && canonicalJson(payload<WireCard>(row).record) ===
      canonicalJson({ ...p, record_sync_id: this.canonical({ entity_kind: p.record_kind as Entity['entity_kind'], sync_id: String(p.record_sync_id) }) }));
  }
  private write(op: OperationRecord) {
    if (op.operation.op_type.endsWith('.delete')) { this.remove(op); return; }
    const plan = this.core.call<{ DeletedCard?: { operation: string; at: number } }>(JsonEntry.syncDecision, { action: 'plan', incoming: op, facts: this.facts(op) });
    if (plan.DeletedCard) { this.tombstone({ ...op, op_id: plan.DeletedCard.operation, operation: { ...op.operation, payload: { deleted_at: String(plan.DeletedCard.at) } } }, op.entity!); return; }
    const type = op.operation.op_type;
    if (['vocab.upsert', 'grammar.upsert', 'category.create', 'category.rename'].includes(type)) this.content(op);
    else if (type.endsWith('.set_paused')) this.paused(op);
    else if (type === 'category.set_membership') this.membership(op);
    else if (type === 'card.ensure') this.ensure(op);
    else if (type === 'grammar.upsert_card') this.grammarCard(op);
    else if (['card.rate', 'card.undo'].includes(type)) this.progress(op);
    else throw new Error(`Unsupported sync operation: ${type}`);
  }
  private content(op: OperationRecord) {
    const same = this.same(op), e = op.entity!;
    if (same && entityOf(same)!.sync_id !== e.sync_id) {
      const existing = entityOf(same)!, merged = this.core.call<{ canonical: string; aliases: string[] }>(JsonEntry.syncDecision, { action: 'identity', existing, incoming: e });
      if (e.entity_kind === 'vocabulary' && canonicalJson(payload<LearningRow>(same).content) !== canonicalJson(op.operation.payload)) {
        this.conflict(this.core.call(JsonEntry.syncDecision, { action: 'headword_conflict', existing, canonical: merged.canonical, current: payload<LearningRow>(same).content, incoming: op }));
      }
      this.aliases(e.entity_kind, merged, e.generation); return;
    }
    const current = this.find(e), entity = { ...e, parent_op_id: op.op_id };
    this.rows = this.rows.filter((row) => row !== current);
    this.rows.push({ record_type: e.entity_kind, payload: { entity, content: op.operation.payload,
      ...e.entity_kind !== 'category' ? { review_paused: current ? payload<LearningRow>(current).review_paused : false } : {} } });
  }
  private aliases(kind: Entity['entity_kind'], merge: { canonical: string; aliases: string[] }, generation: string) {
    for (const alias of merge.aliases) if (!this.rows.some((row) => row.record_type === 'identity_alias' && payload<Alias>(row).entity_kind === kind && payload<Alias>(row).alias_sync_id === alias))
      this.rows.push({ record_type: 'identity_alias', payload: { entity_kind: kind, alias_sync_id: alias, canonical_sync_id: merge.canonical, generation } });
    this.rows = this.rows.map((row) => {
      const p = row.payload as Record<string, unknown>, e = entityOf(row), remap = (id: unknown) => merge.aliases.includes(String(id)) ? merge.canonical : id;
      if (e?.entity_kind === kind) return { ...row, payload: { ...p, entity: { ...e, sync_id: remap(e.sync_id) } } };
      if (row.record_type === 'membership') return { ...row, payload: { ...p, ...kind === 'category' ? { category_sync_id: remap(p.category_sync_id) } : { record_sync_id: remap(p.record_sync_id) } } };
      if (row.record_type === 'card' && ['vocabulary', 'grammar'].includes(kind)) { const c = payload<WireCard>(row); return { ...row, payload: { ...p, record: { ...c.record, record_sync_id: remap(c.record.record_sync_id) } } }; }
      if (['rating', 'undo'].includes(row.record_type) && kind === 'card') return { ...row, payload: { ...p, card_sync_id: remap(p.card_sync_id) } };
      return row;
    });
    const seen = new Set<string>(); this.rows = this.rows.filter((row) => { const e = entityOf(row); if (!e) return true;
      const key = entityKey(e); if (seen.has(key)) return false; seen.add(key); return true; });
  }
  private paused(op: OperationRecord) { const row = this.find(op.entity!)!;
    this.rows[this.rows.indexOf(row)] = { ...row, payload: { ...row.payload as object, review_paused: op.operation.payload.paused } }; }
  private membership(op: OperationRecord) {
    const p = op.operation.payload, record_sync_id = this.canonical({ entity_kind: p.record_kind as Entity['entity_kind'], sync_id: String(p.record_sync_id) }), category_sync_id = this.canonical({ entity_kind: 'category', sync_id: String(p.category_sync_id) });
    this.rows = this.rows.filter((row) => row.record_type !== 'membership' || !(payload<typeof p>(row).record_sync_id === record_sync_id && payload<typeof p>(row).category_sync_id === category_sync_id));
    if (!this.find({ entity_kind: 'category', sync_id: category_sync_id }) || !this.find({ entity_kind: p.record_kind as Entity['entity_kind'], sync_id: record_sync_id })) return;
    if (p.present) this.rows.push({ record_type: 'membership', payload: { ...p, record_sync_id, category_sync_id } });
  }
  private ensure(op: OperationRecord) {
    const same = this.same(op);
    if (same) { const merged = this.core.call<{ canonical: string; aliases: string[] }>(JsonEntry.syncDecision, { action: 'identity', existing: entityOf(same), incoming: op.entity }); this.aliases('card', merged, op.entity!.generation); return; }
    const p = op.operation.payload;
    this.rows.push({ record_type: 'card', payload: { entity: { ...op.entity!, parent_op_id: op.op_id }, record: { ...p, record_sync_id: this.canonical({ entity_kind: p.record_kind as Entity['entity_kind'], sync_id: String(p.record_sync_id) }) },
      question: null, answer: null, paused: false, progress: { phase: 'new', memory: null, last_review_at: null, due_at: null } } });
  }
  private grammarCard(op: OperationRecord) {
    const row = this.find({ entity_kind: 'card', sync_id: String(op.operation.payload.card_sync_id) })!;
    this.rows[this.rows.indexOf(row)] = { ...row, payload: { ...row.payload as object, question: op.operation.payload.question, answer: op.operation.payload.answer } };
    const note = this.find(op.entity!)!; this.rows[this.rows.indexOf(note)] = { ...note, payload: { ...note.payload as object, entity: { ...op.entity!, parent_op_id: op.op_id } } };
  }
  private progress(op: OperationRecord) {
    const row = this.find(op.entity!)!, p = op.operation.payload;
    const progress = op.operation.op_type === 'card.rate' ? (p.result as { card: unknown }).card : p.restored_state;
    this.rows[this.rows.indexOf(row)] = { ...row, payload: { ...row.payload as object, entity: { ...op.entity!, parent_op_id: op.op_id }, progress } };
    if (op.operation.op_type === 'card.undo') this.rows = this.rows.map((row) => row.record_type === 'rating' && payload<{ op_id: string }>(row).op_id === p.rating_op_id
      ? { ...row, payload: { ...row.payload as object, active: false } } : row);
  }
  private history(op: OperationRecord, active: boolean) {
    const existing = this.rows.find((row) => ['rating', 'undo'].includes(row.record_type) && payload<{ op_id: string }>(row).op_id === op.op_id);
    if (existing) { if (!active) this.rows[this.rows.indexOf(existing)] = { ...existing, payload: { ...existing.payload as object, active } }; return; }
    const type = op.operation.op_type === 'card.rate' ? 'rating' : 'undo';
    this.rows.push({ record_type: type, payload: { op_id: op.op_id, replica_id: op.replica_id, seq: op.seq, card_sync_id: op.entity!.sync_id,
      parent_op_id: op.entity!.parent_op_id, active, [type]: op.operation.payload } });
  }
  private remove(op: OperationRecord) {
    const e = op.entity!, row = this.find(e);
    this.core.call(JsonEntry.syncDecision, { action: 'plan', incoming: op, facts: this.facts(op) });
    if (e.entity_kind !== 'category') this.conflict(this.core.call(JsonEntry.syncDecision, { action: 'deletion_conflict', context: this.context(), incoming: op, local: row ? entityOf(row) : null }));
    const cards = this.rows.filter((row) => row.record_type === 'card' && payload<WireCard>(row).record.record_kind === e.entity_kind && payload<WireCard>(row).record.record_sync_id === e.sync_id);
    this.rows = this.rows.filter((item) => item !== row && !cards.includes(item) && !this.deletedMembership(item, e));
    for (const usage of op.operation.payload.retained_review_usage as Record<string, unknown>[] ?? []) this.storeUsage(usage);
    this.tombstone(op, e);
    for (const card of cards) { this.tombstone(op, entityOf(card)!); this.retainDeletedHistory(op, entityOf(card)!); }
    for (const operation of op.operation.payload.deleted_grammar_operations as string[] ?? []) this.rows.push({ record_type: 'deleted_grammar_operation', payload: operation });
  }
  private retainDeletedHistory(deletion: OperationRecord, card: Entity) {
    const ratings = this.rows.filter((row) => row.record_type === 'rating' && payload<Extract<HistoryRecord, { record_type: 'rating' }>['payload']>(row).card_sync_id === card.sync_id);
    for (const row of ratings) {
      const r = payload<Extract<HistoryRecord, { record_type: 'rating' }>['payload']>(row); if (!r.active) continue;
      const op: OperationRecord = { ...deletion, op_id: r.op_id, replica_id: r.replica_id, seq: r.seq, entity: { ...card, parent_op_id: r.parent_op_id },
        operation: { op_type: 'card.rate', payload: r.rating } };
      const retained = deletion.operation.payload.retained_review_usage as { source_op_id: string }[] ?? [];
      if (!retained.some((usage) => usage.source_op_id === r.op_id)) this.conflict(this.core.call(JsonEntry.syncDecision, { action: 'deleted_conflict', context: this.context(), incoming: op, deletion: deletion.op_id }));
      this.retainRating(op); this.rows[this.rows.indexOf(row)] = { ...row, payload: { ...r, active: false } };
    }
  }
  private retainRating(op: OperationRecord) {
    const rating = op.operation.payload as Extract<HistoryRecord, { record_type: 'rating' }>['payload']['rating'];
    const usage = this.core.call<{ new_cards: number; review_cards: number }>(JsonEntry.learningUsage, { day: rating.learning_day, now: Number(rating.reviewed_at),
      settings: { retention_percent: 80, new_limit: 20, review_limit: 200, new_cards_ignore_review_limit: false }, usage: [], ratings: [{
        learning_day: rating.learning_day, reviewed_at: Number(rating.reviewed_at), timezone: rating.timezone, quota: rating.quota,
        before_state: localCard(rating.before_state), active: true, undone: false }] });
    this.storeUsage({ usage_id: `usage-${op.op_id}`, source_op_id: op.op_id, learning_day: rating.learning_day, reviewed_at: rating.reviewed_at,
      new_cards: String(usage.new_cards), review_cards: String(usage.review_cards) });
  }
  private storeUsage(usage: Record<string, unknown>) {
    if (this.rows.some((row) => row.record_type === 'undo' && payload<{ active: boolean; undo: { rating_op_id: string } }>(row).active && payload<{ undo: { rating_op_id: string } }>(row).undo.rating_op_id === usage.source_op_id)) return;
    if (!this.rows.some((row) => row.record_type === 'retained_review_usage' && payload<typeof usage>(row).usage_id === usage.usage_id)) this.rows.push({ record_type: 'retained_review_usage', payload: usage });
  }
  private removeUsage(source: string) { this.rows = this.rows.filter((row) => row.record_type !== 'retained_review_usage' || payload<{ source_op_id: string }>(row).source_op_id !== source); }
  private deletedMembership(row: WireRecord, e: Entity) {
    if (row.record_type !== 'membership') return false; const edge = row.payload as Record<string, unknown>;
    return e.entity_kind === 'category' ? edge.category_sync_id === e.sync_id : edge.record_kind === e.entity_kind && edge.record_sync_id === e.sync_id;
  }
  private tombstone(op: OperationRecord, entity: Entity) {
    this.rows.push({ record_type: 'sync_tombstone', payload: { entity_kind: entity.entity_kind, sync_id: entity.sync_id, generation: entity.generation,
      deleted_by_op: op.op_id, deleted_at: op.operation.payload.deleted_at, context: null } });
  }
  private resolve(op: OperationRecord) {
    const conflict = this.rows.find((row) => row.record_type === 'conflict' && payload<Conflict>(row).conflict_id === op.operation.payload.conflict_id);
    if (!conflict) throw new Error('Conflict is missing or has changed');
    const result = this.core.call<{ decision: { Apply?: OperationRecord['operation']; CardProgress?: { state: unknown; branch: unknown }; Deleted?: string }; active_history: string[] }>(JsonEntry.syncDecision,
      { action: 'resolve', context: this.context(), incoming: op, conflict: conflict.payload, deleted: !this.find(op.entity!) });
    if (result.decision.Apply) this.write({ ...op, operation: result.decision.Apply });
    if (result.decision.CardProgress) { const row = this.find(op.entity!)!; this.rows[this.rows.indexOf(row)] = { ...row, payload: { ...row.payload as object, progress: result.decision.CardProgress.state, entity: { ...op.entity!, parent_op_id: op.op_id } } };
      this.rows = this.rows.map((row) => ['rating', 'undo'].includes(row.record_type) && payload<{ card_sync_id: string }>(row).card_sync_id === op.entity!.sync_id
        ? { ...row, payload: { ...row.payload as object, active: result.active_history.includes(payload<{ op_id: string }>(row).op_id) } } : row);
    }
    this.rows = this.rows.filter((row) => row !== conflict);
  }
}
