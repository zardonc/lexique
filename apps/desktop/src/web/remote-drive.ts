import type { Binding, Directory, DriveFile } from './sync-types';
import { sha256 } from './sync-types';
import type { GcReplacement, ManagedDelete } from './sync-gc';
import type { WebContext } from './state';
import { canonicalJson } from './vocabulary';

export interface FileQuery { readonly parent?: string; readonly name?: string; readonly folders?: boolean }
/** Provider transport only; discovery, validation, merge and publication stay in the shared engine. */
export interface RemoteDrive {
  find(query: FileQuery): Promise<DriveFile[]>;
  bytes(id: string): Promise<Uint8Array>;
  directory(root: string, previous?: Directory): Promise<Directory>;
  root(binding: Binding): Promise<string>;
  upload(binding: Binding, path: string, text: string): Promise<void>;
  delete(binding: Binding, replacement: GcReplacement, path: string): Promise<void>;
}

export function deletion(context: WebContext, { binding, replacement, path }: { readonly binding: Binding; readonly replacement: GcReplacement; readonly path: string }): ManagedDelete {
  if (replacement.dataset_id !== binding.dataset_id || replacement.epoch !== binding.epoch) throw new Error('GC proof belongs to another dataset');
  const object = context.core.call<ManagedDelete[]>(25, replacement).find((o) => o.path === path);
  if (!object) throw new Error('Deletion path lacks trusted replacement proof'); return object;
}
export async function verifyDeletion(context: WebContext, object: ManagedDelete, bytes: Uint8Array) {
  if (object.expected_record) {
    if (canonicalJson(context.core.bytes(object.path.startsWith('acks/') ? 19 : 4, bytes)) !== canonicalJson(object.expected_record)) throw new Error('Managed deletion record changed');
  } else if (bytes.length !== object.bytes || await sha256(bytes) !== object.sha256) throw new Error('Managed deletion object changed');
}
