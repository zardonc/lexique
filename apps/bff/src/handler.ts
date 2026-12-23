import { callback, login, logout, rate, token, currentSession } from './auth.ts';
import type { AuthContext } from './auth.ts';
import { BffError, configure } from './config.ts';
import type { BffEnvironment, BffConfig, Provider } from './config.ts';
import { cookieHeader, createCookies, oauthCookie } from './cookies.ts';
import { createGoogle } from './google.ts';
import type { GoogleDependencies } from './google.ts';
import { createMicrosoft } from './microsoft.ts';
import type { MicrosoftDependencies } from './microsoft.ts';
import { memoryRateLimit } from './rate-limit.ts';
import type { RateLimit } from './rate-limit.ts';
import { checkCsrf, secureResponse } from './security.ts';

export type { BffEnvironment } from './config.ts';
export interface RequestContext { readonly ip?: string }
export interface BffDependencies extends GoogleDependencies, MicrosoftDependencies {
  readonly assets?: (request: Request) => Promise<Response>;
  readonly rateLimit?: RateLimit;
}

interface HandlerContext extends AuthContext {
  readonly assets: (request: Request) => Promise<Response>;
  readonly microsoft: ReturnType<typeof createMicrosoft>;
}

function providers(config: BffConfig): Response {
  return Response.json({ providers: (['google_drive', 'onedrive'] as const).flatMap((provider) => {
    const selected = provider === 'onedrive' ? config.microsoft : config;
    return selected.clientId && selected.clientSecret ? [{ provider,
      client_id_hint: `${selected.clientId.slice(0, 4)}…${selected.clientId.slice(-8)}`,
      login_enabled: !!(selected.allowedSubs.size || selected.allowedEmails.size) }] : [];
  }) });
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

async function authAction(parent: HandlerContext, request: Request, ip: string): Promise<Response> {
  const match = /^\/api\/auth\/(google_drive|onedrive)\/(login|callback|token|logout|session)$/u.exec(new URL(request.url).pathname);
  if (!match) throw new BffError('not_found', 404);
  const provider = match[1] as Provider, action = match[2];
  const context: AuthContext = { ...parent, provider,
    config: provider === 'onedrive' ? { ...parent.config, ...parent.config.microsoft } : parent.config,
    oauth: provider === 'onedrive' ? parent.microsoft : parent.oauth };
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

function errorResponse(error: unknown, api: boolean, request: Request): Response {
  const failure = error instanceof BffError ? error : new BffError('service_unavailable', 503);
  const headers = new Headers();
  if (failure.status === 429) headers.set('retry-after', '60');
  const clear = !['csrf_rejected', 'rate_limited', 'not_found', 'method_not_allowed',
    'provider_unavailable', 'service_unavailable'].includes(failure.message);
  if (api && clear && /^\/api\/auth\/(google_drive|onedrive)\/callback$/u.test(new URL(request.url).pathname)) {
    headers.append('set-cookie', cookieHeader(oauthCookie, '', 0));
  }
  return Response.json({ error: failure.message }, { status: failure.status, headers });
}

export function createBff(env: BffEnvironment, dependencies: BffDependencies = {}) {
  const config = configure(env);
  const context: HandlerContext = { config, cookies: createCookies(env), provider: 'google_drive', oauth: createGoogle(config, dependencies),
    microsoft: createMicrosoft({ ...config, ...config.microsoft }, dependencies),
    limit: dependencies.rateLimit ?? memoryRateLimit(),
    assets: dependencies.assets ?? (async () => new Response(null, { status: 404 })) };
  return async (request: Request, requestContext: RequestContext = {}): Promise<Response> => {
    const api = new URL(request.url).pathname.startsWith('/api/');
    try { return secureResponse(await route(context, request, requestContext.ip ?? 'unknown'), config, api); }
    catch (error) { const sessionRequest = /^\/api\/auth\/(google_drive|onedrive)\/(session|token)$/u.test(new URL(request.url).pathname);
      return secureResponse(errorResponse(error, api && !sessionRequest, request), config, api); }
  };
}
