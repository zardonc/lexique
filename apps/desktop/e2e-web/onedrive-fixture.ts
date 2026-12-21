import type { BrowserContext, Page, Route } from '@playwright/test';

export interface GraphFile { readonly id: string; name: string; readonly parent: string; readonly folder: boolean; bytes: Buffer; deleted?: boolean }
interface Session { readonly id: string; readonly parent: string; readonly name: string; readonly size: number; bytes: Buffer; offset: number; expires: string }
const API = 'https://graph.microsoft.com/v1.0/';
export class GraphFixture {
  readonly files = new Map<string, GraphFile>();
  readonly sessions = new Map<string, Session>();
  readonly requests: { readonly url: string; readonly method: string; readonly authorization?: string; readonly range?: string }[] = [];
  readonly events: GraphFile[] = [];
  readonly published: string[] = [];
  sub = 'microsoft-personal-A'; invalidCursor = false; failAfterBytes = Infinity; loseResponse = false;
  corruptPath = ''; failPath = ''; missingRanges: string[] | undefined; expireSession = false; statusGone = false; status416 = false;
  signedOut = false; goneStatus = 404;
  failDeletePath = ''; loseDeleteResponsePath = ''; readonly deleted: string[] = [];
  afterDelete?: () => Promise<void>;
  private next = 1;
  async attach(target: Page | BrowserContext) {
    await target.route('**/api/auth/providers', (route) => this.reply(route, { providers: [{ provider: 'google_drive', client_id_hint: 'goog…test.com', login_enabled: true },
      { provider: 'onedrive', client_id_hint: '1111…55555555', login_enabled: true }] }));
    await target.route('**/api/auth/onedrive/session', (route) => this.reply(route, { provider: 'onedrive', sub: this.sub }, this.signedOut ? 401 : 200));
    await target.route('**/api/auth/onedrive/token', (route) => this.reply(route, { access_token: 'short-lived-microsoft-fixture', expires_in: 3600, sub: this.sub }, this.signedOut ? 401 : 200));
    await target.route('**/api/auth/onedrive/logout', (route) => { this.signedOut = true; return route.fulfill({ status: 204 }); });
    await target.route('https://graph.microsoft.com/**', (route) => this.graph(route));
    await target.route('https://download.files.1drv.com/**', (route) => this.download(route));
    await target.route('https://upload.1drv.com/**', (route) => this.transfer(route));
  }
  private async reply(route: Route, body: unknown, status = 200) {
    await route.fulfill({ status, contentType: 'application/json', headers: this.cors(route), body: JSON.stringify(body) });
  }
  private cors(route: Route) { return { 'Access-Control-Allow-Origin': route.request().headers().origin ?? '*',
    'Access-Control-Allow-Headers': 'Authorization,Content-Type,Content-Range', 'Access-Control-Allow-Methods': 'GET,POST,PUT,DELETE,OPTIONS', 'Cache-Control': 'no-store' }; }
  private request(route: Route) {
    const request = route.request(), headers = request.headers();
    this.requests.push({ url: request.url(), method: request.method(), authorization: headers.authorization, range: headers['content-range'] });
    return new URL(request.url());
  }
  private info(row: GraphFile) {
    return { id: row.id, name: row.name, parentReference: { id: row.parent }, ...row.deleted ? { deleted: {} } : row.folder ? { folder: {} } : { file: {} },
      lastModifiedDateTime: '2026-12-20T10:00:00Z', '@microsoft.graph.downloadUrl': `https://download.files.1drv.com/bytes/${row.id}` };
  }
  path(row: GraphFile): string {
    let path = row.name, parent = this.files.get(row.parent);
    while (parent && parent.parent !== 'approot') { path = `${parent.name}/${path}`; parent = this.files.get(parent.parent); }
    return path;
  }
  private async graph(route: Route) {
    const url = this.request(route), path = decodeURIComponent(url.pathname), method = route.request().method();
    if (method === 'OPTIONS') { await this.reply(route, {}); return; }
    if (path.endsWith('/special/approot')) { await this.reply(route, { id: 'approot', name: 'Lexique', folder: {} }); return; }
    const [id, action] = path.split('/items/')[1]?.split('/') ?? [];
    if (action === 'delta') { await this.delta(route, id, url); return; }
    if (action === 'children') { await this.children(route, id, url); return; }
    if (path.endsWith('/createUploadSession')) { await this.createUpload(route, path); return; }
    const row = this.existing(id); if (!row) { await this.reply(route, { error: 'notFound' }, 404); return; }
    if (method === 'DELETE') { await this.remove(route, row); return; }
    await this.reply(route, this.info(row));
  }
  private async remove(route: Route, row: GraphFile) {
    const path = this.path(row);
    if (this.failDeletePath && path.startsWith(this.failDeletePath)) { await this.reply(route, { error: 'unavailable' }, 503); return; }
    row.deleted = true; this.events.push(row); this.deleted.push(path);
    const callback = this.afterDelete; this.afterDelete = undefined; await callback?.();
    if (this.loseDeleteResponsePath && path.startsWith(this.loseDeleteResponsePath)) { this.loseDeleteResponsePath = ''; await route.abort('failed'); return; }
    await route.fulfill({ status: 204, headers: this.cors(route) });
  }
  private existing(id: string) { const row = this.files.get(id); return row && !row.deleted ? row : undefined; }
  private async children(route: Route, parent: string, url: URL) {
    if (route.request().method() === 'POST') {
      const body = route.request().postDataJSON() as { name: string; '@microsoft.graph.conflictBehavior': string };
      if (body['@microsoft.graph.conflictBehavior'] !== 'fail') throw new Error('Fixture requires immutable folder creation');
      if ([...this.files.values()].some((row) => row.parent === parent && row.name === body.name && !row.deleted)) { await this.reply(route, { error: 'conflict' }, 409); return; }
      const row: GraphFile = { id: `item-${this.next++}`, parent, name: body.name, folder: true, bytes: Buffer.alloc(0) }; this.put(row); await this.reply(route, this.info(row), 201); return;
    }
    const rows = [...this.files.values()].filter((row) => row.parent === parent && !row.deleted), offset = Number(url.searchParams.get('offset') ?? 0);
    await this.reply(route, { value: rows.slice(offset, offset + 2).map((row) => this.info(row)),
      ...offset + 2 < rows.length ? { '@odata.nextLink': `${API}me/drive/items/${parent}/children?offset=${offset + 2}` } : {} });
  }
  private within(row: GraphFile, root: string): boolean {
    if (row.parent === root) return true; const parent = this.files.get(row.parent); return !!parent && this.within(parent, root);
  }
  private async delta(route: Route, root: string, url: URL) {
    if (this.invalidCursor && url.searchParams.has('cursor')) { this.invalidCursor = false; await this.reply(route, { error: 'resyncRequired' }, 410); return; }
    const cursor = url.searchParams.get('cursor'), offset = Number(url.searchParams.get('offset') ?? 0);
    const rows = (cursor === null ? [...this.files.values()] : this.events.slice(Number(cursor))).filter((row) => this.within(row, root));
    const next = `${API}me/drive/items/${root}/delta?cursor=${cursor ?? '0'}&offset=${offset + 2}`;
    await this.reply(route, { value: rows.slice(offset, offset + 2).map((row) => row.deleted ? { id: row.id, deleted: {} } : this.info(row)),
      ...offset + 2 < rows.length ? { '@odata.nextLink': next } : { '@odata.deltaLink': `${API}me/drive/items/${root}/delta?cursor=${this.events.length}` } });
  }
  private async createUpload(route: Route, path: string) {
    const match = /\/items\/([^:]+):\/([^/]+):\/createUploadSession$/u.exec(path)!;
    const [, parent, name] = match, body = route.request().postDataJSON() as { item: { '@microsoft.graph.conflictBehavior': string } };
    if (body.item['@microsoft.graph.conflictBehavior'] !== 'fail') throw new Error('Fixture requires immutable upload session');
    if ([...this.files.values()].some((row) => row.parent === parent && row.name === name && !row.deleted)) { await this.reply(route, { error: 'conflict' }, 409); return; }
    const id = `upload-${this.next++}`, expires = new Date(Date.now() + (this.expireSession ? -1000 : 3600_000)).toISOString();
    this.sessions.set(id, { id, parent, name, size: 0, bytes: Buffer.alloc(0), offset: 0, expires });
    await this.reply(route, { uploadUrl: `https://upload.1drv.com/session/${id}`, expirationDateTime: expires, nextExpectedRanges: ['0-'] });
  }
  private async download(route: Route) {
    const url = this.request(route); if (route.request().method() === 'OPTIONS') { await this.reply(route, {}); return; }
    const row = this.files.get(url.pathname.split('/').at(-1)!);
    if (!row) { await this.reply(route, { error: 'notFound' }, 404); return; }
    const bytes = this.path(row) === this.corruptPath ? Buffer.concat([row.bytes, Buffer.from('corrupt')]) : row.bytes;
    await route.fulfill({ headers: this.cors(route), body: bytes, contentType: 'application/octet-stream' });
  }
  private async transfer(route: Route) {
    const url = this.request(route), method = route.request().method(); if (method === 'OPTIONS') { await this.reply(route, {}); return; }
    const session = this.sessions.get(url.pathname.split('/').at(-1)!); if (!session) { await this.reply(route, {}, 404); return; }
    if (method === 'GET' && this.statusGone) { this.statusGone = false; this.sessions.delete(session.id); await this.reply(route, {}, this.goneStatus); return; }
    if (method === 'GET') { await this.reply(route, { expirationDateTime: session.expires, nextExpectedRanges: this.missingRanges ?? [`${session.offset}-`] }); return; }
    await this.putFragment(route, session);
  }
  private async putFragment(route: Route, session: Session) {
    const [, first, last, size] = /^bytes (\d+)-(\d+)\/(\d+)$/u.exec(route.request().headers()['content-range'])!, start = Number(first), end = Number(last) + 1;
    if (this.status416) { this.status416 = false; await this.reply(route, {}, 416); return; }
    if (this.failTransfer(session)) { await this.reply(route, {}, 503); return; }
    if (start !== session.offset) { await this.reply(route, {}, 416); return; }
    if (end < Number(size) && (end - start) % 327_680) throw new Error('Fixture requires 320 KiB aligned fragments');
    const fragment = route.request().postDataBuffer()!; if (fragment.length !== end - start) throw new Error('Fixture fragment length mismatch');
    session.bytes = Buffer.concat([session.bytes, fragment]); session.offset = end;
    if (end === Number(size)) { const row: GraphFile = { id: `item-${this.next++}`, parent: session.parent, name: session.name, folder: false, bytes: session.bytes };
      this.put(row); this.published.push(this.path(row)); this.sessions.delete(session.id);
      if (this.loseResponse) { this.loseResponse = false; await route.abort('failed'); return; } await this.reply(route, this.info(row), 201); return; }
    await this.reply(route, { expirationDateTime: session.expires, nextExpectedRanges: [`${end}-`] }, 202);
  }
  private failTransfer(session: Session) { return session.offset >= this.failAfterBytes || !!this.failPath && this.path({ ...session, folder: false }).startsWith(this.failPath); }
  put(row: GraphFile) { this.files.set(row.id, row); this.events.push({ ...row }); }
}
