import { commitWrites, deleteDatabase, openDatabase, readStores } from './database';
import { readState } from './state';

export const TEMPORARY_SESSION = 'lexique-temporary-session';
export async function deviceDatabase(onStatus: (message: string) => void) {
  let db = await openDatabase(onStatus);
  const rows = await readStores(db, ['metadata']);
  const cleanup = (rows.get('metadata') as { key: string; cleanup_pending?: boolean }[]).find((row) => row.key === 'state')?.cleanup_pending;
  const temporary = (rows.get('metadata') as { key: string; value: unknown }[]).find((row) => row.key === TEMPORARY_SESSION)?.value;
  if (temporary === undefined) sessionStorage.removeItem(TEMPORARY_SESSION);
  if (cleanup || (temporary !== undefined && temporary !== sessionStorage.getItem(TEMPORARY_SESSION))) {
    db.close(); await deleteDatabase(onStatus); db = await openDatabase(onStatus);
    sessionStorage.removeItem(TEMPORARY_SESSION);
  }
  return db;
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
