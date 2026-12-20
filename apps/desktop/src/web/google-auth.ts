interface Session { readonly access_token: string; readonly sub: string; readonly email: string; readonly expires_at: number }
let session: Session | undefined;
let renewal: Promise<Session> | undefined;
let generation = 0;
export class ReloginRequired extends Error {}
export class AccountUnavailable extends Error {}

async function renew(): Promise<Session> {
  const requestedGeneration = generation;
  try { return await requestSession(); }
  catch (cause) {
    if (requestedGeneration === generation) session = undefined;
    if (cause instanceof ReloginRequired) throw cause;
    throw new ReloginRequired('Google authorization renewal failed. Sign in again.', { cause });
  }
}
async function requestSession(): Promise<Session> {
  const requestedGeneration = generation;
  const response = await fetch('/api/auth/google_drive/token', { method: 'POST', credentials: 'same-origin', cache: 'no-store',
    headers: { 'x-lexique-csrf': '1' }, redirect: 'error' });
  if (!response.ok) { session = undefined; throw new ReloginRequired(`Sign in to Google Drive again (${response.status}).`); }
  const value = await response.json() as Record<string, unknown>;
  if (requestedGeneration !== generation) throw new ReloginRequired('Authorization was cleared. Sign in again.');
  session = parseSession(value); return session;
}
function parseSession(value: Record<string, unknown>): Session {
  if (typeof value.access_token !== 'string' || !value.access_token || typeof value.sub !== 'string' || !value.sub ||
      typeof value.email !== 'string' || typeof value.expires_in !== 'number' || !Number.isFinite(value.expires_in) || value.expires_in <= 0) {
    session = undefined; throw new ReloginRequired('Google authorization returned an invalid session. Sign in again.');
  }
  return { access_token: value.access_token, sub: value.sub, email: value.email, expires_at: Date.now() + value.expires_in * 1000 };
}
/** Access tokens and in-flight renewals never enter persistent storage. */
export async function googleSession(force = false): Promise<Session> {
  if (!force && session && session.expires_at > Date.now() + 60_000) return session;
  if (!renewal) { const pending = renew().finally(() => { if (renewal === pending) renewal = undefined; }); renewal = pending; }
  return renewal;
}
export function forgetGoogleSession() { generation++; session = undefined; renewal = undefined; }
export async function accountSession() {
  let response: Response;
  try { response = await fetch('/api/auth/google_drive/session', { credentials: 'same-origin', cache: 'no-store', redirect: 'error' }); }
  catch (cause) { throw new AccountUnavailable('Account check is offline. Saved learning remains available; synchronization will retry.', { cause }); }
  if (response.status >= 500 || response.status === 429) throw new AccountUnavailable('Account service is unavailable. Synchronization will retry.');
  if (!response.ok) throw new ReloginRequired(`Sign in to the original account again (${response.status}).`);
  const value = await response.json() as { provider?: unknown; sub?: unknown };
  if (value.provider !== 'google_drive' || typeof value.sub !== 'string' || !value.sub) throw new ReloginRequired('Invalid account session. Sign in again.');
  return value;
}
export async function authorizedFetch(url: string, init: RequestInit, sub: string): Promise<Response> {
  const current = await googleSession();
  if (current.sub !== sub) throw new ReloginRequired('Google account changed. Reconnect this library before syncing.');
  const response = await fetch(url, { ...init, mode: 'cors', credentials: 'omit', cache: 'no-store', redirect: 'error',
    headers: { ...init.headers, Authorization: `Bearer ${current.access_token}` } });
  if (response.status === 401) { forgetGoogleSession(); throw new ReloginRequired('Google authorization was revoked. Sign in again.'); }
  return response;
}
