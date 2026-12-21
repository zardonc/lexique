import { authorizedFetch, authorizationGeneration, ReloginRequired } from './cloud-auth';
import { DriveError, paths } from './google-drive';
import type { WebContext } from './state';
import type { Binding, Directory, DriveFile } from './sync-types';
import type { FileQuery, RemoteDrive } from './remote-drive';
import { deletion, verifyDeletion } from './remote-drive';
import type { GcReplacement } from './sync-gc';
import { uploadObject } from './onedrive-upload';

export const GRAPH = 'https://graph.microsoft.com/v1.0/';
const FOLDER = 'application/vnd.google-apps.folder';
const fields = 'id,name,folder,file,parentReference,lastModifiedDateTime,@microsoft.graph.downloadUrl';
export function itemId(value: unknown): string {
  if (typeof value !== 'string' || !/^[a-z\d!_-]+$/iu.test(value)) throw new Error('Invalid OneDrive item identity');
  return value;
}
export function graphLink(value: unknown): string {
  if (typeof value !== 'string') throw new Error('Invalid Graph page link');
  const url = new URL(value);
  if (url.origin !== 'https://graph.microsoft.com' || url.username || url.password || !url.pathname.startsWith('/v1.0/')) throw new Error('Invalid Graph page link');
  return url.href;
}
export function signedLink(value: unknown): string {
  if (typeof value !== 'string') throw new Error('Invalid OneDrive transfer URL');
  const url = new URL(value);
  if (url.protocol !== 'https:' || url.username || url.password || url.hash) throw new Error('Invalid OneDrive transfer URL');
  return url.href;
}
function file(value: Record<string, unknown>): DriveFile {
  const parent = value.parentReference as { id?: unknown } | undefined;
  if (typeof value.name !== 'string' || !value.name || (!value.folder && !value.file) || !parent) throw new Error('Invalid OneDrive file metadata');
  return { id: itemId(value.id), name: value.name, parents: [itemId(parent.id)], mimeType: value.folder ? FOLDER : 'application/json',
    modifiedTime: typeof value.lastModifiedDateTime === 'string' ? value.lastModifiedDateTime : undefined };
}
function retryDelay(response: Response, attempt: number) {
  const value = response.headers.get('retry-after'), numeric = Number(value);
  const delay = value ? Number.isFinite(numeric) ? numeric * 1000 : Date.parse(value) - Date.now() : 250 * (attempt + 1);
  return Math.min(60_000, Math.max(0, Number.isFinite(delay) ? delay : 250));
}
export class OneDrive implements RemoteDrive {
  private readonly generation = authorizationGeneration();
  constructor(private readonly context: WebContext, readonly sub: string) {}
  async delete(binding: Binding, replacement: GcReplacement, path: string) {
    const object = deletion(this.context, { binding, replacement, path });
    if (!(await this.children(await this.appRoot())).some((r) => r.id === binding.remote_root_id && r.mimeType === FOLDER)) throw new Error('Selected dataset is outside the OneDrive application folder');
    const files = paths(await this.directory(binding.remote_root_id), binding.remote_root_id), datasetFile = files.get('dataset.json');
    if (!datasetFile || this.context.core.bytes<{ dataset_id: string }>(15, await this.bytes(datasetFile.id)).dataset_id !== object.dataset_id) throw new Error('Managed deletion belongs to another dataset');
    const file = files.get(path); if (!file) return;
    try { await verifyDeletion(this.context, object, await this.bytes(file.id)); }
    catch (cause) { if (cause instanceof DriveError && cause.status === 404) return; throw cause; }
    const response = await this.request(`me/drive/items/${encodeURIComponent(itemId(file.id))}`, { method: 'DELETE' });
    if (!response.ok && response.status !== 404) throw new DriveError(response.status, `Managed OneDrive deletion failed (${response.status})`);
  }
  async request(path: string, init: RequestInit = {}): Promise<Response> {
    if (this.generation !== authorizationGeneration()) throw new ReloginRequired('OneDrive authorization was cleared.');
    const url = path.startsWith('https:') ? graphLink(path) : `${GRAPH}${path}`;
    for (let attempt = 0; ; attempt++) {
      const response = await authorizedFetch(url, { ...init, signal: AbortSignal.timeout(15_000) }, { provider: 'onedrive', sub: this.sub });
      if (attempt === 2 || response.status !== 429 && response.status < 500) return response;
      await response.body?.cancel(); await new Promise((resolve) => setTimeout(resolve, retryDelay(response, attempt)));
    }
  }
  async json(path: string, init: RequestInit = {}): Promise<Record<string, unknown>> {
    const response = await this.request(path, init);
    if (!response.ok) throw new DriveError(response.status, `OneDrive request failed (${response.status})`);
    const value: unknown = await response.json();
    if (!value || Array.isArray(value) || typeof value !== 'object') throw new Error('Invalid Graph response');
    return value as Record<string, unknown>;
  }
  private async appRoot(): Promise<string> {
    const row = await this.json(`me/drive/special/approot?$select=${fields}`);
    if (!row.folder) throw new Error('OneDrive application root is not a folder'); return itemId(row.id);
  }
  private async children(parent: string): Promise<DriveFile[]> {
    let path = `me/drive/items/${encodeURIComponent(itemId(parent))}/children?$select=${fields}`;
    const found: DriveFile[] = [], seen = new Set<string>();
    while (path) {
      if (seen.has(path) || seen.size >= 10_000) throw new Error('Repeated or excessive Graph listing pages'); seen.add(path);
      const page = await this.json(path);
      if (!Array.isArray(page.value)) throw new Error('Invalid Graph listing');
      for (const value of page.value) { const row = file(value); if (!row.parents.includes(parent)) throw new Error('OneDrive child parent mismatch'); found.push(row); }
      path = page['@odata.nextLink'] === undefined ? '' : graphLink(page['@odata.nextLink']);
    }
    return found;
  }
  async find(query: FileQuery): Promise<DriveFile[]> {
    if (query.parent) return (await this.children(query.parent)).filter((row) => (!query.name || row.name === query.name) && (!query.folders || row.mimeType === FOLDER));
    const roots = (await this.children(await this.appRoot())).filter((row) => row.mimeType === FOLDER);
    if (query.folders) return roots;
    const files: DriveFile[] = []; for (const root of roots) files.push(...await this.children(root.id));
    return files.filter((row) => !query.name || row.name === query.name);
  }
  async bytes(id: string): Promise<Uint8Array> {
    for (let attempt = 0; ; attempt++) {
      const row = await this.json(`me/drive/items/${encodeURIComponent(itemId(id))}?$select=${fields}`);
      if (row.id !== id) throw new Error('OneDrive download identity mismatch');
      const response = await fetch(signedLink(row['@microsoft.graph.downloadUrl']), { mode: 'cors', credentials: 'omit', cache: 'no-store', redirect: 'error', signal: AbortSignal.timeout(15_000) });
      if (!attempt && [401, 403].includes(response.status)) { await response.body?.cancel(); continue; }
      if (!response.ok) throw new DriveError(response.status, `OneDrive object read failed (${response.status})`);
      return readBytes(response);
    }
  }
  async directory(root: string, previous?: Directory): Promise<Directory> {
    try { return await this.delta(root, previous); }
    catch (cause) { if (cause instanceof DriveError && cause.status === 410) return this.delta(root); throw cause; }
  }
  private async delta(root: string, previous?: Directory): Promise<Directory> {
    const files = new Map(previous?.files.map((row) => [row.id, row])), seen = new Set<string>();
    let path = previous?.cursor ?? `me/drive/items/${encodeURIComponent(itemId(root))}/delta?$select=${fields},deleted`;
    for (;;) {
      if (seen.has(path) || seen.size >= 10_000) throw new Error('Repeated or excessive Graph delta pages'); seen.add(path);
      const page = await this.json(path); if (!Array.isArray(page.value)) throw new Error('Invalid Graph delta page');
      updateFiles(files, page.value, root);
      if (page['@odata.nextLink'] !== undefined) { path = graphLink(page['@odata.nextLink']); continue; }
      return { files: [...files.values()], cursor: graphLink(page['@odata.deltaLink']) };
    }
  }
  async folder(parent: string, name: string): Promise<string> {
    const matches = await this.find({ parent, name });
    validateFolder(matches);
    if (matches[0]) return matches[0].id;
    const response = await this.request(`me/drive/items/${encodeURIComponent(itemId(parent))}/children`, { method: 'POST',
      headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name, folder: {}, '@microsoft.graph.conflictBehavior': 'fail' }) });
    if ([409, 412].includes(response.status)) { const found = await this.find({ parent, name }); if (found.length === 1 && found[0].mimeType === FOLDER) return found[0].id; }
    if (!response.ok) throw new DriveError(response.status, `OneDrive folder creation failed (${response.status})`);
    const row = file(await response.json()); validateCreatedFolder(row, { parent, name }); return row.id;
  }
  async root(binding: Binding) { return this.folder(await this.appRoot(), binding.name); }
  async upload(binding: Binding, path: string, text: string) {
    if (binding.provider !== 'onedrive' || binding.account_sub !== this.sub) throw new Error('OneDrive upload binding mismatch');
    if (!/^(?!\/)(?!.*(?:^|\/)\.\.?\/)[a-z\d._/-]+$/iu.test(path) || path.split('/').some((part) => !part || part === '..' || part === '.')) throw new Error('Invalid OneDrive relative path');
    let parent = binding.remote_root_id; const parts = path.split('/');
    for (const name of parts.slice(0, -1)) parent = await this.folder(parent, name);
    await uploadObject({ context: this.context, drive: this, binding, parent, name: parts.at(-1)!, path, generation: this.generation }, new TextEncoder().encode(text));
  }
}
function updateFiles(files: Map<string, DriveFile>, values: readonly Record<string, unknown>[], root: string) {
  for (const value of values) { const id = itemId(value?.id); if (id === root) continue; if (value.deleted) files.delete(id); else files.set(id, file(value)); }
}
function validateFolder(matches: readonly DriveFile[]) {
  if (matches.length > 1 || matches[0] && matches[0].mimeType !== FOLDER) throw new Error('OneDrive folder path collision');
}
function validateCreatedFolder(row: DriveFile, expected: { parent: string; name: string }) {
  if (row.name !== expected.name || !row.parents.includes(expected.parent) || row.mimeType !== FOLDER) throw new Error('OneDrive folder identity mismatch');
}
async function readBytes(response: Response) {
  if (!response.body) throw new Error('OneDrive object has no response body');
  const reader = response.body.getReader(), chunks: Uint8Array[] = []; let length = 0;
  try {
    for (;;) { const part = await reader.read(); if (part.done) break; length += part.value.length;
      if (length > 64 * 1024 * 1024) throw new Error('OneDrive object exceeds 64 MiB'); chunks.push(part.value); }
  } finally { await reader.cancel().catch(() => {}); }
  const bytes = new Uint8Array(length); let offset = 0; for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; } return bytes;
}
