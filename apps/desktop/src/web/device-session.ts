import { commitWrites, deleteDatabase, openDatabase, readStores } from './database';
import { readState } from './state';

export const TEMPORARY_SESSION = 'lexique-temporary-session';
const sessions = new WeakMap<IDBDatabase, () => void>();
const sessionLock = (sentinel: string) => `${TEMPORARY_SESSION}:${sentinel}`;

async function ownSession(db: IDBDatabase, sentinel: string) {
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

export async function deviceDatabase(onStatus: (message: string) => void) {
  return navigator.locks.request('lexique-device-lifecycle', async () => {
    let db = await openDatabase(onStatus);
    try {
      const rows = await readStores(db, ['metadata']);
      const cleanup = (rows.get('metadata') as { key: string; cleanup_pending?: boolean }[]).find((row) => row.key === 'state')?.cleanup_pending;
      const temporary = (rows.get('metadata') as { key: string; value: string }[]).find((row) => row.key === TEMPORARY_SESSION)?.value;
      const unused = temporary !== undefined && await navigator.locks.request(sessionLock(temporary), { ifAvailable: true }, (lock) => lock !== null);
      if (cleanup || (temporary !== undefined && unused && !reloadsSession(temporary))) {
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
    await commitWrites(db, state.local.revision, [
      { store: 'metadata', value: { key: TEMPORARY_SESSION, value: sentinel } },
      { store: 'metadata', value: { ...state.local, revision: state.local.revision + 1 } },
    ]);
  } catch (cause) { sessionStorage.removeItem(TEMPORARY_SESSION); throw cause; }
}
