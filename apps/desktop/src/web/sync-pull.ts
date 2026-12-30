import { JsonEntry } from './wasm';
import { readStores, STORES, StalePreparation } from './database';
import type { Write } from './database';
import { readState, randomId } from './state';
import type { State, WebContext } from './state';
import type { Binding, Directory, OperationRecord, WireRecord, Conflict, HistoryRecord, Manifest, Entity } from './sync-types';
import { metadata, frontier, pendingOrigins } from './sync-batches';
import type { Remote } from './sync-remote';
import { selectCheckpoint } from './sync-remote';
import { exportSnapshot, installSyncedSnapshot } from './snapshot';
import type { LearningSnapshot } from './snapshot';
import { learningSnapshot, wireSnapshot, entityOf, payload } from './sync-snapshot';
import type { LearningRow, WireCard } from './sync-snapshot';
import { Exchange } from './sync-apply';
import { canonicalJson } from './vocabulary';
import { previousFrontier } from './sync-membership';

interface PreparedPull { readonly snapshot: LearningSnapshot; readonly state: State; readonly covered: Record<string, string>; readonly heads: readonly string[] }
interface ApplyOptions { readonly binding: Binding; readonly first?: 'merge' | 'replace_local'; readonly revision?: number; readonly rejoin?: boolean;
  readonly beforeInstall?: (prepared: PreparedPull) => Promise<Manifest> }
type Captured = Awaited<ReturnType<typeof readStores>>;
type Checkpoint = ReturnType<typeof selectCheckpoint>;
interface PullState { readonly captured: Captured; readonly state: State; readonly binding: Binding; readonly remote: Remote; readonly checkpoint: Checkpoint }
interface PendingInput extends Omit<PullState, 'captured'> { readonly changed: boolean; readonly replica: string }
interface ExchangeInput extends PullState { readonly prior: LearningSnapshot; readonly old: OperationRecord[]; readonly pending: OperationRecord[];
  readonly first?: ApplyOptions['first'] }
interface ExchangeBaseInput { readonly first?: ApplyOptions['first']; readonly checkpoint: Checkpoint; readonly covered: Record<string, string>;
  readonly localRows: WireRecord[]; readonly epochChanged: boolean; readonly lastCheckpoint?: string }
interface PullProgress extends Pick<PullState, 'captured' | 'remote'> { readonly incoming: ReturnType<typeof applyCommits>;
  readonly covered: Record<string, string>; readonly epochChanged: boolean }
interface ProjectionInput extends PullProgress { readonly binding: Binding; readonly exchange: Exchange }
interface PendingWriteInput extends Pick<PullState, 'captured'> { readonly changed: boolean }
interface UnpublishedInput extends Pick<PullState, 'remote' | 'binding' | 'checkpoint'> { readonly origins: readonly OperationRecord[] }
interface ProjectedInput extends ApplyOptions { readonly replica: string }
type MembershipInput = Pick<PullProgress, 'remote' | 'incoming' | 'covered'> & Pick<PullState, 'checkpoint'>;
type CheckpointInput = Pick<ExchangeBaseInput, 'first' | 'checkpoint' | 'covered' | 'lastCheckpoint'>;
interface CheckpointReplayInput { readonly previous: Remote['checkpoints'][number]; readonly latest: Manifest }
interface RecordsInput { readonly records: readonly OperationRecord[]; readonly covered: Record<string, string>; readonly sequences: Map<string, string> }
interface BaselineRatingInput { readonly row: WireRecord; readonly rows: readonly WireRecord[]; readonly binding: Binding }
interface ConflictResolutionInput { readonly conflict_id: string; readonly selected_op_id?: string; readonly result?: unknown }
export async function applyRemote(context: WebContext, remote: Remote, options: ApplyOptions) {
  for (let attempt = 0; attempt < 4; attempt++) {
    try { return await prepare(context, remote, options); }
    catch (cause) { if (!(cause instanceof StalePreparation) || options.revision !== undefined || attempt === 3) throw cause; }
  }
  throw new Error('Learning data changed during synchronization');
}
async function prepare(context: WebContext, remote: Remote, options: ApplyOptions) {
  const captured = await readStores(context.db, STORES), state = await readState(context.db, captured), prior = await exportSnapshot(context, captured), binding = options.binding;
  const epochChanged = state.sync.dataset_id !== binding.dataset_id || state.sync.epoch !== binding.epoch;
  const replica = state.sync.dataset_id !== binding.dataset_id || options.first === 'replace_local' || options.rejoin ? randomId() : state.sync.replica_id;
  if (options.revision !== undefined && options.revision !== state.local.revision) throw new StalePreparation('Library changed. Prepare the replacement again.');
  const checkpoint = selectCheckpoint(context, remote), old = (captured.get('sync_applied_ops') as { record: OperationRecord }[]).map((row) => row.record).filter((op) => op.dataset_id === binding.dataset_id && op.epoch === binding.epoch);
  validateEpochCheckpoint(epochChanged, checkpoint, remote);
  const pending = options.first === 'replace_local' ? [] : pendingOperations(captured, { state, binding, remote, changed: epochChanged, replica, checkpoint });
  const { exchange, covered } = buildExchange(context, { prior, state, binding, checkpoint, old, pending, remote, first: options.first, captured });
  const incoming = applyCommits(exchange, remote, covered);
  exchange.rows = exchange.rows.map((row) => exchange.reference(row));
  validateComplete(options, incoming.waiting, epochChanged);
  const snapshot = learningSnapshot(exchange.rows, options.first === 'replace_local' ? empty(prior) : prior, context.core);
  const sync = projectedSync(state, { ...options, replica }, pending.length);
  const extra = projectionWrites({ captured, remote, incoming, binding, covered, exchange, epochChanged });
  extra.unshift(...epochReset(epochChanged));
  extra.push(...pendingWrites(options, pending, { changed: epochChanged, captured }));
  extra.push(...membershipWrites({ remote, checkpoint, incoming, covered }));
  if (options.rejoin) {
    context.core.call(JsonEntry.buildSnapshot, { captured_at: Math.floor(Date.now() / 1000), snapshot });
    const manifest = await options.beforeInstall!({ snapshot, state: { ...state, sync }, covered, heads: remoteHeads({ captured, remote, incoming, covered, epochChanged }) });
    extra.unshift(...(['sync_outbox', 'sync_batches', 'sync_upload_sessions'] as const).map((store) => ({ store, clear: true })));
    extra.push({ store: 'sync_applied_ops', clear: true }, { store: 'metadata', remove: 'sync_reconfiguration' }, { store: 'metadata', value: { key: 'sync_status', value: { state: 'synced', error: null } } },
      { store: 'metadata', value: { key: 'sync_heads', value: [manifest.commit_id] } }, { store: 'metadata', value: { key: 'sync_durable_checkpoint', value: manifest } });
  }
  await installSyncedSnapshot(context, snapshot, { revision: state.local.revision, sync, extra, replace: options.first === 'replace_local' });
  return { applied: incoming.applied, waiting: incoming.waiting, conflicts: exchange.rows.filter((row) => row.record_type === 'conflict').length };
}
function validateEpochCheckpoint(changed: boolean, checkpoint: Checkpoint, remote: Remote) {
  if (changed && (!checkpoint || remote.anomalies.length)) throw new Error('Membership checkpoint is incomplete. Local learning was retained.');
}
function validateComplete(options: ApplyOptions, waiting: boolean, epochChanged: boolean) {
  if ((options.first === 'replace_local' || options.rejoin || epochChanged) && waiting) throw new Error('Remote library has a sequence gap. Local learning and outbox were retained.');
}
function pendingWrites(options: ApplyOptions, pending: OperationRecord[], { changed, captured }: PendingWriteInput): Write[] {
  const writes: Write[] = [];
  if (options.first) writes.push({ store: 'metadata', remove: 'sync_new_dataset' });
  const origins: Write = { store: 'metadata', value: { key: 'sync_pending_origins', value: pendingOrigins(captured, options.rejoin || options.first === 'replace_local' ? [] : pending) } };
  if (options.rejoin || options.first === 'replace_local') return [...writes, origins];
  writes.push(origins, ...pending.map((value): Write => ({ store: 'sync_outbox', value })));
  if (changed) return [{ store: 'sync_outbox', clear: true }, ...writes];
  return options.first === 'merge' ? writes : [];
}
function pendingOperations(captured: Captured, { state, binding, remote, changed, replica, checkpoint }: PendingInput): OperationRecord[] {
  const outbox = captured.get('sync_outbox') as OperationRecord[];
  if (!changed) return outbox.map((op) => ({ ...op, dataset_id: binding.dataset_id, epoch: binding.epoch }));
  const sameDataset = state.sync.dataset_id === binding.dataset_id;
  const previous = sameDataset ? previousFrontier(remote, state.sync.epoch) : {};
  const beyond = (op: OperationRecord) => op.epoch === state.sync.epoch && BigInt(op.seq) > BigInt(previous[op.replica_id] ?? '0');
  const applied = sameDataset ? (captured.get('sync_applied_ops') as { record: OperationRecord }[]).map((row) => row.record)
    .filter((op) => op.replica_id === state.sync.replica_id && beyond(op)) : [];
  const unpublished = sameDataset ? outbox.filter(beyond) : unpublishedOperations(outbox, { remote, binding, checkpoint, origins: pendingOrigins(captured, outbox) });
  const records = new Map([...applied, ...unpublished].map((op) => [op.op_id, op]));
  return resequenceOperations([...records.values()], binding, replica);
}
export function resequenceOperations(records: readonly OperationRecord[], binding: Binding, replica: string): OperationRecord[] {
  return records.slice()
    .sort((a, b) => { const left = BigInt(a.seq), right = BigInt(b.seq); return left < right ? -1 : left > right ? 1 : 0; })
    .map((op, index) => ({ ...op, protocol_version: binding.epoch > 1 ? 2 : 1, dataset_id: binding.dataset_id, epoch: binding.epoch, replica_id: replica, seq: String(index + 1) }));
}
function unpublishedOperations(outbox: readonly OperationRecord[], { remote, binding, origins, checkpoint }: UnpublishedInput) {
  const published = new Map(remote.commits.flatMap((commit) => commit.records).map((op) => [op.op_id, op]));
  for (const origin of origins.filter((op) => op.dataset_id === binding.dataset_id && op.epoch <= binding.epoch)) {
    const covered = origin.epoch === binding.epoch ? checkpoint?.manifest.covered_frontier ?? {} : previousFrontier(remote, origin.epoch);
    if (checkpoint && BigInt(origin.seq) <= BigInt(covered[origin.replica_id] ?? '0')) {
      const pending = outbox.find((op) => op.op_id === origin.op_id)!;
      validateOperationContent(pending, origin); if (!published.has(origin.op_id)) published.set(origin.op_id, origin);
    }
  }
  return outbox.filter((op) => {
    const known = published.get(op.op_id);
    if (!known) return true;
    validateOperationContent(op, known);
    return false;
  });
}
function validateOperationContent(op: OperationRecord, known: OperationRecord) {
  const original = { ...op, protocol_version: known.protocol_version, dataset_id: known.dataset_id, epoch: known.epoch, replica_id: known.replica_id, seq: known.seq };
  if (canonicalJson(original) !== canonicalJson(known)) throw new Error('Operation identity collision. Pending operations were retained.');
}
function projectedSync(state: State, { binding, first, rejoin, replica }: ProjectedInput, pending: number) {
  const sync = { ...state.sync, dataset_id: binding.dataset_id, epoch: binding.epoch, replica_id: replica };
  if (first === 'replace_local' || rejoin) return { ...sync, next_seq: '1' };
  return state.sync.dataset_id !== binding.dataset_id || state.sync.epoch !== binding.epoch ? { ...sync, next_seq: String(pending + 1) } : sync;
}
function membershipWrites({ remote, checkpoint, incoming, covered }: MembershipInput): Write[] {
  const writes: Write[] = [{ store: 'metadata', value: { key: 'sync_membership', value: remote.membership ?? null } }, { store: 'metadata', value: { key: 'sync_acks', value: remote.acks ?? [] } }];
  writes.push(...gcMembershipWrites(remote, checkpoint));
  if (checkpoint && !incoming.waiting && !remote.anomalies.length && Object.entries(checkpoint.manifest.covered_frontier).every(([r, s]) => BigInt(covered[r] ?? '0') >= BigInt(s))) {
    writes.push({ store: 'metadata', value: { key: 'sync_durable_checkpoint', value: checkpoint.manifest } });
  }
  return writes;
}
function gcMembershipWrites(remote: Remote, checkpoint: Checkpoint): Write[] {
  const writes: Write[] = [], dataset_id = checkpoint?.manifest.dataset_id ?? remote.commits[0]?.manifest.dataset_id;
  if (remote.replacement) writes.push({ store: 'metadata', value: { key: `sync_gc_proof:${remote.replacement.dataset_id}`, value: remote.replacement.commit_id } });
  if (dataset_id) writes.push({ store: 'metadata', value: { key: 'sync_known_replicas', value: { dataset_id, replicas: remote.known_replicas ?? [] } } });
  return writes;
}
function epochReset(changed: boolean): Write[] { return changed ? [{ store: 'sync_applied_ops', clear: true }, { store: 'sync_batches', clear: true }, { store: 'sync_upload_sessions', clear: true },
  { store: 'metadata', value: { key: 'sync_checkpoint_batch', value: undefined } }] : []; }
function buildExchange(context: WebContext, input: ExchangeInput) {
  const { prior, state, binding, checkpoint, old, pending, remote, first, captured } = input;
  validateReplacement(first, remote, checkpoint);
  const { rebase, covered, base } = exchangeBase({ first, checkpoint, epochChanged: state.sync.dataset_id !== binding.dataset_id || state.sync.epoch !== binding.epoch, covered: frontier(captured), localRows: wireSnapshot(prior, state, binding),
    lastCheckpoint: metadata<Manifest>(captured, 'sync_durable_checkpoint')?.commit_id });
  const operations = first === 'replace_local' ? [] : [...old, ...pending];
  const exchange = new Exchange(context.core, { rows: base, operations });
  if (first === 'merge' && checkpoint) {
    mergeCheckpoint(exchange, checkpoint.rows, binding);
    replayLocal(exchange, pending.filter(op => op.operation.op_type === 'category.set_membership'), covered);
  }
  if (!first && rebase) replayLocal(exchange, operations, covered);
  return { exchange, covered };
}
function validateReplacement(first: 'merge' | 'replace_local' | undefined, remote: Remote, checkpoint: Checkpoint) {
  if (first === 'replace_local' && (!checkpoint || remote.anomalies.length)) throw new Error('Remote library is incomplete or damaged. Local learning and outbox were retained.');
}
function exchangeBase(input: ExchangeBaseInput) {
  const { first, checkpoint, localRows } = input, rebase = input.epochChanged || needsCheckpoint(input);
  return { rebase, covered: checkpoint && (first || rebase) ? { ...checkpoint.manifest.covered_frontier } : input.covered,
    base: checkpoint && rebase && first !== 'merge' ? checkpoint.rows.filter((row) => row.record_type !== 'header') : localRows };
}
function needsCheckpoint({ first, checkpoint, covered, lastCheckpoint }: CheckpointInput) {
  if (!checkpoint || first === 'merge') return false;
  return first === 'replace_local' || checkpoint.manifest.commit_id !== lastCheckpoint || Object.entries(checkpoint.manifest.covered_frontier).some(([replica, seq]) => BigInt(seq) > BigInt(covered[replica] ?? '0'));
}
function empty(prior: LearningSnapshot): LearningSnapshot {
  return { ...prior, records: [], grammar_records: [], categories: [], cards: [], progress: [], ratings: [], save_operations: [], grammar_save_operations: [],
    grammar_exchange_identities: [], deleted_grammar_operations: [], retained_review_usage: [], paused_vocabulary_ids: [], identities: prior.identities,
    sync_learning: { identities: [], history: [], conflicts: [], aliases: [], tombstones: [], retained_usage: [] } };
}
function replayLocal(exchange: Exchange, operations: readonly OperationRecord[], covered: Record<string, string>) {
  const unique = [...new Map(operations.map((op) => [op.op_id, op])).values()].sort((a, b) => a.replica_id.localeCompare(b.replica_id) || (BigInt(a.seq) < BigInt(b.seq) ? -1 : 1));
  for (const op of unique) if (BigInt(op.seq) > BigInt(covered[op.replica_id] ?? '0')) exchange.apply(op);
}
function applyCommits(exchange: Exchange, remote: Remote, covered: Record<string, string>) {
  let applied = 0, segments = 0; const pending = [...remote.commits], seen = new Set<string>(), sequences = new Map<string, string>();
  for (const op of exchange.operations.values()) checkSequence(sequences, op);
  while (pending.length) {
    const index = pending.findIndex(({ manifest }) => BigInt(manifest.objects[0].start_seq!) <= BigInt(covered[manifest.replica_id] ?? '0') + 1n &&
      Object.entries(manifest.covered_frontier).every(([replica, seq]) => replica === manifest.replica_id || BigInt(covered[replica] ?? '0') >= BigInt(seq)));
    if (index < 0) break;
    const commit = pending.splice(index, 1)[0]; seen.add(commit.manifest.commit_id);
    const count = applyRecords(exchange, { records: commit.records, covered, sequences }); applied += count;
    if (count) segments += commit.manifest.objects.length;
  }
  return { applied, segments, waiting: pending.length > 0, seen };
}
export function replayCheckpoint(context: WebContext, remote: Remote, { previous, latest }: CheckpointReplayInput) {
  const exchange = new Exchange(context.core, { rows: previous.rows.filter((r) => r.record_type !== 'header'), operations: [] });
  const covered = { ...previous.manifest.covered_frontier };
  const commits = remote.commits.filter(({ manifest }) => BigInt(manifest.objects[0].start_seq!) <= BigInt(latest.covered_frontier[manifest.replica_id] ?? '0'))
    .map((c) => ({ ...c, records: c.records.filter((o) => BigInt(o.seq) <= BigInt(latest.covered_frontier[o.replica_id] ?? '0')) }));
  const incoming = applyCommits(exchange, { ...remote, commits }, covered);
  return { records: exchange.rows.map((r) => exchange.reference(r)), covered, waiting: incoming.waiting };
}
function applyRecords(exchange: Exchange, { records, covered, sequences }: RecordsInput) {
  let applied = 0;
  for (const op of records) {
    checkSequence(sequences, op);
    const known = exchange.operations.get(op.op_id);
    if (known && canonicalJson(known) !== canonicalJson(op)) throw new Error('Operation identity collision. Pending operations were retained.');
    if (BigInt(op.seq) <= BigInt(covered[op.replica_id] ?? '0')) continue;
    if (BigInt(op.seq) !== BigInt(covered[op.replica_id] ?? '0') + 1n) throw new Error('Remote operation sequence gap');
    exchange.apply(op); covered[op.replica_id] = op.seq; applied++;
  }
  return applied;
}
function checkSequence(sequences: Map<string, string>, op: OperationRecord) {
  const key = `${op.replica_id}:${op.seq}`, previous = sequences.get(key);
  if (previous && previous !== op.op_id) throw new Error('Replica sequence identity collision. Pending operations were retained.');
  sequences.set(key, op.op_id);
}
function projectionWrites(input: ProjectionInput): Write[] {
  const { captured, remote, incoming, binding, covered, exchange } = input;
  const progress = input.epochChanged ? { operations: 0, segments: 0 } : metadata<{ operations: number; segments: number }>(captured, 'sync_checkpoint_progress') ?? { operations: 0, segments: 0 };
  const writes: Write[] = [{ store: 'metadata', value: { key: 'sync_binding', value: binding } }, { store: 'metadata', value: { key: 'sync_directory', value: remote.directory } },
    { store: 'metadata', value: { key: 'sync_anomalies', value: remote.anomalies } }, { store: 'sync_remote_frontiers', value: { key: 'frontier', frontier: covered } },
    { store: 'metadata', value: { key: 'sync_heads', value: remoteHeads(input) } },
    { store: 'metadata', value: { key: 'sync_checkpoint_progress', value: { operations: progress.operations + incoming.applied, segments: progress.segments + incoming.segments } } }];
  for (const op of exchange.operations.values()) writes.push({ store: 'sync_applied_ops', value: { key: op.op_id, record: op } });
  for (const row of exchange.rows.filter((row) => row.record_type === 'settings')) { const p = payload<{ setting: { key: string }; clock: object }>(row); writes.push({ store: 'sync_settings_clock', value: { key: p.setting.key, ...p.clock } }); }
  return writes;
}
function remoteHeads(input: PullProgress) {
  const { captured, remote, incoming, covered } = input, admitted = [...remote.commits.filter((row) => incoming.seen.has(row.manifest.commit_id)),
    ...remote.checkpoints.filter((row) => Object.entries(row.manifest.covered_frontier).every(([replica, seq]) => BigInt(seq) <= BigInt(covered[replica] ?? '0')))];
  const heads = new Set([...(input.epochChanged ? [] : metadata<string[]>(captured, 'sync_heads') ?? []), ...admitted.map((row) => row.manifest.commit_id)]);
  for (const row of admitted) for (const parent of row.manifest.parent_commit_ids) heads.delete(parent); return [...heads].sort();
}
export async function cachedDirectory(context: WebContext): Promise<Directory | undefined> {
  return metadata<Directory>(await readStores(context.db, ['metadata']), 'sync_directory');
}
function checkpointOperation(row: WireRecord, binding: Binding): OperationRecord | undefined {
  const entity = entityOf(row); if (!entity) return undefined;
  const e = { ...entity, parent_op_id: null }, op_id = entity.parent_op_id ?? `baseline-${entity.sync_id}`;
  const p = payload<LearningRow>(row), type = { vocabulary: 'vocab.upsert', grammar: 'grammar.upsert', category: 'category.create', card: 'card.ensure' }[row.record_type];
  if (!type) return undefined;
  return { protocol_version: 1, dataset_id: binding.dataset_id, epoch: binding.epoch, replica_id: binding.dataset_id, seq: '1', op_id,
    tx_group_id: binding.dataset_id, entity: e, created_at: new Date().toISOString(), operation: { op_type: type, payload: row.record_type === 'card' ? payload<WireCard>(row).record : p.content } };
}
function mergeCheckpoint(exchange: Exchange, rows: readonly WireRecord[], binding: Binding) {
  for (const original of rows.filter(row => row.record_type !== 'membership')) {
    const row = exchange.reference(original);
    if (row.record_type === 'header') continue;
    const entity = entityOf(row);
    if (!entity) { mergeFact(exchange, row); continue; }
    if (exchange.blockingTombstone(entity)) continue;
    const current = exchange.find(entity);
    const incoming = checkpointOperation(row, binding);
    if (!current && insertBaseline(exchange, row, incoming)) continue;
    if (baselineUnchanged(current, row)) continue;
    if (!incoming) continue;
    exchange.apply(incoming); exchange.operations.delete(incoming.op_id);
    if (row.record_type === 'card') mergeBaselineRating(exchange, { row, rows, binding });
  }
  mergeCheckpointMemberships(exchange, rows);
}
function mergeCheckpointMemberships(exchange: Exchange, rows: readonly WireRecord[]) {
  for (const original of rows.filter(row => row.record_type === 'membership')) {
    const row = exchange.reference(original), edge = payload<{ record_kind: Entity['entity_kind']; record_sync_id: string; category_sync_id: string }>(row);
    const owners = [{ entity_kind: edge.record_kind, sync_id: edge.record_sync_id }, { entity_kind: 'category' as const, sync_id: edge.category_sync_id }];
    if (owners.some(entity => !exchange.find(entity) && exchange.tombstoneFor(entity))) continue;
    mergeFact(exchange, row);
  }
}
function baselineUnchanged(current: WireRecord | undefined, row: WireRecord) {
  return current && entityOf(row)?.parent_op_id === entityOf(current)?.parent_op_id && baselineJson(row) === baselineJson(current);
}
function baselineJson(row: WireRecord) {
  return JSON.stringify(JSON.parse(canonicalJson(row)), (key, value: unknown) => {
    if (key === 'parameters' && Array.isArray(value)) return value.map((item: number) => Math.fround(item));
    return (key === 'difficulty' || key === 'stability') && typeof value === 'number' ? Math.fround(value) : value;
  });
}
function mergeBaselineRating(exchange: Exchange, { row, rows, binding }: BaselineRatingInput) {
  const card = payload<WireCard>(row), history = rows.find((row) => row.record_type === 'rating' && payload<{ op_id: string }>(row).op_id === card.entity.parent_op_id);
  if (!history) return;
  const r = payload<Extract<HistoryRecord, { record_type: 'rating' }>['payload']>(history);
  const op: OperationRecord = { protocol_version: 1, dataset_id: binding.dataset_id, epoch: binding.epoch, replica_id: r.replica_id, seq: r.seq,
    op_id: r.op_id, tx_group_id: binding.dataset_id, created_at: new Date(Number(r.rating.reviewed_at) * 1000).toISOString(),
    entity: { ...card.entity, parent_op_id: r.parent_op_id }, operation: { op_type: 'card.rate', payload: r.rating } };
  exchange.apply(op); exchange.operations.delete(op.op_id);
}
function insertBaseline(exchange: Exchange, row: WireRecord, incoming: OperationRecord | undefined) {
  if (incoming && exchange.hasEquivalent(incoming)) return false;
  exchange.rows.push(structuredClone(row)); return true;
}
function mergeFact(exchange: Exchange, row: WireRecord) {
  if (row.record_type === 'settings') { exchange.mergeSettings(payload<{ setting: { key: string; value: unknown }; clock: unknown }>(row)); return; }
  const p = row.payload as Record<string, unknown>, existing = exchange.rows.find((item) => item.record_type === row.record_type && (
    p.op_id ? payload<typeof p>(item).op_id === p.op_id : canonicalJson(item) === canonicalJson(row)));
  if (existing) { if (p.op_id && baselineJson({ ...existing, payload: historyContent(existing) }) !== baselineJson({ ...row, payload: historyContent(row) })) throw new Error('Checkpoint history identity collision'); return; }
  exchange.rows.push(structuredClone(row));
}
function historyContent(row: WireRecord) { const value = { ...row.payload as object } as Record<string, unknown>; delete value.active; return value; }
export async function resolveConflict(context: WebContext, binding: Binding, input: ConflictResolutionInput) {
  const captured = await readStores(context.db, STORES), state = await readState(context.db, captured), snapshot = await exportSnapshot(context, captured);
  const operations = [...captured.get('sync_outbox') as OperationRecord[], ...(captured.get('sync_applied_ops') as { record: OperationRecord }[]).map((row) => row.record)];
  const exchange = new Exchange(context.core, { rows: wireSnapshot(snapshot, state, binding), operations }), conflict = exchange.rows.find((row) => row.record_type === 'conflict' && payload<Conflict>(row).conflict_id === input.conflict_id);
  if (!conflict) throw new Error('Conflict is missing or changed');
  const c = payload<Conflict>(conflict), branch = [c.branch_a, c.branch_b].find((row) => row.op_ids[0] === input.selected_op_id);
  if (input.selected_op_id && !branch) throw new Error('Selected branch is outside this conflict');
  const op = context.core.call<OperationRecord>(JsonEntry.buildOperation, { host: { now: Math.floor(Date.now() / 1000), id: randomId() }, dataset_id: binding.dataset_id, epoch: binding.epoch,
    replica_id: state.sync.replica_id, seq: state.sync.next_seq, tx_group_id: randomId(), entity: c.entity,
    operation: { op_type: 'conflict.resolve', payload: { conflict_id: c.conflict_id, branch_a_op_ids: c.branch_a.op_ids, branch_b_op_ids: c.branch_b.op_ids,
      result: branch?.value ?? input.result, ...input.selected_op_id && c.conflict_kind === 'card_progress' ? { selected_branch: input.selected_op_id } : {} } } });
  exchange.apply(op); const next = learningSnapshot(exchange.rows, snapshot, context.core);
  await installSyncedSnapshot(context, next, { revision: state.local.revision, sync: { ...state.sync, next_seq: String(BigInt(state.sync.next_seq) + 1n) },
    extra: [{ store: 'sync_outbox', value: op }] }); return op;
}
