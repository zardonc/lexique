import type { CloudProvider } from './sync-types';

const key = 'lexique-pending-logout';
export const logoutMessage = 'Server sign out is pending. Local learning is isolated; retry when online.';
export function pendingLogout(): CloudProvider | null {
  const provider = localStorage.getItem(key);
  if (provider !== null && provider !== 'google_drive' && provider !== 'onedrive') throw new Error('Pending server sign out is invalid.');
  return provider;
}
export function requireSignedIn() {
  if (pendingLogout()) throw new Error(logoutMessage);
}
export function beginLogout(provider: CloudProvider) { localStorage.setItem(key, provider); }
export function completeLogout() { localStorage.removeItem(key); }
