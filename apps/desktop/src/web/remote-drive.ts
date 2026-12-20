import type { Binding, Directory, DriveFile } from './sync-types';

export interface FileQuery { readonly parent?: string; readonly name?: string; readonly folders?: boolean }
/** Provider transport only; discovery, validation, merge and publication stay in the shared engine. */
export interface RemoteDrive {
  find(query: FileQuery): Promise<DriveFile[]>;
  bytes(id: string): Promise<Uint8Array>;
  directory(root: string, previous?: Directory): Promise<Directory>;
  root(binding: Binding): Promise<string>;
  upload(binding: Binding, path: string, text: string): Promise<void>;
}
