export const DATABASE_NAME = 'lexique_learning_v1';
export const DATABASE_VERSION = 1;
export const STORES = ['metadata', 'vocabulary', 'grammar', 'categories', 'memberships', 'cards', 'ratings',
  'retained_usage', 'sync_state', 'sync_identities', 'sync_tombstones', 'sync_outbox', 'sync_batches',
  'sync_applied_ops', 'sync_remote_frontiers', 'sync_conflicts', 'sync_settings_clock', 'sync_upload_sessions'] as const;
export type StoreName = typeof STORES[number];
export interface Write { readonly store: StoreName; readonly value?: unknown; readonly remove?: IDBValidKey }
export class StalePreparation extends Error {}

export function openDatabase(onStatus: (message: string) => void): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE_NAME, DATABASE_VERSION);
    request.onupgradeneeded = () => {
      for (const name of STORES) {
        if (request.result.objectStoreNames.contains(name)) continue;
        const keyPath = ['vocabulary', 'grammar', 'categories', 'cards'].includes(name) ? 'id' : name === 'sync_outbox' ? 'op_id' : 'key';
        const store = request.result.createObjectStore(name, { keyPath });
        if (name === 'vocabulary') store.createIndex('headword', 'headword', { unique: true });
      }
    };
    request.onblocked = () => onStatus('Database upgrade blocked. Close other Lexique tabs, then reload.');
    request.onerror = () => reject(request.error ?? new Error('IndexedDB is unavailable'));
    request.onsuccess = () => {
      const db = request.result;
      onStatus('');
      db.onversionchange = () => { db.close(); onStatus('Database changed. Reload this tab before saving.'); };
      resolve(db);
    };
  });
}

export function readStores(db: IDBDatabase, names: readonly StoreName[]): Promise<ReadonlyMap<StoreName, readonly unknown[]>> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction([...names], 'readonly'), rows = new Map<StoreName, readonly unknown[]>();
    tx.oncomplete = () => resolve(rows);
    tx.onabort = () => reject(tx.error ?? new Error('IndexedDB read aborted'));
    tx.onerror = () => { /* The abort event retains the transaction error. */ };
    for (const name of names) {
      const request = tx.objectStore(name).getAll();
      request.onsuccess = () => rows.set(name, request.result);
    }
  });
}

/** All preparation precedes this transaction; only completion confirms a write. */
export function commitWrites(db: IDBDatabase, revision: number, writes: readonly Write[]): Promise<void> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction([...STORES], 'readwrite', { durability: 'strict' });
    let failure: unknown;
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(failure ?? tx.error ?? new Error('IndexedDB transaction aborted'));
    tx.onerror = (event) => { failure ??= (event.target as IDBRequest).error; };
    const check = tx.objectStore('metadata').get('state');
    check.onsuccess = () => {
      try {
        if ((check.result?.revision ?? 0) !== revision) throw new StalePreparation('Learning data changed during preparation');
        for (const write of writes) {
          const store = tx.objectStore(write.store);
          if (write.remove !== undefined) store.delete(write.remove); else store.put(write.value);
        }
      } catch (cause) { failure = cause; tx.abort(); }
    };
  });
}
