import { callback, login, logout, rate, token, currentSession } from './auth.ts';
import type { AuthContext } from './auth.ts';
import { BffError, configure } from './config.ts';
import type { BffEnvironment, BffConfig } from './config.ts';
import { clearCookies, createCookies } from './cookies.ts';
import { createGoogle } from './google.ts';
import type { GoogleDependencies } from './google.ts';
import { memoryRateLimit } from './rate-limit.ts';
import type { RateLimit } from './rate-limit.ts';
import { checkCsrf, secureResponse } from './security.ts';

export type { BffEnvironment } from './config.ts';
export interface RequestContext { readonly ip?: string }
export interface BffDependencies extends GoogleDependencies {
  readonly assets?: (request: Request) => Promise<Response>;
  readonly rateLimit?: RateLimit;
}

interface HandlerContext extends AuthContext {
  readonly assets: (request: Request) => Promise<Response>;
}

function providers(config: BffConfig): Response {
  const available = !!(config.clientId && config.clientSecret);
  return Response.json({ providers: available ? [{ provider: 'google_drive',
    client_id_hint: `${config.clientId.slice(0, 4)}…${config.clientId.slice(-8)}`,
    login_enabled: !!(config.allowedSubs.size || config.allowedEmails.size) }] : [] });
}

async function staticResponse(context: HandlerContext, request: Request): Promise<Response> {
  if (request.method !== 'GET' && request.method !== 'HEAD') throw new BffError('method_not_allowed', 405);
  const response = await context.assets(request);
  if (['/', '/index.html', '/sw.js'].includes(new URL(request.url).pathname) && response.ok) {
    const headers = new Headers(response.headers); headers.set('cache-control', 'no-cache');
    return new Response(response.body, { status: response.status, headers });
  }
  if (new URL(request.url).pathname.endsWith('.wasm') && response.ok) {
    const headers = new Headers(response.headers);
    headers.set('content-type', 'application/wasm');
    return new Response(response.body, { status: response.status, headers });
  }
  return response;
}

async function authAction(context: AuthContext, request: Request, ip: string): Promise<Response> {
  const match = /^\/api\/auth\/google_drive\/(login|callback|token|logout|session)$/u.exec(new URL(request.url).pathname);
  if (!match) throw new BffError('not_found', 404);
  const action = match[1];
  const method = ['login', 'callback', 'session'].includes(action) ? 'GET' : 'POST';
  if (request.method !== method) throw new BffError('method_not_allowed', 405);
  if (action === 'logout') return logout(context, request);
  if (action === 'token') return token(context, request, ip);
  if (action === 'session') return currentSession(context, request);
  await rate(context, `ip:${ip}`, 'authorization');
  return action === 'login' ? login(context) : callback(context, request);
}

async function route(context: HandlerContext, request: Request, ip: string): Promise<Response> {
  const url = new URL(request.url);
  if (!url.pathname.startsWith('/api/')) return staticResponse(context, request);
  if (request.method === 'POST') checkCsrf(request, context.config.origin);
  if (url.pathname === '/api/auth/providers' && request.method === 'GET') return providers(context.config);
  return authAction(context, request, ip);
}

function errorResponse(error: unknown, api: boolean): Response {
  const failure = error instanceof BffError ? error : new BffError('service_unavailable', 503);
  const headers = new Headers();
  if (failure.status === 429) headers.set('retry-after', '60');
  const clear = !['csrf_rejected', 'rate_limited', 'not_found', 'method_not_allowed',
    'provider_unavailable', 'service_unavailable'].includes(failure.message);
  if (api && clear) for (const cookie of clearCookies()) headers.append('set-cookie', cookie);
  return Response.json({ error: failure.message }, { status: failure.status, headers });
}

export function createBff(env: BffEnvironment, dependencies: BffDependencies = {}) {
  const config = configure(env);
  const context: HandlerContext = { config, cookies: createCookies(env), google: createGoogle(config, dependencies),
    limit: dependencies.rateLimit ?? memoryRateLimit(),
    assets: dependencies.assets ?? (async () => new Response(null, { status: 404 })) };
  return async (request: Request, requestContext: RequestContext = {}): Promise<Response> => {
    const api = new URL(request.url).pathname.startsWith('/api/');
    try { return secureResponse(await route(context, request, requestContext.ip ?? 'unknown'), config, api); }
    catch (error) { const sessionRead = new URL(request.url).pathname === '/api/auth/google_drive/session';
      return secureResponse(errorResponse(error, api && !sessionRead), config, api); }
  };
}
