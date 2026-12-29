import { BffError } from './config.ts';
import type { BffEnvironment, Identity } from './config.ts';

export const oauthCookie = '__Host-lexique_oauth';
export const sessionOAuthCookie = (session: Pick<OAuthCookie, 'session_id'>) => `${oauthCookie}-${session.session_id}`;
export const sessionCookie = '__Host-lexique_session';
export const refreshCookie = '__Host-lexique_refresh';
export const sessionRefreshCookie = (session: Pick<SessionCookie, 'session_id'>) => `${refreshCookie}-${session.session_id}`;
const encoder = new TextEncoder();

export interface OAuthCookie {
  readonly provider: string;
  readonly session_id: string;
  readonly state: string;
  readonly code_verifier: string;
  readonly nonce: string;
  readonly exp: number;
  readonly consent_retry: boolean;
}

export interface LoginCookie {
  readonly kind: 'login';
  readonly provider: string;
  readonly session_id: string;
  readonly previous_session_id?: string;
  readonly exp: number;
}

export interface SessionCookie extends Identity {
  readonly session_id: string;
  readonly provider: string;
  readonly refresh_token: string;
  readonly iat: number;
  readonly exp: number;
  readonly kid: string;
}

export function encode(value: Uint8Array): string {
  return btoa(String.fromCharCode(...value)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/u, '');
}

function decode(value: string): Uint8Array<ArrayBuffer> {
  if (!/^[\w-]+$/u.test(value)) throw new Error('invalid_encoding');
  const bytes = Uint8Array.from(atob(value.replaceAll('-', '+').replaceAll('_', '/')), (char) => char.charCodeAt(0));
  if (encode(bytes) !== value) throw new Error('invalid_encoding');
  return bytes;
}

function keyRing(env: BffEnvironment): ReadonlyMap<string, Uint8Array<ArrayBuffer>> {
  const current = env.COOKIE_SEALING_KID ?? 'current';
  const previous: unknown = JSON.parse(env.PREVIOUS_COOKIE_SEALING_KEYS ?? '{}');
  if (!previous || Array.isArray(previous) || typeof previous !== 'object') throw new BffError('invalid_sealing_keys', 503);
  const entries = Object.entries(previous);
  if (entries.length > 8 || entries.some(([kid]) => kid === current)) throw new BffError('invalid_sealing_keys', 503);
  return new Map([...entries, [current, env.COOKIE_SEALING_KEY]].map(([kid, value]) => {
    if (!/^[\w-]{1,32}$/u.test(kid) || typeof value !== 'string') throw new BffError('invalid_sealing_keys', 503);
    const bytes = decode(value);
    if (bytes.length !== 32) throw new BffError('invalid_sealing_keys', 503);
    return [kid, bytes];
  }));
}

async function derive(master: Uint8Array<ArrayBuffer>, name: string): Promise<CryptoKey> {
  const key = await crypto.subtle.importKey('raw', master, 'HKDF', false, ['deriveKey']);
  return crypto.subtle.deriveKey({ name: 'HKDF', hash: 'SHA-256', salt: encoder.encode('lexique-bff-v1'),
    info: encoder.encode(name) }, key, { name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
}

function cookieValue(request: Request, name: string): string | undefined {
  const values = (request.headers.get('cookie') ?? '').split(';').map((part) => part.trim())
    .filter((part) => part.startsWith(`${name}=`));
  if (values.length > 1) throw new BffError('invalid_cookie', 401);
  return values[0]?.slice(name.length + 1);
}

export function cookieHeader(name: string, value: string, maxAge: number): string {
  return `${name}=${value}; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=${maxAge}`;
}

export function clearRefreshCookies(request?: Request, retained?: string): readonly string[] {
  const names = (request?.headers.get('cookie') ?? '').split(';').map((part) => part.trim().split('=')[0])
    .filter((name) => /^__Host-lexique_refresh-[\w-]+$/u.test(name));
  return [...new Set([refreshCookie, ...names])].filter((name) => name !== retained).map((name) => cookieHeader(name, '', 0));
}

export function clearCookies(request?: Request): readonly string[] {
  return [...clearOAuthCookies(request), cookieHeader(sessionCookie, '', 0), ...clearRefreshCookies(request)];
}

export function clearOAuthCookies(request?: Request): readonly string[] {
  const names = (request?.headers.get('cookie') ?? '').split(';').map((part) => part.trim().split('=')[0])
    .filter((name) => /^__Host-lexique_oauth-[\w-]+$/u.test(name));
  return [...new Set([oauthCookie, ...names])].map((name) => cookieHeader(name, '', 0));
}

export function createCookies(env: BffEnvironment) {
  let keys: ReadonlyMap<string, Uint8Array<ArrayBuffer>>;
  try { keys = keyRing(env); }
  catch { throw new BffError('invalid_sealing_keys', 503); }
  const kid = env.COOKIE_SEALING_KID ?? 'current';
  const derived = new Map<string, Promise<CryptoKey>>();
  function key(id: string, name: string): Promise<CryptoKey> {
    const master = keys.get(id);
    if (!master) throw new Error('unknown_key');
    const purpose = name.startsWith(`${refreshCookie}-`) ? refreshCookie : name.startsWith(`${oauthCookie}-`) ? oauthCookie : name;
    const tag = `${id}|${purpose}`;
    if (!derived.has(tag)) derived.set(tag, derive(master, purpose));
    return derived.get(tag)!;
  }
  async function seal(name: string, value: OAuthCookie | SessionCookie | LoginCookie): Promise<string> {
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const data = encoder.encode(JSON.stringify({ ...value, kid }));
    const encrypted = await crypto.subtle.encrypt({ name: 'AES-GCM', iv,
      additionalData: encoder.encode(`${name}|v1|${kid}`) }, await key(kid, name), data);
    const result = `v1.${kid}.${encode(iv)}.${encode(new Uint8Array(encrypted))}`;
    if (result.length > 3800) throw new BffError('session_cookie_too_large', 502);
    return result;
  }
  async function open(request: Request, name: string): Promise<Record<string, unknown> | undefined> {
    try {
      const value = cookieValue(request, name);
      if (!value) return undefined;
      const [version, id, iv, data, extra] = value.split('.');
      if (value.length > 3800 || version !== 'v1' || extra || decode(iv).length !== 12) throw new Error('invalid_cookie');
      const plain = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: decode(iv),
        additionalData: encoder.encode(`${name}|v1|${id}`) }, await key(id, name), decode(data));
      const payload = JSON.parse(new TextDecoder().decode(plain));
      if (payload.kid !== id || !Number.isSafeInteger(payload.exp) || payload.exp <= Date.now() / 1000) throw new Error('expired_cookie');
      return payload;
    } catch { throw new BffError('invalid_cookie', 401); }
  }
  return { seal, open, kid };
}

export async function constantTimeEqual(left: string, right: string): Promise<boolean> {
  const digests = await Promise.all([left, right].map((value) => crypto.subtle.digest('SHA-256', encoder.encode(value))));
  const a = new Uint8Array(digests[0]);
  const b = new Uint8Array(digests[1]);
  let difference = 0;
  for (let i = 0; i < a.length; i++) difference |= a[i] ^ b[i];
  return difference === 0;
}
