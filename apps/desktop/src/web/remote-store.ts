import { JsonEntry } from './wasm';
import type { Binding, Directory, RemoteFile } from './sync-types';
import { sha256 } from './sync-types';
import type { GcReplacement, ManagedDelete } from './sync-gc';
import type { WebContext } from './state';
import { canonicalJson } from './vocabulary';

export interface FileQuery { readonly parent?: string; readonly name?: string; readonly folders?: boolean }
/** Provider transport only; discovery, validation, merge and publication stay in the shared engine. */
export interface RemoteStore {
  find(query: FileQuery): Promise<RemoteFile[]>;
  bytes(id: string): Promise<Uint8Array>;
  directory(root: string, previous?: Directory): Promise<Directory>;
  root(binding: Binding): Promise<string>;
  upload(binding: Binding, path: string, text: string): Promise<void>;
  delete(binding: Binding, replacement: GcReplacement, path: string): Promise<void>;
}

export const MAX_OBJECT_BYTES = 64 * 1024 * 1024;

export class RemoteStoreError extends Error {
  constructor(readonly status: number, message: string, readonly invalidCursor = false) { super(message); }
}

export async function readBytes(response: Response, label: string): Promise<Uint8Array> {
  if (!response.body) throw new Error(`${label} object has no response body`);
  const reader = response.body.getReader(), chunks: Uint8Array[] = []; let length = 0;
  try {
    for (;;) {
      const part = await reader.read(); if (part.done) break;
      length += part.value.length;
      if (length > MAX_OBJECT_BYTES) throw new Error(`${label} object exceeds 64 MiB`);
      chunks.push(part.value);
    }
  } finally { await reader.cancel().catch(() => {}); }
  const bytes = new Uint8Array(length); let offset = 0;
  for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; }
  return bytes;
}

export function deletion(context: WebContext, { binding, replacement, path }: { readonly binding: Binding; readonly replacement: GcReplacement; readonly path: string }): ManagedDelete {
  if (replacement.dataset_id !== binding.dataset_id || replacement.epoch !== binding.epoch) throw new Error('GC proof belongs to another dataset');
  const object = context.core.call<ManagedDelete[]>(JsonEntry.managedDeletions, replacement).find((o) => o.path === path);
  if (!object) throw new Error('Deletion path lacks trusted replacement proof'); return object;
}
export async function verifyDeletion(context: WebContext, object: ManagedDelete, bytes: Uint8Array) {
  if (object.expected_record) {
    if (canonicalJson(context.core.bytes(object.path.startsWith('acks/') ? JsonEntry.replicaAcknowledgment : JsonEntry.commitManifest, bytes)) !== canonicalJson(object.expected_record)) throw new Error('Managed deletion record changed');
  } else if (bytes.length !== object.bytes || await sha256(bytes) !== object.sha256) throw new Error('Managed deletion object changed');
}

export function paths(directory: Directory, root: string): ReadonlyMap<string, RemoteFile> {
  const rows = new Map(directory.files.map((row) => [row.id, row])), result = new Map<string, RemoteFile>();
  for (const row of directory.files) {
    let current = row, path = row.name; const seen = new Set([row.id]);
    while (!current.parents.includes(root)) {
      const parent = rows.get(current.parents[0]); if (!parent || seen.has(parent.id)) { path = ''; break; }
      seen.add(parent.id); path = `${parent.name}/${path}`; current = parent;
    }
    if (path) { if (result.has(path)) throw new Error(`Duplicate remote object path: ${path}`); result.set(path, row); }
  }
  return result;
}
