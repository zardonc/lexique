import { JsonEntry } from './wasm';
import { commitWrites, readStores, STORES } from './database';
import type { Write } from './database';
import { readState, randomId } from './state';
import type { State, WebContext } from './state';
import { metadata, frontier, saveMetadata } from './sync-batches';
import type { Binding, Manifest, MembershipTransition, ReplicaAck, WireRecord } from './sync-types';
import { jsonl, sha256 } from './sync-types';
import type { Remote } from './sync-remote';
import type { RemoteStore } from './remote-store';
import type { SyncView } from '../platform/sync';
import { exportSnapshot } from './snapshot';
import { wireSnapshot } from './sync-snapshot';
import { paths } from './remote-store';

export class ReplicaRetired extends Error {}
export class MembershipChanged extends Error {}
export interface Reconfiguration { readonly binding: Binding; readonly member: MembershipTransition }
export async function effectiveBinding(context: WebContext, remote: Remote, binding: Binding): Promise<Binding> {
  const captured = await readStores(context.db, STORES), state = await readState(context.db, captured), member = remote.membership;
  if (member && inactiveReplica(state, captured, { member, binding })) {
    await saveMetadata(context, 'sync_reconfiguration', { binding: { ...binding, epoch: member.epoch }, member });
    await saveMetadata(context, 'sync_replicas', roster(context, remote));
    throw new ReplicaRetired(`Cloud epoch ${member.epoch} retired this replica. Local learning and pending edits were retained. Reconnect with a new identity.`);
  }
  if (member) validateEpochChange(state, captured, remote);
  if (!member && state.sync.epoch > 1 && state.sync.dataset_id === binding.dataset_id) throw new MembershipChanged('Remote membership transition was removed. Local learning was retained.');
  return member ? { ...binding, epoch: member.epoch } : binding;
}
function inactiveReplica(state: State, captured: Awaited<ReturnType<typeof readStores>>, { member, binding }: { member: MembershipTransition; binding: Binding }) {
  return member.retired_replicas.includes(state.sync.replica_id) || state.sync.dataset_id === binding.dataset_id && state.sync.epoch < member.epoch &&
    !!metadata<Manifest>(captured, 'sync_durable_checkpoint') && !member.active_replicas.includes(state.sync.replica_id);
}
export function previousFrontier(remote: Remote, epoch: number): Readonly<Record<string, string>> {
  let member = remote.membership;
  while (member && member.previous_epoch > epoch) {
    const parent = member.parent_transition_id;
    member = remote.transitions?.find((node) => node.commit_id === parent);
  }
  if (!member || member.previous_epoch !== epoch) throw new MembershipChanged('Membership epoch chain is incomplete. Local learning and edits were retained.');
  return member.previous_frontier;
}
function validateEpochChange(state: State, captured: Awaited<ReturnType<typeof readStores>>, remote: Remote) {
  if (remote.membership!.dataset_id !== state.sync.dataset_id || remote.membership!.epoch === state.sync.epoch) return;
  const previous = previousFrontier(remote, state.sync.epoch);
  const beyond = Object.entries(frontier(captured)).some(([r, s]) => r !== state.sync.replica_id && BigInt(s) > BigInt(previous[r] ?? '0'));
  if (beyond) throw new MembershipChanged('Membership changed beyond the available checkpoint. Local learning and edits were retained.');
}
export function roster(context: WebContext, remote: Remote): SyncView['replicas'] {
  return context.core.call(JsonEntry.replicaRoster, { known: remote.known_replicas ?? [...remote.commits, ...remote.checkpoints].map((row) => row.manifest.replica_id), acks: remote.acks ?? [], membership: remote.membership ?? null });
}
export async function acknowledge(context: WebContext, drive: RemoteStore, binding: Binding) {
  const captured = await readStores(context.db, STORES), state = await readState(context.db, captured);
  const member = metadata<MembershipTransition>(captured, 'sync_membership'), checkpoint = metadata<Manifest>(captured, 'sync_durable_checkpoint');
  if (member?.retired_replicas.includes(state.sync.replica_id)) throw new ReplicaRetired('This replica was retired. Pending learning was retained.');
  if (!checkpoint || !durablyCovered(captured, checkpoint, binding)) return;
  const acks = metadata<ReplicaAck[]>(captured, 'sync_acks') ?? [], now = new Date().toISOString();
  const first = acks.filter((a) => a.replica_id === state.sync.replica_id).map((a) => a.first_sync_at).sort()[0] ?? now;
  const ack: ReplicaAck = { protocol_version: binding.epoch > 1 ? 2 : 1, dataset_id: binding.dataset_id, epoch: binding.epoch, replica_id: state.sync.replica_id,
    checkpoint_id: checkpoint.commit_id, ack_id: randomId(), covered_frontier: checkpoint.covered_frontier, platform: 'web', first_sync_at: first, last_sync_at: now };
  context.core.bytes(JsonEntry.replicaAcknowledgment, new TextEncoder().encode(JSON.stringify(ack)));
  await drive.upload(binding, `acks/${ack.replica_id}/${ack.checkpoint_id}-${ack.ack_id}.json`, JSON.stringify(ack));
  const updated = [...acks, ack];
  await saveMetadata(context, 'sync_acks', updated);
  await saveMetadata(context, 'sync_replicas', context.core.call(JsonEntry.replicaRoster, { known: [state.sync.replica_id, ...(metadata<SyncView['replicas']>(captured, 'sync_replicas') ?? []).map((r) => r.replica_id)], acks: updated, membership: member ?? null }));
}
function durablyCovered(captured: Awaited<ReturnType<typeof readStores>>, checkpoint: Manifest, binding: Binding) {
  return checkpoint.epoch === binding.epoch && !(captured.get('sync_conflicts') as { resolved_by_op: string | null }[]).some((c) => c.resolved_by_op === null) &&
    Object.entries(checkpoint.covered_frontier).every(([r, s]) => BigInt(frontier(captured)[r] ?? '0') >= BigInt(s));
}

interface Retirement { readonly binding: Binding; readonly remote: Remote; readonly replica: string; readonly confirmed: boolean }
export async function retire(context: WebContext, drive: RemoteStore, input: Retirement) {
  const { binding, remote } = input;
  const captured = await readStores(context.db, STORES), state = await readState(context.db, captured);
  const members = roster(context, remote); validateRetirement(state.sync.replica_id, captured, { ...input, members });
  const { member, path, text } = await prepareTransition(context, input);
  await drive.upload(binding, path, text);
  const before = [...paths(remote.directory, binding.remote_root_id).keys()].filter((p) => p.startsWith('commits/')).sort();
  const latest = await drive.directory(binding.remote_root_id);
  const after = [...paths(latest, binding.remote_root_id).keys()].filter((p) => p.startsWith('commits/')).sort();
  if (JSON.stringify(before) !== JSON.stringify(after)) throw new Error('Remote commits changed during retirement. Synchronize and retry.');
  const current = await readState(context.db);
  if (current.local.revision !== state.local.revision) throw new Error('Local learning changed during retirement. Synchronize and retry.');
  await drive.upload(binding, `commits/${member.commit_id}.json`, JSON.stringify(member));
  return { member, binding: { ...binding, epoch: member.epoch }, revision: state.local.revision };
}
function validateRetirement(current: string, captured: Awaited<ReturnType<typeof readStores>>, { confirmed, remote, replica, members }: Retirement & { members: SyncView['replicas'] }) {
  if (!confirmed) throw new Error('Confirm retirement and the required upgrade for older v1 clients.');
  const conflicts = (captured.get('sync_conflicts') as { resolved_by_op: string | null }[]).filter((c) => c.resolved_by_op === null);
  if ([remote.anomalies.length, conflicts.length, captured.get('sync_outbox')!.length, captured.get('sync_batches')!.length].some(Boolean)) throw new Error('Retirement requires complete catch-up, no pending operations and no conflicts.');
  if (replica === current || !members.some((r) => r.replica_id === replica && r.active)) throw new Error('Choose another active replica to retire.');
}
async function prepareTransition(context: WebContext, { binding, remote, replica }: Retirement) {
  const captured = await readStores(context.db, STORES), state = await readState(context.db, captured), members = roster(context, remote);
  const id = randomId(), epoch = binding.epoch + 1, snapshot = await exportSnapshot(context, captured), info = {
    protocol_version: 2, dataset_id: binding.dataset_id, epoch, encryption: 'none', created_at: new Date().toISOString(), created_by_replica: state.sync.replica_id };
  const header: WireRecord = { record_type: 'header', payload: { metadata: info, checkpoint_id: id, covered_frontier: {} } };
  const text = jsonl([header, ...wireSnapshot(snapshot, state, { ...binding, epoch })]), bytes = new TextEncoder().encode(text), path = `snapshots/${id}.jsonl`;
  const checkpoint: Manifest = { protocol_version: 2, dataset_id: binding.dataset_id, epoch, commit_id: id, commit_type: 'checkpoint', replica_id: state.sync.replica_id,
    created_at: info.created_at, parent_commit_ids: [], covered_frontier: {}, objects: [{ role: 'snapshot', path, sha256: await sha256(bytes), bytes: bytes.length,
      record_count: text.trimEnd().split('\n').length, start_seq: null, end_seq: null }], superseded_by: null };
  context.core.call(JsonEntry.verifyCheckpoint, { manifest: checkpoint, objects: [text] });
  const member: MembershipTransition = { protocol_version: 2, dataset_id: binding.dataset_id, epoch, commit_id: id, previous_epoch: binding.epoch,
    parent_transition_id: remote.membership?.commit_id ?? null, previous_frontier: frontier(captured), active_replicas: members.filter((r) => r.active && r.replica_id !== replica).map((r) => r.replica_id).sort(),
    retired_replicas: [...new Set([...(remote.membership?.retired_replicas ?? []), replica])].sort(), checkpoint };
  context.core.bytes(JsonEntry.membershipTransition, new TextEncoder().encode(JSON.stringify(member)));
  return { member, text, path };
}

export async function installRetirement(context: WebContext, { member, binding, revision }: Awaited<ReturnType<typeof retire>>) {
  const state = await readState(context.db);
  const writes: Write[] = ['sync_applied_ops', 'sync_remote_frontiers', 'sync_batches'].map((store) => ({ store: store as 'sync_applied_ops', clear: true }));
  writes.push({ store: 'sync_state', value: { ...state.sync, epoch: member.epoch, next_seq: '1' } },
    ...[{ key: 'sync_membership', value: member }, { key: 'sync_binding', value: binding }, { key: 'sync_durable_checkpoint', value: member.checkpoint },
      { key: 'sync_heads', value: [member.commit_id] }, { key: 'sync_checkpoint_batch', value: undefined }, { key: 'sync_checkpoint_progress', value: { operations: 0, segments: 0 } }, { key: 'sync_directory', value: undefined }].map((value) => ({ store: 'metadata' as const, value })));
  await commitWrites(context.db, revision, writes); context.changed();
}
