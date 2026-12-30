import { JsonEntry } from './wasm';
import { readState, randomId } from './state';
import type { WebContext } from './state';
import type { Binding, Manifest, ReplicaAck, Directory } from './sync-types';
import type { RemoteStore } from './remote-store';
import { readStores, STORES, commitWrites } from './database';
import { metadata, frontier, saveMetadata } from './sync-batches';
import { readRemote, bindingMatches } from './sync-remote';
import { paths } from './remote-store';
import { canonicalJson } from './vocabulary';
import { replayCheckpoint } from './sync-pull';

export interface GcReplacement {
  readonly protocol_version: 2; readonly dataset_id: string; readonly epoch: number; readonly commit_id: string; readonly parent_replacement_id: string | null;
  readonly latest: Manifest; readonly previous: Manifest; readonly retained_chain: readonly Manifest[]; readonly obsolete_commits: readonly Manifest[];
  readonly obsolete_acks: readonly ReplicaAck[]; readonly acknowledgments: readonly ReplicaAck[]; readonly active_replicas: readonly string[];
  readonly cleanup_frontier: Readonly<Record<string, string>>;
}
export interface ManagedDelete { readonly dataset_id: string; readonly path: string; readonly sha256: string; readonly bytes: number; readonly expected_record: unknown | null }
export interface GcPlan { readonly binding: Binding; readonly replacement: GcReplacement; readonly inventory: Directory; readonly remaining: readonly string[]; readonly needs_replan?: boolean }
export interface GcReport { readonly deleted: number; readonly remaining: number; readonly paused: string | null }
function planKey(binding: Binding) { return `sync_gc_plan:${JSON.stringify([binding.provider, binding.account_sub, binding.remote_root_id, binding.dataset_id])}`; }
export async function collect(context: WebContext, drive: RemoteStore, binding: Binding): Promise<GcReport> {
  const prior = metadata<GcPlan>(await readStores(context.db, ['metadata']), planKey(binding));
  let plan = prior ?? await prepare(context, drive, binding);
  if (!plan) return empty();
  if (!bindingMatches(plan.binding, binding) || !await safeLocal(context, binding)) return paused(plan, 'Cloud target or local learning changed; cleanup paused');
  if (plan.needs_replan) {
    const next = await replan(context, drive, plan); if (!next) return paused(plan, 'Waiting for a complete acknowledged recovery baseline');
    plan = next;
  }
  if (plan !== prior) await saveMetadata(context, planKey(binding), plan);
  if (!await publishProof(context, drive, plan)) return paused(plan, 'Retained checkpoint is incomplete or damaged; cleanup paused');
  return deleteBatch(context, drive, plan);
}
async function prepare(context: WebContext, drive: RemoteStore, binding: Binding): Promise<GcPlan | undefined> {
    const remote = await readRemote(context, drive, { binding }), captured = await readStores(context.db, STORES), state = await readState(context.db, captured);
    if (remote.anomalies.length || !await safeLocal(context, binding)) return undefined;
    const replacement = context.core.call<GcReplacement | null>(JsonEntry.planGc, { request: { dataset_id: binding.dataset_id, epoch: binding.epoch, commit_id: randomId(),
      parent_replacement_id: remote.replacement?.commit_id ?? null, manifests: planningManifests(remote, binding), acks: remote.acks ?? [],
      membership: remote.membership ?? null, known_replicas: [state.sync.replica_id, ...remote.known_replicas ?? []], frontier: frontier(captured), conflicts: false, pending_outbox: false },
      candidates: remote.checkpoints.map(({ manifest, objects }) => ({ manifest, objects })) });
    if (!replacement) return undefined;
    const deletions = context.core.call<ManagedDelete[]>(JsonEntry.managedDeletions, replacement);
    const plan = { binding, replacement, inventory: remote.directory, remaining: deletions.map((o) => o.path) };
    return plan;
}
function planningManifests(remote: Awaited<ReturnType<typeof readRemote>>, binding: Binding) {
  const manifests = [...remote.checkpoints, ...remote.commits].map((r) => r.manifest), files = paths(remote.directory, binding.remote_root_id);
  for (const m of (remote.replacements ?? []).flatMap((p) => p.obsolete_commits)) {
    if (m.epoch === binding.epoch && !manifests.some((c) => c.commit_id === m.commit_id) &&
      (files.has(`commits/${m.commit_id}.json`) || m.objects.some((o) => files.has(o.path)))) manifests.push(m);
  }
  return manifests;
}
async function replan(context: WebContext, drive: RemoteStore, plan: GcPlan) {
  if (await safeInventory(context, drive, plan)) return { ...plan, needs_replan: false };
  const next = await prepare(context, drive, plan.binding); if (!next) return undefined;
  const files = paths(next.inventory, plan.binding.remote_root_id), previous = context.core.call<ManagedDelete[]>(JsonEntry.managedDeletions, plan.replacement), deletions = context.core.call<ManagedDelete[]>(JsonEntry.managedDeletions, next.replacement);
  if (Object.entries(plan.replacement.cleanup_frontier).some(([r, s]) => BigInt(next.replacement.cleanup_frontier[r] ?? '0') < BigInt(s)) ||
    plan.remaining.some((path) => files.has(path) && !deletions.some((d) => d.path === path && previous.some((p) => canonicalJson(p) === canonicalJson(d))))) return undefined;
  return next;
}
async function publishProof(context: WebContext, drive: RemoteStore, plan: GcPlan) {
  const binding = plan.binding, before = paths(await drive.directory(binding.remote_root_id), binding.remote_root_id);
  const required = metadata<string>(await readStores(context.db, ['metadata']), `sync_gc_proof:${binding.dataset_id}`);
  if (required && !before.has(`commits/${required}.json`)) throw new Error('Trusted GC replacement was removed. Retry plan retained.');
  const recovery = await readRemote(context, drive, { binding });
  if (!recoverable(context, recovery, plan.replacement)) return false;
  const proofPath = `commits/${plan.replacement.commit_id}.json`, proofText = JSON.stringify(plan.replacement);
  await drive.upload(binding, proofPath, proofText);
  const directory = await drive.directory(binding.remote_root_id), proofFile = paths(directory, binding.remote_root_id).get(proofPath);
  if (!proofFile || canonicalJson(context.core.bytes<GcReplacement>(JsonEntry.gcReplacement, await drive.bytes(proofFile.id))) !== canonicalJson(plan.replacement)) throw new Error('GC replacement publication was not verified. Retry plan retained.');
  await saveMetadata(context, `sync_gc_proof:${binding.dataset_id}`, plan.replacement.commit_id);
  const visible = await readRemote(context, drive, { binding });
  return [plan.replacement.latest, plan.replacement.previous].every((m) => visible.checkpoints.some((c) => canonicalJson(c.manifest) === canonicalJson(m)));
}
function recoverable(context: WebContext, remote: Awaited<ReturnType<typeof readRemote>>, replacement: GcReplacement) {
  const latest = remote.checkpoints.find((c) => canonicalJson(c.manifest) === canonicalJson(replacement.latest)), previous = remote.checkpoints.find((c) => canonicalJson(c.manifest) === canonicalJson(replacement.previous));
  if (!latest || !previous || remote.anomalies.length) return false;
  const replay = replayCheckpoint(context, { ...remote, commits: remote.commits.filter((c) => replacement.retained_chain.some((m) => canonicalJson(m) === canonicalJson(c.manifest))) }, { previous, latest: replacement.latest });
  return !replay.waiting && context.core.call<boolean>(JsonEntry.verifyGcReplay, { replacement, latest: { manifest: latest.manifest, objects: latest.objects }, records: replay.records, frontier: replay.covered });
}
async function deleteBatch(context: WebContext, drive: RemoteStore, initial: GcPlan): Promise<GcReport> {
  let plan = initial;
  let deleted = 0;
  for (const path of plan.remaining.slice(0, 16)) {
    if (!await safeInventory(context, drive, plan) || !await safeLocal(context, plan.binding)) {
      await saveMetadata(context, planKey(plan.binding), { ...plan, needs_replan: true });
      return { ...paused(plan, 'Cloud inventory or local learning changed; cleanup paused'), deleted };
    }
    await drive.delete(plan.binding, plan.replacement, path);
    plan = { ...plan, remaining: plan.remaining.filter((p) => p !== path) };
    await saveMetadata(context, planKey(plan.binding), plan); deleted++;
  }
  if (!plan.remaining.length) { const state = await readState(context.db); await commitWrites(context.db, state.local.revision, [{ store: 'metadata', remove: planKey(plan.binding) }]); }
  return { deleted, remaining: plan.remaining.length, paused: null };
}
function empty(): GcReport { return { deleted: 0, remaining: 0, paused: null }; }
function paused(plan: GcPlan, detail: string): GcReport { return { deleted: 0, remaining: plan.remaining.length, paused: detail }; }
async function safeLocal(context: WebContext, binding: Binding) {
  const captured = await readStores(context.db, ['metadata', 'sync_outbox', 'sync_conflicts', 'sync_state']);
  const current = metadata<Binding>(captured, 'sync_binding');
  return !!current && bindingMatches(current, binding) && !metadata(captured, 'sync_reconfiguration') && !captured.get('sync_outbox')!.length &&
    !(captured.get('sync_conflicts') as { resolved_by_op: string | null }[]).some((c) => c.resolved_by_op === null);
}
function sameInventory(context: WebContext, plan: GcPlan, directory: Directory) {
  const removable = new Set(context.core.call<ManagedDelete[]>(JsonEntry.managedDeletions, plan.replacement).map((o) => o.path));
  const stable = (input: Directory) => [...paths(input, plan.binding.remote_root_id)].filter(([path]) => path !== `commits/${plan.replacement.commit_id}.json` && !removable.has(path) && !path.startsWith('acks/'))
    .map(([path, file]) => [path, file.id, file.parents]).sort((a, b) => String(a[0]).localeCompare(String(b[0])));
  return canonicalJson(stable(plan.inventory)) === canonicalJson(stable(directory));
}
async function safeInventory(context: WebContext, drive: RemoteStore, plan: GcPlan) {
  const directory = await drive.directory(plan.binding.remote_root_id);
  if (!sameInventory(context, plan, directory)) return false;
  const files = paths(directory, plan.binding.remote_root_id), obsolete = new Set(plan.replacement.obsolete_acks.map(ackPath));
  for (const expected of plan.replacement.acknowledgments) {
    const file = files.get(ackPath(expected)); if (!file) return false;
    if (canonicalJson(context.core.bytes<ReplicaAck>(JsonEntry.replicaAcknowledgment, await drive.bytes(file.id))) !== canonicalJson(expected)) return false;
  }
  for (const [path, file] of files) {
    if (!isAcknowledgment(path) || obsolete.has(path)) continue;
    const ack = context.core.bytes<ReplicaAck>(JsonEntry.replicaAcknowledgment, await drive.bytes(file.id));
    if (ackPath(ack) !== path || !currentAcknowledgment(plan.replacement, ack)) return false;
  }
  return true;
}
function ackPath(ack: ReplicaAck) { return `acks/${ack.replica_id}/${ack.checkpoint_id}-${ack.ack_id}.json`; }
function isAcknowledgment(path: string) { return path.startsWith('acks/') && path.endsWith('.json'); }
function currentAcknowledgment(proof: GcReplacement, ack: ReplicaAck) {
  return ack.dataset_id === proof.dataset_id && ack.epoch === proof.epoch && proof.active_replicas.includes(ack.replica_id) && ack.checkpoint_id === proof.latest.commit_id &&
    Object.entries(proof.latest.covered_frontier).every(([r, s]) => BigInt(ack.covered_frontier[r] ?? '0') >= BigInt(s));
}
