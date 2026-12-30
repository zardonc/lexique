import * as oauth from 'oauth4webapi';
import { admitted, BffError, requireAdmission } from './config.ts';
import type { BffConfig, Provider } from './config.ts';
import { clearCookies, clearOAuthCookies, clearRefreshCookies, constantTimeEqual, cookieHeader, sessionOAuthCookie, sessionCookie, sessionRefreshCookie } from './cookies.ts';
import type { createCookies, OAuthCookie, SessionCookie, LoginCookie } from './cookies.ts';
import type { createGoogle } from './google.ts';
import type { RateLimit, RatePolicy } from './rate-limit.ts';

export interface AuthContext {
  readonly config: BffConfig;
  readonly cookies: ReturnType<typeof createCookies>;
  readonly oauth: ReturnType<typeof createGoogle>;
  readonly provider: Provider;
  readonly limit: RateLimit;
}

function temporaryCookie(value: Record<string, unknown> | undefined): OAuthCookie {
  if (!value || !['provider', 'session_id', 'state', 'code_verifier', 'nonce'].every((key) => typeof value[key] === 'string' && !!value[key]) ||
      typeof value.consent_retry !== 'boolean' || typeof value.exp !== 'number' || value.exp > Date.now() / 1000 + 600) {
    throw new BffError('invalid_oauth_cookie', 403);
  }
  return value as unknown as OAuthCookie;
}

function sessionValue(value: Record<string, unknown> | undefined, provider: Provider): SessionCookie {
  if (!value) throw new BffError('login_required', 401);
  const strings = ['provider', 'sub', 'refresh_token', 'kid', 'session_id'].every((name) => typeof value[name] === 'string' && !!value[name]);
  const times = typeof value.iat === 'number' && value.iat <= Date.now() / 1000 && typeof value.exp === 'number';
  const email = value.email === undefined || typeof value.email === 'string';
  if (!strings || !times || !email || value.provider !== provider || typeof value.email_verified !== 'boolean') {
    throw new BffError('invalid_cookie', 401);
  }
  return value as unknown as SessionCookie;
}

function loginValue(value: Record<string, unknown> | undefined, provider: Provider): LoginCookie {
  if (!value) throw new BffError('login_required', 401);
  const previous = value.previous_session_id === undefined || typeof value.previous_session_id === 'string' && !!value.previous_session_id;
  if (value.kind !== 'login' || value.provider !== provider || typeof value.session_id !== 'string' || !value.session_id || !previous) throw new BffError('invalid_cookie', 401);
  return value as unknown as LoginCookie;
}

async function requestSession(context: AuthContext, request: Request): Promise<SessionCookie> {
  const anchor = loginValue(await context.cookies.open(request, sessionCookie), context.provider);
  for (const id of [anchor.session_id, anchor.previous_session_id]) {
    if (!id) continue;
    const value = await context.cookies.open(request, sessionRefreshCookie({ session_id: id }));
    if (!value) continue;
    const session = sessionValue(value, context.provider);
    if (session.session_id !== id) throw new BffError('invalid_cookie', 401);
    return session;
  }
  throw new BffError('login_required', 401);
}

function redirect(location: string, cookies: readonly string[]): Response {
  const headers = new Headers({ location });
  for (const cookie of cookies) headers.append('set-cookie', cookie);
  return new Response(null, { status: 302, headers });
}

export async function rate(context: AuthContext, key: string, policy: RatePolicy): Promise<void> {
  if (!await context.limit(key, policy)) throw new BffError('rate_limited', 429);
}

export async function login(context: AuthContext, request: Request, consentRetry = false): Promise<Response> {
  requireAdmission(context.config);
  const prior = await requestSession(context, request).catch(() => undefined);
  const session_id = crypto.randomUUID();
  const temporary: OAuthCookie = { provider: context.provider, state: oauth.generateRandomState(),
    session_id,
    code_verifier: oauth.generateRandomCodeVerifier(), nonce: oauth.generateRandomNonce(),
    exp: Math.floor(Date.now() / 1000) + 600, consent_retry: consentRetry };
  const anchor: LoginCookie = { kind: 'login', provider: context.provider, session_id,
    previous_session_id: prior?.session_id, exp: Math.floor(Date.now() / 1000) + context.config.sessionTtl };
  return redirect(await context.oauth.authorize(temporary), [
    ...clearOAuthCookies(request),
    ...clearRefreshCookies(request, prior ? sessionRefreshCookie(prior) : undefined),
    cookieHeader(sessionCookie, await context.cookies.seal(sessionCookie, anchor), context.config.sessionTtl),
    cookieHeader(sessionOAuthCookie(temporary), await context.cookies.seal(sessionOAuthCookie(temporary), temporary), 600)]);
}

export async function callback(context: AuthContext, request: Request): Promise<Response> {
  requireAdmission(context.config);
  const url = new URL(request.url);
  const anchor = loginValue(await context.cookies.open(request, sessionCookie), context.provider);
  const temporary = temporaryCookie(await context.cookies.open(request, sessionOAuthCookie(anchor)));
  const states = url.searchParams.getAll('state');
  if (states.length !== 1 || !await constantTimeEqual(states[0], temporary.state) ||
      !await constantTimeEqual(temporary.provider, context.provider)) throw new BffError('state_rejected', 403);
  const result = await context.oauth.exchange(url, temporary);
  if (!admitted(context.config, result.identity)) {
    await context.oauth.revoke(result.tokens.refresh_token ?? result.tokens.access_token);
    throw new BffError('account_not_allowed', 403);
  }
  return completeLogin(context, { request, temporary, result });
}

interface LoginResult {
  readonly request: Request;
  readonly temporary: OAuthCookie;
  readonly result: Awaited<ReturnType<AuthContext['oauth']['exchange']>>;
}

async function sealSession(context: AuthContext, session: SessionCookie, name: string): Promise<string> {
  try {
    return cookieHeader(name, await context.cookies.seal(name, session),
      Math.max(0, session.exp - Math.floor(Date.now() / 1000)));
  } catch (error) {
    await context.oauth.revoke(session.refresh_token);
    throw error;
  }
}

async function completeLogin(context: AuthContext, { request, temporary, result }: LoginResult): Promise<Response> {
  let refresh = result.tokens.refresh_token;
  if (!refresh) {
    const prior = await requestSession(context, request).catch(() => undefined);
    if (prior?.sub === result.identity.sub) refresh = prior.refresh_token;
  }
  if (!refresh) {
    await context.oauth.revoke(result.tokens.access_token);
    if (!temporary.consent_retry) return login(context, request, true);
    throw new BffError('refresh_token_missing', 502);
  }
  const now = Math.floor(Date.now() / 1000);
  const session: SessionCookie = { ...result.identity, provider: context.provider, refresh_token: refresh,
    session_id: temporary.session_id, iat: now, exp: now + context.config.sessionTtl, kid: context.cookies.kid };
  return redirect(`${context.config.origin}/`, [await sealSession(context, session, sessionRefreshCookie(session)),
    cookieHeader(sessionOAuthCookie(temporary), '', 0)]);
}

async function sessionAdmission(context: AuthContext, session: SessionCookie): Promise<void> {
  try { requireAdmission(context.config); }
  catch (error) { await context.oauth.revoke(session.refresh_token); throw error; }
  if (!admitted(context.config, session)) {
    await context.oauth.revoke(session.refresh_token);
    throw new BffError('account_not_allowed', 403);
  }
}

export async function token(context: AuthContext, request: Request, ip: string): Promise<Response> {
  const session = await requestSession(context, request);
  await rate(context, `account:${context.provider}:${session.sub}`, 'token');
  await rate(context, `ip:${ip}`, 'token');
  await sessionAdmission(context, session);
  const result = await context.oauth.refresh(session.refresh_token);
  if (result.identity && (result.identity.sub !== session.sub || result.identity.tenant_id !== session.tenant_id || !admitted(context.config, result.identity))) {
    await context.oauth.revoke(result.tokens.refresh_token ?? session.refresh_token);
    throw new BffError('account_not_allowed', 403);
  }
  const updated: SessionCookie = { ...session, ...result.identity, kid: context.cookies.kid,
    refresh_token: result.tokens.refresh_token ?? session.refresh_token };
  const headers = { 'set-cookie': await sealSession(context, updated, sessionRefreshCookie(session)) };
  return Response.json({ access_token: result.tokens.access_token, expires_in: result.tokens.expires_in,
    sub: updated.sub, email: updated.email }, { headers });
}

export async function logout(context: AuthContext, request: Request): Promise<Response> {
  const prior = await requestSession(context, request).catch(() => undefined);
  if (prior?.provider === context.provider && typeof prior.refresh_token === 'string') await context.oauth.revoke(prior.refresh_token);
  const headers = new Headers();
  for (const cookie of clearCookies(request)) headers.append('set-cookie', cookie);
  return new Response(null, { status: 204, headers });
}

export async function currentSession(context: AuthContext, request: Request): Promise<Response> {
  const session = await requestSession(context, request);
  await sessionAdmission(context, session);
  return Response.json({ provider: context.provider, sub: session.sub, email: session.email });
}
