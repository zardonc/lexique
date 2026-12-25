import { authorizedFetch, ReloginRequired } from './cloud-auth';
import { commitWrites, readStores } from './database';
import { readState } from './state';
import type { WebContext } from './state';
import type { Binding, Directory, DriveFile } from './sync-types';
import type { FileQuery, RemoteDrive } from './remote-drive';
import { deletion, readBytes, verifyDeletion } from './remote-drive';
import type { GcReplacement } from './sync-gc';

const API = 'https://www.googleapis.com/drive/v3';
const FOLDER = 'application/vnd.google-apps.folder';
const fields = 'id,name,description,mimeType,parents,appProperties,trashed,modifiedTime';
const REQUEST_TIMEOUT_MS = 15_000;
const validId = (value: unknown): value is string => typeof value === 'string' && /^[A-Za-z0-9_-]+$/.test(value);
export class DriveError extends Error {
  constructor(readonly status: number, message: string, readonly invalidCursor = false) { super(message); }
}
function isRecordOfStrings(value: unknown): value is Record<string, string> {
  return !!value && typeof value === 'object' && !Array.isArray(value) && Object.values(value).every((entry) => typeof entry === 'string');
}
function isInvalidPageTokenError(body: string): boolean {
  try {
    const parsed = JSON.parse(body) as { error?: { message?: unknown; errors?: readonly { location?: unknown; reason?: unknown }[] } };
    const error = parsed.error;
    return Array.isArray(error?.errors) &&
      error.errors.some((detail) =>
        detail?.location === 'pageToken' ||
        (detail?.location == null && detail?.reason === 'invalid' && error.message === 'Invalid Value'));
  } catch { return false; }
}
function validAppProperties(value: unknown): boolean {
  return value === undefined || isRecordOfStrings(value);
}
function validOptionalFields(row: DriveFile): boolean {
  return validAppProperties(row.appProperties) &&
    (row.description === undefined || typeof row.description === 'string') &&
    (row.trashed === undefined || typeof row.trashed === 'boolean');
}
function file(value: unknown): DriveFile {
  const row = value as DriveFile;
  if (!row || !validId(row.id) || typeof row.name !== 'string' ||
    typeof row.mimeType !== 'string' || !Array.isArray(row.parents) || row.parents.some((id) => !validId(id)) ||
    !validOptionalFields(row)) throw new Error('Invalid Drive file metadata');
  return row;
}
function hasAppProperties(row: DriveFile, expected?: Readonly<Record<string, string>>): boolean {
  return !expected || Object.entries(expected).every(([key, value]) => row.appProperties?.[key] === value);
}
function matchesMetadata(row: DriveFile, target: Pick<FolderTarget, 'appProperties' | 'description'>): boolean {
  return hasAppProperties(row, target.appProperties) && (target.description === undefined || row.description === target.description);
}
interface FolderTarget {
  readonly path: string;
  readonly parent: string;
  readonly description?: string;
  readonly appProperties?: Readonly<Record<string, string>>;
}
function matchesFolder(row: DriveFile, target: FolderTarget, name: string): boolean {
  return row.name === name && row.mimeType === FOLDER && (target.parent === 'root' || row.parents.includes(target.parent)) && matchesMetadata(row, target);
}
interface ObjectMetadata {
  readonly id: string;
  readonly name: string;
  readonly description: string;
  readonly parents: readonly string[];
  readonly mimeType: string;
  readonly appProperties: Readonly<Record<string, string>>;
}
export class GoogleDrive implements RemoteDrive {
  constructor(private readonly context: WebContext, readonly sub: string) {}
  private fetch(url: string, init: RequestInit = {}): Promise<Response> {
    return authorizedFetch(url, { ...init, signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS) }, this.sub);
  }
  async delete(binding: Binding, replacement: GcReplacement, path: string) {
    const object = deletion(this.context, { binding, replacement, path }), files = paths(await this.scan(binding.remote_root_id), binding.remote_root_id);
    const datasetFile = files.get('dataset.json'); if (!datasetFile) throw new Error('Selected dataset metadata is missing');
    const metadata = this.context.core.bytes<{ dataset_id: string }>(15, await this.bytes(datasetFile.id));
    if (metadata.dataset_id !== object.dataset_id) throw new Error('Managed deletion belongs to another dataset');
    const file = files.get(path); if (!file) return;
    try { await verifyDeletion(this.context, object, await this.bytes(file.id)); }
    catch (cause) { if (cause instanceof DriveError && cause.status === 404) return; throw cause; }
    const response = await this.fetch(`${API}/files/${encodeURIComponent(file.id)}`, { method: 'DELETE' });
    if (!response.ok && response.status !== 404) throw new DriveError(response.status, `Managed Google deletion failed (${response.status})`);
  }
  async find({ parent, name, folders }: FileQuery) {
    const query = ['trashed = false', ...parent ? [`'${parent.replaceAll("'", "\\'")}' in parents`] : [],
      ...name ? [`name = '${name.replaceAll("'", "\\'")}'`] : [], ...folders ? [`mimeType = '${FOLDER}'`] : []];
    return this.list(query.join(' and '));
  }
  private async json(path: string, init: RequestInit = {}): Promise<Record<string, unknown>> {
    const response = await this.fetch(`${API}/${path}`, init);
    if (!response.ok) {
      const invalidCursor = response.status === 400 && isInvalidPageTokenError(await response.text().catch(() => ''));
      throw new DriveError(response.status, `Google Drive request failed (${response.status})`, invalidCursor);
    }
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
    const response = await this.fetch(`${API}/files/${encodeURIComponent(id)}?alt=media`);
    if (!response.ok) throw new DriveError(response.status, `Google Drive object read failed (${response.status})`);
    return readBytes(response, 'Drive');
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
    catch (cause) {
      if (cause instanceof DriveError && (cause.status === 410 || cause.status === 400 && cause.invalidCursor)) return this.scan(root);
      throw cause;
    }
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
  private async folder(binding: Binding, target: FolderTarget): Promise<string> {
    const name = target.path.split('/').at(-1)!, existing = await this.list(`'${target.parent}' in parents and name = '${name.replaceAll("'", "\\'")}' and trashed = false`);
    if (existing.length > 1) throw new Error('Duplicate Drive folder path');
    if (existing.length) {
      if (existing[0].mimeType !== FOLDER) throw new Error('Drive folder path contains a file');
      if (!matchesMetadata(existing[0], target)) throw new Error('Drive folder metadata mismatch');
      return existing[0].id;
    }
    const id = await this.reserve(binding, target.path);
    const body = { id, name, parents: [target.parent], mimeType: FOLDER,
      ...target.description !== undefined ? { description: target.description } : {},
      ...target.appProperties ? { appProperties: target.appProperties } : {} };
    const response = await this.fetch(`${API}/files?fields=${fields}`, { method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body) });
    if (!response.ok && response.status !== 409) throw new DriveError(response.status, `Drive folder creation failed (${response.status})`);
    const row = file(await this.json(`files/${id}?fields=${fields}`));
    if (!matchesFolder(row, target, name)) throw new Error('Drive folder identity collision');
    return id;
  }
  async root(binding: Binding): Promise<string> {
    return this.folder(binding, { path: binding.name, parent: 'root', appProperties: { lexique_role: 'dataset_root', lexique_dataset_id: binding.dataset_id } });
  }
  async upload(binding: Binding, path: string, text: string): Promise<void> {
    const parent = await this.parent(binding, path);
    const id = await this.reserve(binding, path), name = path.split('/').at(-1)!;
    const metadata: ObjectMetadata = { id, name, description: path, parents: [parent], mimeType: 'application/json',
      appProperties: { lexique_root: binding.remote_root_id } };
    const failure = await this.postObject(metadata, text);
    try { await this.verifyObject({ id, parent, name, path, root: binding.remote_root_id }, text); }
    catch (cause) { if (cause instanceof DriveError && cause.status === 404 && failure) throw failure; throw cause; }
  }
  private async parent(binding: Binding, path: string) {
    let parent = binding.remote_root_id, prefix = '';
    const parts = path.split('/');
    for (const name of parts.slice(0, -1)) {
      prefix += `${prefix ? '/' : ''}${name}`;
      parent = await this.folder(binding, { path: prefix, parent, description: prefix, appProperties: { lexique_root: binding.remote_root_id } });
    }
    return parent;
  }
  private async postObject(metadata: ObjectMetadata, text: string): Promise<unknown> {
    const boundary = `lexique_${crypto.randomUUID()}`;
    const body = `--${boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n${JSON.stringify(metadata)}\r\n--${boundary}\r\nContent-Type: application/json\r\n\r\n${text}\r\n--${boundary}--\r\n`;
    try { const response = await this.fetch(`https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart`, {
      method: 'POST', headers: { 'Content-Type': `multipart/related; boundary=${boundary}` }, body });
      if (!response.ok && response.status !== 409) return new DriveError(response.status, `Drive upload failed (${response.status})`);
    } catch (cause) { if (cause instanceof ReloginRequired) throw cause; return cause; }
  }
  private async verifyObject(identity: { id: string; parent: string; name: string; path: string; root: string }, text: string) {
    const row = file(await this.json(`files/${identity.id}?fields=${fields}`));
    if (row.name !== identity.name || !row.parents.includes(identity.parent) || row.trashed ||
      row.description !== identity.path || row.appProperties?.lexique_root !== identity.root) throw new Error('Immutable Drive object moved or changed');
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
