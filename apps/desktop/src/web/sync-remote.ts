import { JsonEntry } from './wasm';
import { paths, RemoteStoreError } from './remote-store';
import { ReloginRequired } from './cloud-auth';
import type { RemoteStore } from './remote-store';
import type { WebContext } from './state';
import type { Binding, Directory, Manifest, OperationRecord, WireRecord, MembershipTransition, ReplicaAck } from './sync-types';
import { sha256 } from './sync-types';
import type { SyncView } from '../platform/sync';
import type { GcReplacement } from './sync-gc';
import { canonicalJson } from './vocabulary';
import { readStores } from './database';
import { metadata as storedMetadata } from './sync-batches';

export interface Metadata { readonly protocol_version: 1; readonly dataset_id: string; readonly epoch: number; readonly encryption: 'none';
  readonly created_at: string; readonly created_by_replica: string }
export interface RemoteCommit { readonly manifest: Manifest; readonly objects: readonly string[]; readonly records: readonly OperationRecord[] }
export interface Remote { readonly directory: Directory; readonly checkpoints: readonly { manifest: Manifest; objects: readonly string[]; rows: readonly WireRecord[] }[];
  readonly commits: readonly RemoteCommit[]; readonly anomalies: readonly { id: string; path: string; error: string }[];
  readonly membership?: MembershipTransition | null; readonly transitions?: readonly MembershipTransition[]; readonly acks?: readonly ReplicaAck[]; readonly replacements?: readonly GcReplacement[]; readonly replacement?: GcReplacement | null; readonly known_replicas?: readonly string[] }
const text = (bytes: Uint8Array) => new TextDecoder('utf-8', { fatal: true }).decode(bytes);
export function bindingMatches(a: Binding, b: Binding) {
  return a.provider === b.provider && a.account_sub === b.account_sub && a.dataset_id === b.dataset_id && a.remote_root_id === b.remote_root_id && a.epoch === b.epoch;
}
export async function datasets(context: WebContext, drive: RemoteStore): Promise<SyncView['datasets']> {
  const files = await drive.find({ name: 'dataset.json' }), found: SyncView['datasets'][number][] = [];
  for (const file of files) {
    if (file.parents.length !== 1) continue;
    const metadata = context.core.bytes<Metadata>(JsonEntry.datasetMetadata, await drive.bytes(file.id));
    const folder = (await drive.find({ folders: true })).find((row) => row.id === file.parents[0]);
    if (!folder) throw new Error('Dataset root folder is missing');
    found.push({ folder_id: folder.id, name: folder.name, dataset_id: metadata.dataset_id, modified_time: file.modifiedAt ?? null });
  }
  return found;
}
export async function readRemote(context: WebContext, drive: RemoteStore, input: { readonly binding: Binding; readonly previous?: Directory }): Promise<Remote> {
  const { binding } = input, directory = await drive.directory(binding.remote_root_id, input.previous), files = paths(directory, binding.remote_root_id);
  const metadataFile = files.get('dataset.json'); if (!metadataFile) throw new Error('Remote dataset metadata is missing');
  const metadata = context.core.bytes<Metadata>(JsonEntry.datasetMetadata, await drive.bytes(metadataFile.id));
  if (metadata.dataset_id !== binding.dataset_id || metadata.epoch !== 1) throw new Error('Remote dataset identity changed. Reconnect this library.');
  const headers = await readHeaders(context, drive, { files, binding });
  const { replacement, captured } = await trustedReplacements(context, { binding, headers });
  const membership = context.core.call<MembershipTransition | null>(JsonEntry.selectMembership, { dataset_id: binding.dataset_id, transitions: headers.transitions });
  const epoch = membership?.epoch ?? binding.epoch;
  const bodies = await readBodies(context, drive, { files, manifests: headers.manifests.filter(({ manifest }) => !headers.replacements.some((p) => p.obsolete_commits.some((m) => canonicalJson(m) === canonicalJson(manifest)))), epoch, replacement });
  if (replacement?.epoch === epoch) context.core.call(JsonEntry.verifyGcRecovery, { replacement, manifests: [...bodies.checkpoints, ...bodies.commits].map((r) => r.manifest), checkpoints: bodies.checkpoints.map((r) => r.manifest.commit_id) });
  const acks = await readAcks(context, drive, { files, binding }), known_replicas = knownReplicas({ captured, headers, binding, epoch, acks, replacement });
  return { directory, ...bodies, anomalies: [...headers.anomalies, ...bodies.anomalies], membership, transitions: headers.transitions, acks, replacements: headers.replacements, replacement, known_replicas };
}
async function trustedReplacements(context: WebContext, { binding, headers }: { binding: Binding; headers: Awaited<ReturnType<typeof readHeaders>> }) {
  const replacement = context.core.call<GcReplacement | null>(JsonEntry.selectReplacement, { dataset_id: binding.dataset_id, replacements: headers.replacements });
  const captured = await readStores(context.db, ['metadata']), required = storedMetadata<string>(captured, `sync_gc_proof:${binding.dataset_id}`);
  if (required && !headers.replacements.some((p) => p.commit_id === required)) throw new Error('Trusted GC replacement was removed. Local learning and retry plan were retained.');
  return { replacement, captured };
}
function knownReplicas({ captured, headers, binding, epoch, acks, replacement }: { captured: Awaited<ReturnType<typeof readStores>>; headers: Awaited<ReturnType<typeof readHeaders>>;
  binding: Binding; epoch: number; acks: readonly ReplicaAck[]; replacement: GcReplacement | null }) {
  const known = storedMetadata<{ dataset_id: string; replicas: readonly string[] }>(captured, 'sync_known_replicas');
  return [...new Set([...(known?.dataset_id === binding.dataset_id ? known.replicas : []), ...headers.manifests.filter((r) => r.manifest.epoch === epoch).map((r) => r.manifest.replica_id),
    ...acks.filter((a) => a.epoch === epoch).map((a) => a.replica_id), ...replacement?.active_replicas ?? []])].sort();
}
async function readAcks(context: WebContext, drive: RemoteStore, { files, binding }: { files: ReturnType<typeof paths>; binding: Binding }) {
  const acks: ReplicaAck[] = [];
  for (const [path, file] of files) {
    if (path.startsWith('acks/') && path.endsWith('.json')) {
      const ack = context.core.bytes<ReplicaAck>(JsonEntry.replicaAcknowledgment, await drive.bytes(file.id));
      if (ack.dataset_id !== binding.dataset_id || path !== `acks/${ack.replica_id}/${ack.checkpoint_id}-${ack.ack_id}.json`) throw new Error('Replica acknowledgment identity mismatch');
      acks.push(ack);
    }
  }
  return acks;
}
interface ManifestFile { readonly path: string; readonly id: string; readonly manifest: Manifest }
async function readHeaders(context: WebContext, drive: RemoteStore, { files, binding }: { files: ReturnType<typeof paths>; binding: Binding }) {
  const transitions: MembershipTransition[] = [], replacements: GcReplacement[] = [], manifests: ManifestFile[] = [], anomalies: Remote['anomalies'][number][] = [];
  for (const [path, file] of files) {
    if (!path.startsWith('commits/') || !path.endsWith('.json')) continue;
    try {
      const { transition, manifest, replacement } = validatedHeader(context, await drive.bytes(file.id), { binding, path });
      if (replacement) { replacements.push(replacement); continue; }
      if (!manifest) throw new Error('Commit manifest is missing');
      if (transition) transitions.push(transition);
      manifests.push({ path, id: file.id, manifest });
    } catch (cause) {
      if (fatalMediaError(cause)) throw cause;
      anomalies.push({ id: file.id, path, error: String(cause) });
    }
  }
  return { transitions, manifests, anomalies, replacements };
}
function validatedHeader(context: WebContext, bytes: Uint8Array, { binding, path }: { binding: Binding; path: string }) {
  const header = decodeManifest(context, bytes), record = header.replacement ?? header.manifest;
  if (!record || record.dataset_id !== binding.dataset_id || path !== `commits/${record.commit_id}.json`) throw new Error('Commit identity does not match its dataset or path');
  return header;
}
function decodeManifest(context: WebContext, bytes: Uint8Array) {
  const value = JSON.parse(text(bytes)) as { checkpoint?: unknown; cleanup_frontier?: unknown };
  if (value.cleanup_frontier) return { replacement: context.core.bytes<GcReplacement>(JsonEntry.gcReplacement, bytes) };
  const transition = value.checkpoint ? context.core.bytes<MembershipTransition>(JsonEntry.membershipTransition, bytes) : undefined;
  return { transition, manifest: transition?.checkpoint ?? context.core.bytes<Manifest>(JsonEntry.commitManifest, bytes), replacement: undefined };
}
async function readBodies(context: WebContext, drive: RemoteStore, { files, manifests, epoch, replacement }: { files: ReturnType<typeof paths>; manifests: readonly ManifestFile[]; epoch: number; replacement?: GcReplacement | null }) {
  const checkpoints: Remote['checkpoints'][number][] = [], commits: RemoteCommit[] = [], anomalies: Remote['anomalies'][number][] = [];
  for (const { path, id, manifest } of manifests) {
    if (manifest.epoch < epoch) continue;
    if (manifest.epoch !== epoch) throw new Error('Membership transition is missing');
    try {
      const objects = await objectsFor(drive, { manifest, files });
      if (manifest.commit_type === 'checkpoint') checkpoints.push({ manifest, objects, rows: context.core.call(JsonEntry.verifyCheckpoint, { manifest, objects }) });
      else commits.push({ manifest, objects, records: context.core.call(JsonEntry.verifyBatch, { manifest, objects, base: batchBase(manifest) }) });
    } catch (cause) {
      if (fatalMediaError(cause)) throw cause;
      if (replacement && canonicalJson(replacement.latest) === canonicalJson(manifest)) continue;
      anomalies.push({ id, path, error: String(cause) });
    }
  }
  return { checkpoints, commits, anomalies };
}
function fatalMediaError(cause: unknown) {
  return cause instanceof ReloginRequired || cause instanceof RemoteStoreError && cause.status !== 404 || /Unsupported.*version|Unsupported.*encryption/.test(String(cause));
}
function batchBase(manifest: Manifest) {
  const start = manifest.objects[0]?.start_seq; if (!start) throw new Error('Oplog manifest has no sequence start');
  return { ...manifest.covered_frontier, [manifest.replica_id]: String(BigInt(start) - 1n) };
}
async function objectsFor(drive: RemoteStore, input: { readonly manifest: Manifest; readonly files: ReturnType<typeof paths> }): Promise<string[]> {
  const objects: string[] = [];
  for (const descriptor of input.manifest.objects) {
    const file = input.files.get(descriptor.path); if (!file) throw new Error(`Missing committed object: ${descriptor.path}`);
    const bytes = await drive.bytes(file.id);
    if (bytes.length !== descriptor.bytes || await sha256(bytes) !== descriptor.sha256) throw new Error(`Committed object bytes changed: ${descriptor.path}`);
    objects.push(text(bytes));
  }
  return objects;
}
export function selectCheckpoint(context: WebContext, remote: Remote) {
  if (!remote.checkpoints.length) return undefined;
  const id = context.core.call<string | null>(JsonEntry.selectCheckpoint, { candidates: remote.checkpoints.map(({ manifest, objects }) => ({ manifest, objects })) });
  return remote.checkpoints.find((row) => row.manifest.commit_id === id);
}
