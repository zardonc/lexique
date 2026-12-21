import { authorizedFetch, ReloginRequired } from './cloud-auth';
import { commitWrites, readStores } from './database';
import { readState } from './state';
import type { WebContext } from './state';
import type { Binding, Directory, DriveFile } from './sync-types';
import type { FileQuery, RemoteDrive } from './remote-drive';
import { deletion, verifyDeletion } from './remote-drive';
import type { GcReplacement } from './sync-gc';

const API = 'https://www.googleapis.com/drive/v3';
const FOLDER = 'application/vnd.google-apps.folder';
const fields = 'id,name,mimeType,parents,trashed,modifiedTime';
const validId = (value: unknown): value is string => typeof value === 'string' && /^[A-Za-z0-9_-]+$/.test(value);
export class DriveError extends Error { constructor(readonly status: number, message: string) { super(message); } }
function file(value: unknown): DriveFile {
  const row = value as DriveFile;
  if (!row || !validId(row.id) || typeof row.name !== 'string' ||
    typeof row.mimeType !== 'string' || !Array.isArray(row.parents) || row.parents.some((id) => !validId(id)) ||
    row.trashed !== undefined && typeof row.trashed !== 'boolean') throw new Error('Invalid Drive file metadata');
  return row;
}
export class GoogleDrive implements RemoteDrive {
  constructor(private readonly context: WebContext, readonly sub: string) {}
  async delete(binding: Binding, replacement: GcReplacement, path: string) {
    const object = deletion(this.context, { binding, replacement, path }), files = paths(await this.scan(binding.remote_root_id), binding.remote_root_id);
    const datasetFile = files.get('dataset.json'); if (!datasetFile) throw new Error('Selected dataset metadata is missing');
    const metadata = this.context.core.bytes<{ dataset_id: string }>(15, await this.bytes(datasetFile.id));
    if (metadata.dataset_id !== object.dataset_id) throw new Error('Managed deletion belongs to another dataset');
    const file = files.get(path); if (!file) return;
    try { await verifyDeletion(this.context, object, await this.bytes(file.id)); }
    catch (cause) { if (cause instanceof DriveError && cause.status === 404) return; throw cause; }
    const response = await authorizedFetch(`${API}/files/${encodeURIComponent(file.id)}`, { method: 'DELETE' }, this.sub);
    if (!response.ok && response.status !== 404) throw new DriveError(response.status, `Managed Google deletion failed (${response.status})`);
  }
  async find({ parent, name, folders }: FileQuery) {
    const query = ['trashed = false', ...parent ? [`'${parent.replaceAll("'", "\\'")}' in parents`] : [],
      ...name ? [`name = '${name.replaceAll("'", "\\'")}'`] : [], ...folders ? [`mimeType = '${FOLDER}'`] : []];
    return this.list(query.join(' and '));
  }
  private async json(path: string, init: RequestInit = {}): Promise<Record<string, unknown>> {
    const response = await authorizedFetch(`${API}/${path}`, init, this.sub);
    if (!response.ok) throw new DriveError(response.status, `Google Drive request failed (${response.status})`);
    return await response.json() as Record<string, unknown>;
  }
  async list(query: string): Promise<DriveFile[]> {
    const result: DriveFile[] = [], seen = new Set<string>(); let token = '';
    do {
      const params = new URLSearchParams({ q: query, pageSize: '1000', fields: `nextPageToken,files(${fields})`, spaces: 'drive' });
      if (token) params.set('pageToken', token);
      this.visitPage(seen, token); const page = await this.json(`files?${params}`);
      if (!Array.isArray(page.files)) throw new Error('Invalid Drive file listing');
      result.push(...page.files.map(file)); token = this.pageToken(page.nextPageToken);
    } while (token);
    return result;
  }
  private pageToken(value: unknown) { if (value === undefined) return ''; if (typeof value !== 'string' || !value) throw new Error('Invalid Drive page token'); return value; }
  private visitPage(seen: Set<string>, token: string) {
    if (seen.has(token)) throw new Error('Repeated Drive page token');
    if (seen.size >= 10_000) throw new Error('Drive listing exceeds the page limit'); seen.add(token);
  }
  async bytes(id: string): Promise<Uint8Array> {
    const response = await authorizedFetch(`${API}/files/${encodeURIComponent(id)}?alt=media`, {}, this.sub);
    if (!response.ok) throw new DriveError(response.status, `Google Drive object read failed (${response.status})`);
    const bytes = new Uint8Array(await response.arrayBuffer());
    if (bytes.length > 64 * 1024 * 1024) throw new Error('Drive object exceeds 64 MiB'); return bytes;
  }
  async startCursor(): Promise<string> {
    const value = (await this.json('changes/startPageToken?fields=startPageToken')).startPageToken;
    if (typeof value !== 'string' || !value) throw new Error('Invalid Drive changes cursor'); return value;
  }
  async scan(root: string): Promise<Directory> {
    if (!validId(root)) throw new Error('Invalid Drive root identity');
    const cursor = await this.startCursor(), files: DriveFile[] = [], pending = [root], seen = new Set([root]);
    while (pending.length) {
      const children = await this.list(`'${pending.shift()!}' in parents and trashed = false`);
      files.push(...children);
      for (const row of children.filter((row) => row.mimeType === FOLDER)) {
        if (seen.has(row.id)) throw new Error('Drive folder cycle or duplicate ancestry');
        if (seen.size >= 10_000) throw new Error('Drive directory exceeds the folder limit'); seen.add(row.id); pending.push(row.id);
      }
    }
    return this.changes({ files, cursor });
  }
  async changes(previous: Directory): Promise<Directory> {
    const files = new Map(previous.files.map((row) => [row.id, row])), seen = new Set<string>(); let token = previous.cursor;
    for (;;) {
      const params = new URLSearchParams({ pageToken: token, pageSize: '1000', spaces: 'drive', fields: `nextPageToken,newStartPageToken,changes(fileId,removed,file(${fields}))` });
      this.visitPage(seen, token); const page = await this.json(`changes?${params}`);
      if (!Array.isArray(page.changes)) throw new Error('Invalid Drive changes page');
      for (const change of page.changes as { fileId: string; removed?: boolean; file?: unknown }[]) this.change(files, change);
      const next = this.pageToken(page.nextPageToken);
      if (next) { token = next; continue; }
      const cursor = this.pageToken(page.newStartPageToken); if (!cursor) throw new Error('Drive changes page has no completed cursor');
      return { files: [...files.values()], cursor };
    }
  }
  private change(files: Map<string, DriveFile>, change: { fileId: string; removed?: boolean; file?: unknown }) {
    if (!change || !validId(change.fileId) || change.removed !== undefined && typeof change.removed !== 'boolean') throw new Error('Invalid Drive change identity');
    if (change.removed) { files.delete(change.fileId); return; }
    const row = file(change.file); if (row.id !== change.fileId) throw new Error('Drive change identity mismatch');
    if (row.trashed) files.delete(row.id); else files.set(row.id, row);
  }
  async directory(root: string, previous?: Directory): Promise<Directory> {
    if (!previous) return this.scan(root);
    try { return await this.changes(previous); }
    catch (cause) { if (cause instanceof DriveError && cause.status === 410) return this.scan(root); throw cause; }
  }
  async reserve(binding: Binding, path: string): Promise<string> {
    const key = `${binding.account_sub}:${binding.dataset_id}:${binding.remote_root_id}:${path}`;
    const rows = (await readStores(this.context.db, ['sync_upload_sessions'])).get('sync_upload_sessions') as { key: string; id: string }[];
    const existing = rows.find((row) => row.key === key); if (existing) return existing.id;
    const ids = (await this.json('files/generateIds?count=1&space=drive&type=files')).ids;
    if (!Array.isArray(ids) || ids.length !== 1 || typeof ids[0] !== 'string' || !/^[A-Za-z0-9_-]+$/.test(ids[0])) throw new Error('Invalid Drive generated identity');
    const state = await readState(this.context.db);
    await commitWrites(this.context.db, state.local.revision, [{ store: 'sync_upload_sessions', value: { key, id: ids[0] } }]); return ids[0];
  }
  private async folder(binding: Binding, path: string, parent: string): Promise<string> {
    const name = path.split('/').at(-1)!, existing = await this.list(`'${parent}' in parents and name = '${name.replaceAll("'", "\\'")}' and trashed = false`);
    if (existing.length > 1) throw new Error('Duplicate Drive folder path');
    if (existing.length) { if (existing[0].mimeType !== FOLDER) throw new Error('Drive folder path contains a file'); return existing[0].id; }
    const id = await this.reserve(binding, path);
    const response = await authorizedFetch(`${API}/files?fields=${fields}`, { method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id, name, parents: [parent], mimeType: FOLDER }) }, this.sub);
    if (!response.ok && response.status !== 409) throw new DriveError(response.status, `Drive folder creation failed (${response.status})`);
    const row = file(await this.json(`files/${id}?fields=${fields}`));
    if (row.name !== name || row.mimeType !== FOLDER || parent !== 'root' && !row.parents.includes(parent)) throw new Error('Drive folder identity collision'); return id;
  }
  async root(binding: Binding): Promise<string> { return this.folder(binding, binding.name, 'root'); }
  async upload(binding: Binding, path: string, text: string): Promise<void> {
    const parent = await this.parent(binding, path);
    const id = await this.reserve(binding, path), name = path.split('/').at(-1)!;
    const failure = await this.postObject({ id, name, parents: [parent], mimeType: 'application/json' }, text);
    try { await this.verifyObject({ id, parent, name }, text); }
    catch (cause) { if (cause instanceof DriveError && cause.status === 404 && failure) throw failure; throw cause; }
  }
  private async parent(binding: Binding, path: string) {
    let parent = binding.remote_root_id, prefix = '';
    const parts = path.split('/');
    for (const name of parts.slice(0, -1)) { prefix += `${prefix ? '/' : ''}${name}`; parent = await this.folder(binding, prefix, parent); }
    return parent;
  }
  private async postObject(metadata: { id: string; name: string; parents: string[]; mimeType: string }, text: string): Promise<unknown> {
    const boundary = `lexique_${crypto.randomUUID()}`;
    const body = `--${boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n${JSON.stringify(metadata)}\r\n--${boundary}\r\nContent-Type: application/json\r\n\r\n${text}\r\n--${boundary}--\r\n`;
    try { const response = await authorizedFetch(`https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart`, {
      method: 'POST', headers: { 'Content-Type': `multipart/related; boundary=${boundary}` }, body }, this.sub);
      if (!response.ok && response.status !== 409) return new DriveError(response.status, `Drive upload failed (${response.status})`);
    } catch (cause) { if (cause instanceof ReloginRequired) throw cause; return cause; }
  }
  private async verifyObject(identity: { id: string; parent: string; name: string }, text: string) {
    const row = file(await this.json(`files/${identity.id}?fields=${fields}`));
    if (row.name !== identity.name || !row.parents.includes(identity.parent) || row.trashed) throw new Error('Immutable Drive object moved or changed');
    const actual = await this.bytes(identity.id), expected = new TextEncoder().encode(text);
    if (actual.length !== expected.length || actual.some((value, index) => value !== expected[index])) throw new Error('Immutable Drive object contains different bytes');
  }
}
export function paths(directory: Directory, root: string): ReadonlyMap<string, DriveFile> {
  const rows = new Map(directory.files.map((row) => [row.id, row])), result = new Map<string, DriveFile>();
  for (const row of directory.files) {
    let current = row, path = row.name; const seen = new Set([row.id]);
    while (!current.parents.includes(root)) {
      const parent = rows.get(current.parents[0]); if (!parent || seen.has(parent.id)) { path = ''; break; }
      seen.add(parent.id); path = `${parent.name}/${path}`; current = parent;
    }
    if (path) { if (result.has(path)) throw new Error(`Duplicate Drive object path: ${path}`); result.set(path, row); }
  }
  return result;
}
