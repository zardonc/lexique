import type { CloudProvider } from './sync-types';
import { requireSignedIn } from './logout';
interface Session { readonly access_token: string; readonly sub: string; readonly email: string; readonly expires_at: number }
const sessions = new Map<CloudProvider, Session>(), renewals = new Map<CloudProvider, Promise<Session>>();
let generation = 0;
export class ReloginRequired extends Error {}
export class AccountUnavailable extends Error {}
export const authorizationGeneration = () => generation;

async function requestSession(provider: CloudProvider): Promise<Session> {
  const requestedGeneration = generation;
  return navigator.locks.request(`lexique-cloud-token:${provider}`, async () => {
    requireSignedIn();
    if (requestedGeneration !== generation) throw new ReloginRequired('Authorization was cleared. Sign in again.');
    const response = await fetch(`/api/auth/${provider}/token`, { method: 'POST', credentials: 'same-origin', cache: 'no-store',
      headers: { 'x-lexique-csrf': '1' }, redirect: 'error' });
    if (!response.ok) throw new ReloginRequired(`Sign in to ${provider === 'onedrive' ? 'OneDrive' : 'Google Drive'} again (${response.status}).`);
    const value = await response.json() as Record<string, unknown>;
    requireSignedIn();
    if (requestedGeneration !== generation) throw new ReloginRequired('Authorization was cleared. Sign in again.');
    const session = parseSession(value); sessions.set(provider, session); return session;
  });
}
function parseSession(value: Record<string, unknown>): Session {
  if (typeof value.access_token !== 'string' || !value.access_token || typeof value.sub !== 'string' || !value.sub ||
      value.email !== undefined && typeof value.email !== 'string' || !Number.isSafeInteger(value.expires_in) || Number(value.expires_in) <= 0) {
    throw new ReloginRequired('Authorization returned an invalid session. Sign in again.');
  }
  return { access_token: value.access_token, sub: value.sub, email: typeof value.email === 'string' ? value.email : '', expires_at: Date.now() + Number(value.expires_in) * 1000 };
}
/** Access tokens and in-flight renewals never enter persistent storage. */
export async function cloudSession(provider: CloudProvider, force = false): Promise<Session> {
  requireSignedIn();
  const current = sessions.get(provider); if (!force && current && current.expires_at > Date.now() + 60_000) return current;
  if (!renewals.has(provider)) {
    const started = generation;
    const pending = requestSession(provider).catch((cause) => {
      if (started === generation) sessions.delete(provider);
      if (cause instanceof ReloginRequired) throw cause;
      throw new ReloginRequired('Authorization renewal failed. Sign in again.', { cause });
    }).finally(() => { if (renewals.get(provider) === pending) renewals.delete(provider); });
    renewals.set(provider, pending);
  }
  return renewals.get(provider)!;
}
export function forgetCloudSession() { generation++; sessions.clear(); renewals.clear(); }
export async function accountSession(provider: CloudProvider) {
  requireSignedIn();
  let response: Response;
  try { response = await fetch(`/api/auth/${provider}/session`, { credentials: 'same-origin', cache: 'no-store', redirect: 'error' }); }
  catch (cause) { throw new AccountUnavailable('Account check is offline. Saved learning remains available; synchronization will retry.', { cause }); }
  if (response.status >= 500 || response.status === 429) throw new AccountUnavailable('Account service is unavailable. Synchronization will retry.');
  if (!response.ok) throw new ReloginRequired(`Sign in to the original account again (${response.status}).`);
  const value = await response.json() as { provider?: unknown; sub?: unknown };
  requireSignedIn();
  if (value.provider !== provider || typeof value.sub !== 'string' || !value.sub) throw new ReloginRequired('Invalid account session. Sign in again.');
  return value;
}
export async function authorizedFetch(url: string, init: RequestInit, identity: string | { readonly sub: string; readonly provider: CloudProvider }): Promise<Response> {
  const { sub, provider } = typeof identity === 'string' ? { sub: identity, provider: 'google_drive' as const } : identity;
  const current = await cloudSession(provider);
  if (current.sub !== sub) throw new ReloginRequired('Cloud account changed. Reconnect this library before syncing.');
  const response = await fetch(url, { ...init, mode: 'cors', credentials: 'omit', cache: 'no-store', redirect: 'error',
    headers: { ...init.headers, Authorization: `Bearer ${current.access_token}` } });
  if (response.status === 401) { forgetCloudSession(); throw new ReloginRequired('Cloud authorization was revoked. Sign in again.'); }
  return response;
}
