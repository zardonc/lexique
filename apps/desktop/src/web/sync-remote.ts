import { paths, DriveError } from './google-drive';
import { ReloginRequired } from './cloud-auth';
import type { RemoteDrive } from './remote-drive';
import type { WebContext } from './state';
import type { Binding, Directory, Manifest, OperationRecord, WireRecord, MembershipTransition, ReplicaAck } from './sync-types';
import { sha256 } from './sync-types';
import type { SyncView } from '../platform/sync';

export interface Metadata { readonly protocol_version: 1; readonly dataset_id: string; readonly epoch: number; readonly encryption: 'none';
  readonly created_at: string; readonly created_by_replica: string }
export interface RemoteCommit { readonly manifest: Manifest; readonly objects: readonly string[]; readonly records: readonly OperationRecord[] }
export interface Remote { readonly directory: Directory; readonly checkpoints: readonly { manifest: Manifest; objects: readonly string[]; rows: readonly WireRecord[] }[];
  readonly commits: readonly RemoteCommit[]; readonly anomalies: readonly { id: string; path: string; error: string }[];
  readonly membership?: MembershipTransition | null; readonly acks?: readonly ReplicaAck[] }
const text = (bytes: Uint8Array) => new TextDecoder('utf-8', { fatal: true }).decode(bytes);
export function bindingMatches(a: Binding, b: Binding) {
  return a.provider === b.provider && a.account_sub === b.account_sub && a.dataset_id === b.dataset_id && a.remote_root_id === b.remote_root_id && a.epoch === b.epoch;
}
export async function datasets(context: WebContext, drive: RemoteDrive): Promise<SyncView['datasets']> {
  const files = await drive.find({ name: 'dataset.json' }), found: SyncView['datasets'][number][] = [];
  for (const file of files) {
    if (file.parents.length !== 1) continue;
    const metadata = context.core.bytes<Metadata>(15, await drive.bytes(file.id));
    const folder = (await drive.find({ folders: true })).find((row) => row.id === file.parents[0]);
    if (!folder) throw new Error('Dataset root folder is missing');
    found.push({ folder_id: folder.id, name: folder.name, dataset_id: metadata.dataset_id, modified_time: file.modifiedTime ?? null });
  }
  return found;
}
export async function readRemote(context: WebContext, drive: RemoteDrive, input: { readonly binding: Binding; readonly previous?: Directory }): Promise<Remote> {
  const { binding } = input, directory = await drive.directory(binding.remote_root_id, input.previous), files = paths(directory, binding.remote_root_id);
  const metadataFile = files.get('dataset.json'); if (!metadataFile) throw new Error('Remote dataset metadata is missing');
  const metadata = context.core.bytes<Metadata>(15, await drive.bytes(metadataFile.id));
  if (metadata.dataset_id !== binding.dataset_id || metadata.epoch !== 1) throw new Error('Remote dataset identity changed. Reconnect this library.');
  const headers = await readHeaders(context, drive, { files, binding });
  const membership = context.core.call<MembershipTransition | null>(18, { dataset_id: binding.dataset_id, transitions: headers.transitions });
  const bodies = await readBodies(context, drive, { files, manifests: headers.manifests, epoch: membership?.epoch ?? binding.epoch });
  return { directory, ...bodies, anomalies: [...headers.anomalies, ...bodies.anomalies], membership, acks: await readAcks(context, drive, { files, binding }) };
}
async function readAcks(context: WebContext, drive: RemoteDrive, { files, binding }: { files: ReturnType<typeof paths>; binding: Binding }) {
  const acks: ReplicaAck[] = [];
  for (const [path, file] of files) {
    if (path.startsWith('acks/') && path.endsWith('.json')) {
      const ack = context.core.bytes<ReplicaAck>(19, await drive.bytes(file.id));
      if (ack.dataset_id !== binding.dataset_id || path !== `acks/${ack.replica_id}/${ack.checkpoint_id}-${ack.ack_id}.json`) throw new Error('Replica acknowledgment identity mismatch');
      acks.push(ack);
    }
  }
  return acks;
}
interface ManifestFile { readonly path: string; readonly id: string; readonly manifest: Manifest }
async function readHeaders(context: WebContext, drive: RemoteDrive, { files, binding }: { files: ReturnType<typeof paths>; binding: Binding }) {
  const transitions: MembershipTransition[] = [], manifests: ManifestFile[] = [], anomalies: Remote['anomalies'][number][] = [];
  for (const [path, file] of files) {
    if (!path.startsWith('commits/') || !path.endsWith('.json')) continue;
    try {
      const { transition, manifest } = decodeManifest(context, await drive.bytes(file.id));
      if (transition) transitions.push(transition);
      if (manifest.dataset_id !== binding.dataset_id || path !== `commits/${manifest.commit_id}.json`) throw new Error('Commit identity does not match its dataset or path');
      manifests.push({ path, id: file.id, manifest });
    } catch (cause) {
      if (fatalMediaError(cause)) throw cause;
      anomalies.push({ id: file.id, path, error: String(cause) });
    }
  }
  return { transitions, manifests, anomalies };
}
function decodeManifest(context: WebContext, bytes: Uint8Array) {
  const value = JSON.parse(text(bytes)) as { checkpoint?: unknown };
  const transition = value.checkpoint ? context.core.bytes<MembershipTransition>(17, bytes) : undefined;
  return { transition, manifest: transition?.checkpoint ?? context.core.bytes<Manifest>(4, bytes) };
}
async function readBodies(context: WebContext, drive: RemoteDrive, { files, manifests, epoch }: { files: ReturnType<typeof paths>; manifests: readonly ManifestFile[]; epoch: number }) {
  const checkpoints: Remote['checkpoints'][number][] = [], commits: RemoteCommit[] = [], anomalies: Remote['anomalies'][number][] = [];
  for (const { path, id, manifest } of manifests) {
    if (manifest.epoch < epoch) continue;
    if (manifest.epoch !== epoch) throw new Error('Membership transition is missing');
    try {
      const objects = await objectsFor(drive, { manifest, files });
      if (manifest.commit_type === 'checkpoint') checkpoints.push({ manifest, objects, rows: context.core.call(9, { manifest, objects }) });
      else commits.push({ manifest, objects, records: context.core.call(16, { manifest, objects, base: batchBase(manifest) }) });
    } catch (cause) {
      if (fatalMediaError(cause)) throw cause;
      anomalies.push({ id, path, error: String(cause) });
    }
  }
  return { checkpoints, commits, anomalies };
}
function fatalMediaError(cause: unknown) {
  return cause instanceof ReloginRequired || cause instanceof DriveError && cause.status !== 404 || /Unsupported.*version|Unsupported.*encryption/.test(String(cause));
}
function batchBase(manifest: Manifest) {
  const start = manifest.objects[0]?.start_seq; if (!start) throw new Error('Oplog manifest has no sequence start');
  return { ...manifest.covered_frontier, [manifest.replica_id]: String(BigInt(start) - 1n) };
}
async function objectsFor(drive: RemoteDrive, input: { readonly manifest: Manifest; readonly files: ReturnType<typeof paths> }): Promise<string[]> {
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
  const id = context.core.call<string | null>(10, { candidates: remote.checkpoints.map(({ manifest, objects }) => ({ manifest, objects })) });
  return remote.checkpoints.find((row) => row.manifest.commit_id === id);
}
