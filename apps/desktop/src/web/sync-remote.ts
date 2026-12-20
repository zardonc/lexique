import { paths, DriveError } from './google-drive';
import { ReloginRequired } from './google-auth';
import type { GoogleDrive } from './google-drive';
import type { WebContext } from './state';
import type { Binding, Directory, Manifest, OperationRecord, WireRecord } from './sync-types';
import { sha256 } from './sync-types';
import type { SyncView } from '../platform/sync';

export interface Metadata { readonly protocol_version: 1; readonly dataset_id: string; readonly epoch: number; readonly encryption: 'none';
  readonly created_at: string; readonly created_by_replica: string }
export interface RemoteCommit { readonly manifest: Manifest; readonly objects: readonly string[]; readonly records: readonly OperationRecord[] }
export interface Remote { readonly directory: Directory; readonly checkpoints: readonly { manifest: Manifest; objects: readonly string[]; rows: readonly WireRecord[] }[];
  readonly commits: readonly RemoteCommit[]; readonly anomalies: readonly { id: string; path: string; error: string }[] }
const text = (bytes: Uint8Array) => new TextDecoder('utf-8', { fatal: true }).decode(bytes);
export function bindingMatches(a: Binding, b: Binding) {
  return a.provider === b.provider && a.account_sub === b.account_sub && a.dataset_id === b.dataset_id && a.remote_root_id === b.remote_root_id && a.epoch === b.epoch;
}
export async function datasets(context: WebContext, drive: GoogleDrive): Promise<SyncView['datasets']> {
  const files = await drive.list("name = 'dataset.json' and trashed = false"), found: SyncView['datasets'][number][] = [];
  for (const file of files) {
    if (file.parents.length !== 1) continue;
    const metadata = context.core.bytes<Metadata>(15, await drive.bytes(file.id));
    const folder = (await drive.list(`mimeType = 'application/vnd.google-apps.folder' and trashed = false`)).find((row) => row.id === file.parents[0]);
    if (!folder) throw new Error('Dataset root folder is missing');
    found.push({ folder_id: folder.id, name: folder.name, dataset_id: metadata.dataset_id, modified_time: file.modifiedTime ?? null });
  }
  return found;
}
export async function readRemote(context: WebContext, drive: GoogleDrive, input: { readonly binding: Binding; readonly previous?: Directory }): Promise<Remote> {
  const { binding } = input, directory = await drive.directory(binding.remote_root_id, input.previous), files = paths(directory, binding.remote_root_id);
  const metadataFile = files.get('dataset.json'); if (!metadataFile) throw new Error('Remote dataset metadata is missing');
  const metadata = context.core.bytes<Metadata>(15, await drive.bytes(metadataFile.id));
  if (metadata.dataset_id !== binding.dataset_id || metadata.epoch !== binding.epoch) throw new Error('Remote dataset identity or epoch changed. Reconnect this library.');
  const checkpoints: Remote['checkpoints'][number][] = [], commits: RemoteCommit[] = [], anomalies: Remote['anomalies'][number][] = [];
  for (const [path, file] of files) {
    if (!path.startsWith('commits/') || !path.endsWith('.json')) continue;
    try {
      const manifest = await readManifest(context, drive, { id: file.id, path, binding });
      const objects = await objectsFor(drive, { manifest, files });
      if (manifest.commit_type === 'checkpoint') checkpoints.push({ manifest, objects, rows: context.core.call(9, { manifest, objects }) });
      else commits.push({ manifest, objects, records: context.core.call(16, { manifest, objects, base: batchBase(manifest) }) });
    } catch (cause) {
      if (fatalMediaError(cause)) throw cause;
      anomalies.push({ id: file.id, path, error: String(cause) });
    }
  }
  return { directory, checkpoints, commits, anomalies };
}
function fatalMediaError(cause: unknown) {
  return cause instanceof ReloginRequired || cause instanceof DriveError && cause.status !== 404 || /Unsupported.*version|Unsupported.*encryption/.test(String(cause));
}
async function readManifest(context: WebContext, drive: GoogleDrive, input: { id: string; path: string; binding: Binding }) {
  const manifest = context.core.bytes<Manifest>(4, await drive.bytes(input.id));
  if (manifest.dataset_id !== input.binding.dataset_id || manifest.epoch !== input.binding.epoch || input.path !== `commits/${manifest.commit_id}.json`) throw new Error('Commit identity does not match its dataset or path');
  return manifest;
}
function batchBase(manifest: Manifest) {
  const start = manifest.objects[0]?.start_seq; if (!start) throw new Error('Oplog manifest has no sequence start');
  return { ...manifest.covered_frontier, [manifest.replica_id]: String(BigInt(start) - 1n) };
}
async function objectsFor(drive: GoogleDrive, input: { readonly manifest: Manifest; readonly files: ReturnType<typeof paths> }): Promise<string[]> {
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
