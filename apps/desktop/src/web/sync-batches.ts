import { JsonEntry } from './wasm';
import { commitWrites, readStores, STORES } from './database';
import type { StoreName, Write } from './database';
import { nowSeconds, randomId, readState } from './state';
import type { State, WebContext } from './state';
import type { Batch, Binding, Descriptor, Manifest, OperationRecord, WireRecord } from './sync-types';
import { jsonl, sha256 } from './sync-types';
import type { RemoteStore } from './remote-store';
import { bindingMatches } from './sync-remote';
import { exportSnapshot } from './snapshot';
import type { LearningSnapshot } from './snapshot';
import { wireSnapshot } from './sync-snapshot';

type Capture = ReadonlyMap<StoreName, readonly unknown[]>;
export function metadata<T>(rows: Capture, key: string): T | undefined {
  return (rows.get('metadata') as { key: string; value: T }[]).find((row) => row.key === key)?.value;
}
export function frontier(rows: Capture): Record<string, string> {
  return { ...((rows.get('sync_remote_frontiers') as { key: string; frontier: Record<string, string> }[]).find((row) => row.key === 'frontier')?.frontier ?? {}) };
}
export function pendingOrigins(rows: Capture, operations: readonly OperationRecord[]): OperationRecord[] {
  const ids = new Set(operations.map((op) => op.op_id));
  const origins = [...rows.get('sync_outbox') as OperationRecord[], ...metadata<OperationRecord[]>(rows, 'sync_pending_origins') ?? []];
  return [...new Map(origins.filter((op) => ids.has(op.op_id)).map((op) => [`${op.op_id}:${op.dataset_id}:${op.epoch}`, op])).values()];
}
export async function saveMetadata(context: WebContext, key: string, value: unknown) {
  const state = await readState(context.db); await commitWrites(context.db, state.local.revision, [{ store: 'metadata', value: { key, value } }]);
}
async function describe(path: string, text: string, range?: { readonly start: string; readonly end: string }): Promise<Descriptor> {
  const bytes = new TextEncoder().encode(text);
  return { role: range ? 'oplog' : 'snapshot', path, sha256: await sha256(bytes), bytes: bytes.length,
    record_count: text.trimEnd().split('\n').length, start_seq: range?.start ?? null, end_seq: range?.end ?? null };
}
function segments(records: readonly OperationRecord[]): OperationRecord[][] {
  const groups: OperationRecord[][] = [];
  for (const row of records) { const group = groups.at(-1); if (group?.[0].tx_group_id === row.tx_group_id) group.push(row); else groups.push([row]); }
  const result: OperationRecord[][] = []; let segment: OperationRecord[] = [], size = 0;
  for (const group of groups) {
    const bytes = new TextEncoder().encode(jsonl(group)).length;
    if (bytes > 16 * 1024 * 1024) throw new Error('One transaction exceeds the sync segment limit. Pending operations are retained.');
    if (segment.length && size + bytes > 4 * 1024 * 1024) { result.push(segment); segment = []; size = 0; }
    segment.push(...group); size += bytes;
  }
  if (segment.length) result.push(segment); return result;
}
export async function freeze(context: WebContext, binding: Binding, captured?: Capture): Promise<Batch | undefined> {
  const rows = captured ?? await readStores(context.db, STORES), state = await readState(context.db, rows), existing = (rows.get('sync_batches') as Batch[])[0];
  if (existing) { if (!bindingMatches(existing.binding, binding)) throw new Error('Frozen batch belongs to another cloud target'); return existing; }
  const operations = [...rows.get('sync_outbox') as OperationRecord[]].sort((a, b) => BigInt(a.seq) < BigInt(b.seq) ? -1 : 1);
  if (!operations.length) return undefined;
  if (operations.some((op) => op.dataset_id !== binding.dataset_id || op.epoch !== binding.epoch || op.replica_id !== state.sync.replica_id)) throw new Error('Outbox belongs to another dataset or replica');
  const commit = randomId(), objects: Batch['objects'][number][] = [], descriptors: Descriptor[] = [];
  for (const [index, segment] of segments(operations).entries()) {
    const path = `oplogs/${state.sync.replica_id}/${commit}-${index}.jsonl`, text = jsonl(segment);
    objects.push({ path, text }); descriptors.push(await describe(path, text, { start: segment[0].seq, end: segment.at(-1)!.seq }));
  }
  const manifest: Manifest = { protocol_version: binding.epoch > 1 ? 2 : 1, dataset_id: binding.dataset_id, epoch: binding.epoch, commit_id: commit,
    commit_type: 'oplog_batch', replica_id: state.sync.replica_id, created_at: new Date().toISOString(), parent_commit_ids: metadata<string[]>(rows, 'sync_heads') ?? [],
    covered_frontier: { ...frontier(rows), [state.sync.replica_id]: operations.at(-1)!.seq }, objects: descriptors, superseded_by: null };
  context.core.call(JsonEntry.verifyBatch, { manifest, objects: objects.map((row) => row.text), base: frontier(rows) });
  const batch: Batch = { key: commit, binding, manifest, objects, op_ids: operations.map((op) => op.op_id) };
  await commitWrites(context.db, state.local.revision, [{ store: 'sync_batches', value: batch }]); return batch;
}
export async function publish(context: WebContext, drive: RemoteStore, batch: Batch) {
  for (const object of batch.objects) await drive.upload(batch.binding, object.path, object.text);
  await drive.upload(batch.binding, `commits/${batch.manifest.commit_id}.json`, JSON.stringify(batch.manifest));
  const rows = await readStores(context.db, STORES), state = await readState(context.db, rows), current = metadata<Binding>(rows, 'sync_binding');
  if (!current || !bindingMatches(current, batch.binding)) throw new Error('Cloud target changed before upload acknowledgement');
  const covered = frontier(rows);
  for (const [replica, seq] of Object.entries(batch.manifest.covered_frontier)) if (BigInt(seq) > BigInt(covered[replica] ?? '0')) covered[replica] = seq;
  const writes: Write[] = batch.op_ids.map((remove) => ({ store: 'sync_outbox', remove }));
  const confirmed = new Set(batch.op_ids), remaining = (rows.get('sync_outbox') as OperationRecord[]).filter((op) => !confirmed.has(op.op_id));
  writes.push({ store: 'metadata', value: { key: 'sync_pending_origins', value: pendingOrigins(rows, remaining) } });
  for (const object of batch.objects) for (const op of context.core.bytes<OperationRecord[]>(JsonEntry.oplogSegment, new TextEncoder().encode(object.text))) writes.push({ store: 'sync_applied_ops', value: { key: op.op_id, record: op } });
  const progress = metadata<{ operations: number; segments: number }>(rows, 'sync_checkpoint_progress') ?? { operations: 0, segments: 0 };
  writes.push({ store: 'sync_batches', remove: batch.key }, { store: 'sync_remote_frontiers', value: { key: 'frontier', frontier: covered } },
    { store: 'metadata', value: { key: 'sync_heads', value: [batch.manifest.commit_id] } },
    { store: 'metadata', value: { key: 'sync_checkpoint_progress', value: { operations: progress.operations + batch.op_ids.length, segments: progress.segments + batch.objects.length } } });
  await commitWrites(context.db, state.local.revision, writes); context.changed();
}
export async function checkpoint(context: WebContext, drive: RemoteStore, binding: Binding) {
  const captured = await readStores(context.db, STORES), state = await readState(context.db, captured), snapshot = await exportSnapshot(context, captured);
  await publishCaptured(context, drive, { binding, captured });
  const covered = frontier(captured); covered[state.sync.replica_id] = String(BigInt(state.sync.next_seq) - 1n);
  const frozen = await prepareCheckpoint(context, { snapshot, state, binding, covered, heads: metadataHeads(await readStores(context.db, ['metadata'])) });
  const progress = metadata<{ operations: number; segments: number }>(await readStores(context.db, ['metadata']), 'sync_checkpoint_progress');
  const batch = { ...frozen, checkpoint_progress: progress };
  await saveMetadata(context, 'sync_checkpoint_batch', batch); await publishCheckpoint(context, drive, batch);
}
export async function prepareCheckpoint(context: WebContext, { snapshot, state, binding, covered, heads }: {
  readonly snapshot: LearningSnapshot; readonly state: State; readonly binding: Binding; readonly covered: Record<string, string>; readonly heads: readonly string[];
}): Promise<Batch> {
  const id = randomId(), rows = wireSnapshot(snapshot, state, binding), info = { protocol_version: binding.epoch > 1 ? 2 : 1, dataset_id: binding.dataset_id, epoch: binding.epoch,
    encryption: 'none', created_at: new Date().toISOString(), created_by_replica: state.sync.replica_id };
  const header: WireRecord = { record_type: 'header', payload: { metadata: info, checkpoint_id: id, covered_frontier: covered } };
  const path = `snapshots/${id}.jsonl`, text = jsonl([header, ...rows]), descriptor = await describe(path, text);
  const manifest: Manifest = { protocol_version: binding.epoch > 1 ? 2 : 1, dataset_id: binding.dataset_id, epoch: binding.epoch, commit_id: id, commit_type: 'checkpoint', replica_id: state.sync.replica_id,
    created_at: new Date(nowSeconds() * 1000).toISOString(), parent_commit_ids: heads,
    covered_frontier: covered, objects: [descriptor], superseded_by: null };
  context.core.call(JsonEntry.verifyCheckpoint, { manifest, objects: [text] });
  return { key: id, binding, manifest, objects: [{ path, text }], op_ids: [] };
}
async function publishCaptured(context: WebContext, drive: RemoteStore, { binding, captured }: { binding: Binding; captured: Capture }) {
  const original = captured.get('sync_outbox') as OperationRecord[], included = new Set(original.map((row) => row.op_id));
  for (;;) {
    const latest = await readStores(context.db, STORES), pending = (latest.get('sync_outbox') as OperationRecord[]).filter((row) => included.has(row.op_id));
    if (!pending.length) return;
    const batch = await freeze(context, binding, new Map([...latest, ['sync_outbox', pending] as const]));
    if (!batch || batch.op_ids.some((id) => !included.has(id))) throw new Error('Frozen batch is outside the captured checkpoint');
    await publish(context, drive, batch);
  }
}
function metadataHeads(rows: Capture) { return metadata<string[]>(rows, 'sync_heads') ?? []; }
export async function publishCheckpoint(context: WebContext, drive: RemoteStore, batch: Batch) {
  if (batch.manifest.commit_type !== 'checkpoint') throw new Error('Expected a frozen checkpoint');
  for (const object of batch.objects) await drive.upload(batch.binding, object.path, object.text);
  await drive.upload(batch.binding, `commits/${batch.manifest.commit_id}.json`, JSON.stringify(batch.manifest));
  const rows = await readStores(context.db, STORES), state = await readState(context.db, rows), current = metadata<Binding>(rows, 'sync_binding');
  if (!current || !bindingMatches(current, batch.binding)) throw new Error('Cloud target changed before checkpoint acknowledgement');
  const remaining = [...(rows.get('sync_applied_ops') as { record: OperationRecord }[])].filter(({ record }) => BigInt(record.seq) > BigInt(batch.manifest.covered_frontier[record.replica_id] ?? '0'));
  const progress = metadata<{ segments: number }>(rows, 'sync_checkpoint_progress');
  const segments = batch.checkpoint_progress ? Math.max(0, (progress?.segments ?? 0) - batch.checkpoint_progress.segments) : remaining.length ? 1 : 0;
  await commitWrites(context.db, state.local.revision, [
    { store: 'metadata', value: { key: 'sync_durable_checkpoint', value: batch.manifest } },
    { store: 'metadata', value: { key: 'sync_heads', value: [...new Set([...metadataHeads(rows), batch.manifest.commit_id])] } },
    { store: 'metadata', value: { key: 'sync_checkpoint_progress', value: { operations: remaining.length, segments } } },
    { store: 'metadata', value: { key: 'sync_checkpoint_batch', value: null } }]); context.changed();
}
