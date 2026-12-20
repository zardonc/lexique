import * as oauth from 'oauth4webapi';
import { admitted, BffError, requireAdmission } from './config.ts';
import type { BffConfig } from './config.ts';
import { clearCookies, constantTimeEqual, cookieHeader, oauthCookie, sessionCookie } from './cookies.ts';
import type { createCookies, OAuthCookie, SessionCookie } from './cookies.ts';
import type { createGoogle } from './google.ts';
import type { RateLimit, RatePolicy } from './rate-limit.ts';

export interface AuthContext {
  readonly config: BffConfig;
  readonly cookies: ReturnType<typeof createCookies>;
  readonly google: ReturnType<typeof createGoogle>;
  readonly limit: RateLimit;
}

function temporaryCookie(value: Record<string, unknown> | undefined): OAuthCookie {
  if (!value || typeof value.provider !== 'string' || typeof value.state !== 'string' ||
      typeof value.code_verifier !== 'string' || typeof value.nonce !== 'string' ||
      typeof value.consent_retry !== 'boolean' || typeof value.exp !== 'number' || value.exp > Date.now() / 1000 + 600) {
    throw new BffError('invalid_oauth_cookie', 403);
  }
  return value as unknown as OAuthCookie;
}

function sessionValue(value: Record<string, unknown> | undefined): SessionCookie {
  if (!value) throw new BffError('login_required', 401);
  const strings = ['provider', 'sub', 'refresh_token', 'kid'].every((name) => typeof value[name] === 'string' && !!value[name]);
  const times = typeof value.iat === 'number' && value.iat <= Date.now() / 1000 && typeof value.exp === 'number';
  const email = value.email === undefined || typeof value.email === 'string';
  if (!strings || !times || !email || value.provider !== 'google_drive' || typeof value.email_verified !== 'boolean') {
    throw new BffError('invalid_cookie', 401);
  }
  return value as unknown as SessionCookie;
}

function redirect(location: string, cookies: readonly string[]): Response {
  const headers = new Headers({ location });
  for (const cookie of cookies) headers.append('set-cookie', cookie);
  return new Response(null, { status: 302, headers });
}

export async function rate(context: AuthContext, key: string, policy: RatePolicy): Promise<void> {
  if (!await context.limit(key, policy)) throw new BffError('rate_limited', 429);
}

export async function login(context: AuthContext, consentRetry = false): Promise<Response> {
  requireAdmission(context.config);
  const temporary: OAuthCookie = { provider: 'google_drive', state: oauth.generateRandomState(),
    code_verifier: oauth.generateRandomCodeVerifier(), nonce: oauth.generateRandomNonce(),
    exp: Math.floor(Date.now() / 1000) + 600, consent_retry: consentRetry };
  return redirect(await context.google.authorize(temporary),
    [cookieHeader(oauthCookie, await context.cookies.seal(oauthCookie, temporary), 600)]);
}

export async function callback(context: AuthContext, request: Request): Promise<Response> {
  requireAdmission(context.config);
  const url = new URL(request.url);
  const temporary = temporaryCookie(await context.cookies.open(request, oauthCookie));
  const states = url.searchParams.getAll('state');
  if (states.length !== 1 || !await constantTimeEqual(states[0], temporary.state) ||
      !await constantTimeEqual(temporary.provider, 'google_drive')) throw new BffError('state_rejected', 403);
  const result = await context.google.exchange(url, temporary);
  if (!admitted(context.config, result.identity)) {
    await context.google.revoke(result.tokens.refresh_token ?? result.tokens.access_token);
    throw new BffError('account_not_allowed', 403);
  }
  return completeLogin(context, { request, temporary, result });
}

interface LoginResult {
  readonly request: Request;
  readonly temporary: OAuthCookie;
  readonly result: Awaited<ReturnType<AuthContext['google']['exchange']>>;
}

async function sealSession(context: AuthContext, session: SessionCookie): Promise<string> {
  try {
    return cookieHeader(sessionCookie, await context.cookies.seal(sessionCookie, session),
      Math.max(0, session.exp - Math.floor(Date.now() / 1000)));
  } catch (error) {
    await context.google.revoke(session.refresh_token);
    throw error;
  }
}

async function completeLogin(context: AuthContext, { request, temporary, result }: LoginResult): Promise<Response> {
  let refresh = result.tokens.refresh_token;
  if (!refresh) {
    const prior = await context.cookies.open(request, sessionCookie).catch(() => undefined);
    if (prior?.provider === 'google_drive' && prior.sub === result.identity.sub) refresh = sessionValue(prior).refresh_token;
  }
  if (!refresh) {
    await context.google.revoke(result.tokens.access_token);
    if (!temporary.consent_retry) return login(context, true);
    throw new BffError('refresh_token_missing', 502);
  }
  const now = Math.floor(Date.now() / 1000);
  const session: SessionCookie = { ...result.identity, provider: 'google_drive', refresh_token: refresh,
    iat: now, exp: now + context.config.sessionTtl, kid: context.cookies.kid };
  return redirect(`${context.config.origin}/`, [cookieHeader(oauthCookie, '', 0),
    await sealSession(context, session)]);
}

async function sessionAdmission(context: AuthContext, session: SessionCookie): Promise<void> {
  try { requireAdmission(context.config); }
  catch (error) { await context.google.revoke(session.refresh_token); throw error; }
  if (!admitted(context.config, session)) {
    await context.google.revoke(session.refresh_token);
    throw new BffError('account_not_allowed', 403);
  }
}

export async function token(context: AuthContext, request: Request, ip: string): Promise<Response> {
  const session = sessionValue(await context.cookies.open(request, sessionCookie));
  await rate(context, `account:google_drive:${session.sub}`, 'token');
  await rate(context, `ip:${ip}`, 'token');
  await sessionAdmission(context, session);
  const result = await context.google.refresh(session.refresh_token);
  if (result.identity && (result.identity.sub !== session.sub || !admitted(context.config, result.identity))) {
    await context.google.revoke(result.tokens.refresh_token ?? session.refresh_token);
    throw new BffError('account_not_allowed', 403);
  }
  const updated: SessionCookie = { ...session, ...result.identity, kid: context.cookies.kid,
    refresh_token: result.tokens.refresh_token ?? session.refresh_token };
  const headers = { 'set-cookie': await sealSession(context, updated) };
  return Response.json({ access_token: result.tokens.access_token, expires_in: result.tokens.expires_in,
    sub: updated.sub, email: updated.email }, { headers });
}

export async function logout(context: AuthContext, request: Request): Promise<Response> {
  const prior = await context.cookies.open(request, sessionCookie).catch(() => undefined);
  if (prior?.provider === 'google_drive' && typeof prior.refresh_token === 'string') await context.google.revoke(prior.refresh_token);
  const headers = new Headers();
  for (const cookie of clearCookies()) headers.append('set-cookie', cookie);
  return new Response(null, { status: 204, headers });
}

export async function currentSession(context: AuthContext, request: Request): Promise<Response> {
  const session = sessionValue(await context.cookies.open(request, sessionCookie));
  await sessionAdmission(context, session);
  return Response.json({ provider: 'google_drive', sub: session.sub, email: session.email });
}
