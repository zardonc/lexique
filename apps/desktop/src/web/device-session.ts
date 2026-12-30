import { commitWrites, deleteDatabase, openDatabase, readStores } from './database';
import { readState } from './state';
import { deviceClient } from './device-client';

export const TEMPORARY_SESSION = 'lexique-temporary-session';
const sessions = new WeakMap<IDBDatabase, () => void>();
const sessionLock = (sentinel: string) => `${TEMPORARY_SESSION}:${sentinel}`;

async function ownSession(db: IDBDatabase, sentinel: string) {
  const client = await deviceClient<string>('LEXIQUE_SESSION_CLIENT');
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction('metadata', 'readwrite', { durability: 'strict' }), store = tx.objectStore('metadata');
    const request = store.get(TEMPORARY_SESSION);
    request.onsuccess = () => { const row = request.result as { readonly key: string; readonly value: string; readonly clients?: readonly string[] };
      store.put({ ...row, clients: [...new Set([...(row.clients ?? []), client])] }); };
    tx.oncomplete = () => resolve(); tx.onabort = () => reject(tx.error ?? new Error('Temporary device client registration failed'));
    tx.onerror = () => {};
  });
  let release = () => {};
  await new Promise<void>((resolve, reject) => {
    void navigator.locks.request(sessionLock(sentinel), { mode: 'shared' }, () => new Promise<void>((done) => {
      release = done; resolve();
    })).catch(reject);
  });
  sessions.set(db, release);
  sessionStorage.setItem(TEMPORARY_SESSION, sentinel);
}

export function closeDeviceDatabase(db: IDBDatabase) {
  db.close(); sessions.get(db)?.(); sessions.delete(db);
}

function reloadsSession(sentinel: string | undefined) {
  return (performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined)?.type === 'reload'
    && sentinel === sessionStorage.getItem(TEMPORARY_SESSION);
}

async function endedSession(sentinel: string | undefined) {
  if (sentinel === undefined || reloadsSession(sentinel)) return false;
  const unused = await navigator.locks.request(sessionLock(sentinel), { ifAvailable: true }, (lock) => lock !== null);
  return unused && !await deviceClient<boolean>('LEXIQUE_SESSION_ACTIVE', sentinel);
}

export async function deviceDatabase(onStatus: (message: string) => void) {
  return navigator.locks.request('lexique-device-lifecycle', async () => {
    let db = await openDatabase(onStatus);
    try {
      const rows = await readStores(db, ['metadata']);
      const cleanup = (rows.get('metadata') as { key: string; cleanup_pending?: boolean }[]).find((row) => row.key === 'state')?.cleanup_pending;
      const temporary = (rows.get('metadata') as { key: string; value: string }[]).find((row) => row.key === TEMPORARY_SESSION)?.value;
      if (cleanup || await endedSession(temporary)) {
        closeDeviceDatabase(db); await deleteDatabase(onStatus); db = await openDatabase(onStatus);
        sessionStorage.removeItem(TEMPORARY_SESSION);
      } else if (temporary !== undefined) await ownSession(db, temporary);
      else sessionStorage.removeItem(TEMPORARY_SESSION);
      return db;
    } catch (cause) { closeDeviceDatabase(db); throw cause; }
  });
}
export async function markTemporary(db: IDBDatabase) {
  const sentinel = crypto.randomUUID();
  sessionStorage.setItem(TEMPORARY_SESSION, sentinel);
  try {
    const state = await readState(db);
    const client = await deviceClient<string>('LEXIQUE_SESSION_CLIENT');
    await commitWrites(db, state.local.revision, [
      { store: 'metadata', value: { key: TEMPORARY_SESSION, value: sentinel, clients: [client] } },
      { store: 'metadata', value: { ...state.local, revision: state.local.revision + 1 } },
    ]);
  } catch (cause) { sessionStorage.removeItem(TEMPORARY_SESSION); throw cause; }
}
