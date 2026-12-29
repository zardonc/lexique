import type { Page, Route, BrowserContext } from '@playwright/test';
import type { WebRuntimeAdapter } from '../src/web/runtime';

interface RemoteFile { id: string; name: string; description?: string; mimeType: string; parents: string[]; appProperties?: Record<string, string>; bytes?: string; trashed?: boolean }
export class GoogleFixture {
  readonly files = new Map<string, RemoteFile>();
  readonly events: RemoteFile[] = [];
  readonly published: string[] = [];
  readonly requests: { url: string; method: string; authorization: string | undefined }[] = [];
  sub = 'google-account-A'; token = 'short-lived-test-token'; tokenLifetime = 3600; tokenFailure = false; tokenRequests = 0;
  failPath = ''; loseResponsePath = ''; invalidCursor = false; invalidCursor400 = false; corruptPath = ''; pageSize = 2;
  invalidCursorLocation: string | null | undefined = null;
  revokedPath = ''; failCheckpoint = false;
  repeatPages = false;
  revokedUploadPath = '';
  failDeletePath = ''; loseDeleteResponsePath = ''; readonly deleted: string[] = [];
  afterDelete?: () => Promise<void>;
  private next = 1;
  // Keep Playwright request interception off the real service worker during takeover.
  async attachToWindow(context: BrowserContext) {
    const handlers = new Map<string, (route: Route) => unknown>();
    await this.attach({ route: async (pattern, handler) => { handlers.set(String(pattern), handler); } });
    await context.exposeBinding('googleRequest', async (_source, request: {
      url: string; method: string; headers: Record<string, string>; body: string;
    }) => {
      const url = new URL(request.url);
      const pattern = url.origin === 'https://www.googleapis.com' ? url.origin + '/**' : '**' + url.pathname;
      const handle = handlers.get(pattern);
      if (!handle) throw new Error('Unexpected cloud fixture request');
      let response: Parameters<Route['fulfill']>[0] | undefined;
      await handle({
        request: () => ({ url: () => request.url, method: () => request.method, headers: () => request.headers,
          postData: () => request.body, postDataJSON: () => JSON.parse(request.body) }),
        fulfill: async (value: Parameters<Route['fulfill']>[0]) => { response = value; },
        abort: async () => { throw new Error('Cloud request failed'); },
      } as unknown as Route);
      if (!response) throw new Error('Missing cloud fixture response');
      return response;
    });
    await context.addInitScript(() => {
      const original = window.fetch;
      window.fetch = async (input, init) => {
        const url = new URL(input instanceof Request ? input.url : String(input), location.href);
        if (url.origin !== 'https://www.googleapis.com' && !url.pathname.startsWith('/api/auth/')) return original(input, init);
        const request = new Request(input, init);
        const bridge = window as unknown as Window & { googleRequest: (request: object) => Promise<ResponseInit & { body?: string; contentType?: string }> };
        const result = await bridge.googleRequest({ url: request.url, method: request.method,
          headers: Object.fromEntries(request.headers), body: await request.text() });
        const headers = new Headers(result.headers);
        if (result.contentType) headers.set('Content-Type', result.contentType);
        return new Response(result.body, { status: result.status, headers });
      };
    });
  }
  async attach(target: Pick<BrowserContext, 'route'>) {
    await target.route('**/api/auth/providers', (route) => route.fulfill({ status: 200, contentType: 'application/json',
      body: JSON.stringify({ providers: [{ provider: 'google_drive', client_id_hint: 'goog…test.com', login_enabled: true }] }) }));
    await target.route('**/api/auth/google_drive/session', (route) => route.fulfill({ status: this.tokenFailure ? 401 : 200,
      contentType: 'application/json', headers: { 'Cache-Control': 'no-store' },
      body: JSON.stringify({ provider: 'google_drive', sub: this.sub, email: 'learner@example.test' }) }));
    await target.route('**/api/auth/google_drive/token', async (route) => {
      this.tokenRequests++;
      await route.fulfill({ status: this.tokenFailure ? 401 : 200, contentType: 'application/json', headers: { 'Cache-Control': 'no-store' },
        body: JSON.stringify(this.tokenFailure ? { error: 'reauthorization_needed' } : { access_token: this.token, sub: this.sub, email: 'learner@example.test', expires_in: this.tokenLifetime }) });
    });
    await target.route('https://www.googleapis.com/**', (route) => this.handle(route));
  }
  private async reply(route: Route, value: unknown, status = 200) {
    await route.fulfill({ status, contentType: 'application/json', headers: { 'Access-Control-Allow-Origin': new URL(route.request().headers().origin ?? 'http://127.0.0.1').origin,
      'Access-Control-Allow-Headers': 'Authorization,Content-Type', 'Access-Control-Allow-Methods': 'GET,POST,DELETE,OPTIONS', 'Cache-Control': 'no-store' }, body: JSON.stringify(value) });
  }
  private async handle(route: Route) {
    const request = route.request(), url = new URL(request.url()), method = request.method();
    this.requests.push({ url: request.url(), method, authorization: request.headers().authorization });
    if (method === 'OPTIONS') { await this.reply(route, {}); return; }
    if (url.pathname.endsWith('/generateIds')) { await this.reply(route, { ids: [`drive-${this.next++}`] }); return; }
    if (url.pathname.endsWith('/startPageToken')) { await this.reply(route, { startPageToken: String(this.events.length) }); return; }
    if (url.pathname.endsWith('/changes')) { await this.changes(route, url); return; }
    if (url.pathname.startsWith('/upload/')) { await this.upload(route); return; }
    if (url.pathname.endsWith('/files')) {
      if (method === 'POST') { await this.create(route, request.postDataJSON() as RemoteFile); return; }
      await this.list(route, url); return;
    }
    await this.object(route, url);
  }
  private async object(route: Route, url: URL) {
    const request = route.request(), id = url.pathname.split('/').at(-1)!, file = this.files.get(id);
    if (!file || file.trashed) { await this.reply(route, { error: 'notFound' }, 404); return; }
    if (request.method() === 'DELETE') { await this.remove(route, file); return; }
    if (url.searchParams.get('alt') === 'media') { await route.fulfill({ contentType: 'application/json', headers: { 'Access-Control-Allow-Origin': request.headers().origin ?? '*' },
      status: this.revokedPath && this.path(file).startsWith(this.revokedPath) ? 401 : 200,
      body: this.path(file) === this.corruptPath ? `${file.bytes}bad` : file.bytes ?? '' }); return; }
    await this.reply(route, this.info(file));
  }
  private async remove(route: Route, file: RemoteFile) {
    const path = this.path(file);
    if (this.failDeletePath && path.startsWith(this.failDeletePath)) { await this.reply(route, { error: 'unavailable' }, 503); return; }
    file.trashed = true; this.events.push(file); this.deleted.push(path);
    const callback = this.afterDelete; this.afterDelete = undefined; await callback?.();
    if (this.loseDeleteResponsePath && path.startsWith(this.loseDeleteResponsePath)) { this.loseDeleteResponsePath = ''; await route.abort('failed'); return; }
    await route.fulfill({ status: 204, headers: { 'Access-Control-Allow-Origin': route.request().headers().origin ?? '*' } });
  }
  private info(file: RemoteFile) { return { id: file.id, name: file.name, ...file.description !== undefined ? { description: file.description } : {}, mimeType: file.mimeType, parents: file.parents, ...file.appProperties ? { appProperties: file.appProperties } : {}, trashed: file.trashed ?? false, modifiedTime: '2026-12-20T10:00:00Z' }; }
  path(file: RemoteFile): string {
    let name = file.name, parent = this.files.get(file.parents[0]);
    while (parent && parent.parents[0] !== 'root') { name = `${parent.name}/${name}`; parent = this.files.get(parent.parents[0]); }
    return name;
  }
  private async list(route: Route, url: URL) {
    if (this.repeatPages) { await this.reply(route, { files: [], nextPageToken: 'repeated-page' }); return; }
    const q = url.searchParams.get('q') ?? '', parent = /'([^']+)' in parents/.exec(q)?.[1], name = /name = '([^']+)'/.exec(q)?.[1], mime = /mimeType = '([^']+)'/.exec(q)?.[1];
    const files = [...this.files.values()].filter((file) => !file.trashed && (!parent || file.parents.includes(parent)) && (!name || file.name === name) && (!mime || file.mimeType === mime));
    const offset = Number(url.searchParams.get('pageToken') ?? 0), page = files.slice(offset, offset + this.pageSize);
    await this.reply(route, { files: page.map((file) => this.info(file)), ...offset + this.pageSize < files.length ? { nextPageToken: String(offset + this.pageSize) } : {} });
  }
  private async changes(route: Route, url: URL) {
    if (this.repeatPages) { await this.reply(route, { changes: [], nextPageToken: 'repeated-page' }); return; }
    if (this.invalidCursor) { this.invalidCursor = false; await this.reply(route, { error: 'expired' }, 410); return; }
    if (this.invalidCursor400) {
      this.invalidCursor400 = false;
      await this.reply(route, { error: { message: 'Invalid Value', errors: [{ location: this.invalidCursorLocation, reason: 'invalid' }] } }, 400);
      return;
    }
    const [cursor, offset] = (url.searchParams.get('pageToken') ?? '0:0').split(':').map(Number), events = this.events.slice(cursor), page = events.slice(offset ?? 0, (offset ?? 0) + this.pageSize);
    await this.reply(route, { changes: page.map((file) => ({ fileId: file.id, removed: file.trashed ?? false, file: this.info(file) })),
      ...(offset ?? 0) + this.pageSize < events.length ? { nextPageToken: `${cursor}:${(offset ?? 0) + this.pageSize}` } : { newStartPageToken: String(this.events.length) } });
  }
  private async create(route: Route, file: RemoteFile) {
    if (this.files.has(file.id)) { await this.reply(route, { error: 'duplicate' }, 409); return; }
    this.files.set(file.id, file); this.events.push(file); await this.reply(route, this.info(file));
  }
  private uploadFailure(path: string, text: string) {
    if (this.revokedUploadPath && path.startsWith(this.revokedUploadPath)) return 401;
    if (this.failCheckpoint && path.startsWith('commits/') && JSON.parse(text).commit_type === 'checkpoint') return 503;
    if (this.failPath && path.startsWith(this.failPath)) return 503;
    return null;
  }
  private async upload(route: Route) {
    const body = route.request().postData()!, boundary = /boundary=(.+)/.exec(route.request().headers()['content-type'])![1], parts = body.split(`--${boundary}`);
    const file = JSON.parse(parts[1].split('\r\n\r\n')[1].trim()) as RemoteFile;
    file.bytes = parts[2].slice(parts[2].indexOf('\r\n\r\n') + 4, -2);
    const path = this.path(file);
    const failure = this.uploadFailure(path, file.bytes);
    if (failure) { await this.reply(route, { error: 'unavailable' }, failure); return; }
    if (this.files.has(file.id)) { await this.reply(route, { error: 'duplicate' }, 409); return; }
    this.files.set(file.id, file); this.events.push(file); this.published.push(path);
    if (path.startsWith(this.loseResponsePath) && this.loseResponsePath) { this.loseResponsePath = ''; await route.abort('failed'); return; }
    await this.reply(route, this.info(file));
  }
}
export async function syncCall(page: Page, action: 'create' | 'manual' | 'merge' | 'replace' | 'status' | 'snapshot' | 'conflicts' | 'resolve', args: unknown = null) {
  return page.evaluate(async ({ action, args }) => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {});
    try {
      if (action === 'create') await host.sync.connect('new_dataset', null);
      if (action === 'manual') await host.sync.manual();
      if (action === 'merge' || action === 'replace') { const rows = await host.sync.discover(); await host.sync.connect(action === 'merge' ? 'merge' : 'replace_local', typeof args === 'string' ? args : rows[0].folder_id, (await host.replacementCounts()).revision); }
      if (action === 'resolve') await host.adapter.syncAction(args as Parameters<typeof host.adapter.syncAction>[0]);
      const view = await host.adapter.syncStatus(), snapshot = await host.exportSnapshot();
      return { ok: true, view, snapshot, response: action === 'conflicts' ? await host.adapter.syncAction({ action: 'conflicts' }) : undefined };
    } catch (cause) { return { ok: false, error: String(cause), view: await host.adapter.syncStatus().catch(() => null), snapshot: await host.exportSnapshot() }; }
    finally { await host.close(); }
  }, { action, args });
}
export async function rateRecognition(page: Page, rating: 'good' | 'easy', operation: string) {
  return page.evaluate(async ({ rating, operation }) => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {});
    try { const snapshot = await host.exportSnapshot(), card = snapshot.cards.find((row) => row.kind === 'recognition')!;
      const progress = await host.adapter.reviewProgress(card.id);
      await host.adapter.rateReview({ operation, card_id: card.id, expected_revision: progress!.revision, rating, timezone: 'UTC' });
    } finally { await host.close(); }
  }, { rating, operation });
}
