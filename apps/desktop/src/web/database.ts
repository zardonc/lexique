export const DATABASE_NAME = 'lexique_learning_v1';
export const DATABASE_VERSION = 1;
export const STORES = ['metadata', 'vocabulary', 'grammar', 'categories', 'memberships', 'cards', 'ratings',
  'retained_usage', 'sync_state', 'sync_identities', 'sync_tombstones', 'sync_outbox', 'sync_batches',
  'sync_applied_ops', 'sync_remote_frontiers', 'sync_conflicts', 'sync_settings_clock', 'sync_upload_sessions'] as const;
export type StoreName = typeof STORES[number];
export interface Write { readonly store: StoreName; readonly value?: unknown; readonly remove?: IDBValidKey; readonly clear?: boolean }
export class StalePreparation extends Error {}
export class CardRevisionConflict extends Error {}

export function deleteDatabase(onStatus: (message: string) => void): Promise<void> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.deleteDatabase(DATABASE_NAME);
    request.onblocked = () => {
      const message = 'Device cleanup blocked. Close other Lexique tabs, then reload. Learning data is isolated until cleanup finishes.';
      onStatus(message); reject(new Error(message));
    };
    request.onerror = () => reject(request.error ?? new Error('Device cleanup failed'));
    request.onsuccess = () => resolve();
  });
}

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
      db.onversionchange = (event) => { db.close(); onStatus(event.newVersion === null
        ? 'Database changed. Device data cleared. Learning data is isolated. Reload this tab before saving.'
        : 'Database changed. Reload this tab before saving.'); };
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

export function countRecords(db: IDBDatabase, name: StoreName): Promise<number> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(name, 'readonly'), request = tx.objectStore(name).count();
    tx.oncomplete = () => resolve(request.result);
    tx.onabort = () => reject(tx.error ?? new Error('IndexedDB count aborted'));
    tx.onerror = () => { /* The abort event retains the transaction error. */ };
  });
}

/** All preparation precedes this transaction; only completion confirms a write. */
export function commitWrites(db: IDBDatabase, expected: number | { readonly revision: number; readonly card: { readonly id: number; readonly revision: number } }, writes: readonly Write[]): Promise<void> {
  const revision = typeof expected === 'number' ? expected : expected.revision, card = typeof expected === 'number' ? undefined : expected.card;
  return new Promise((resolve, reject) => {
    const tx = db.transaction([...STORES], 'readwrite', { durability: 'strict' });
    let failure: unknown;
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(failure ?? tx.error ?? new Error('IndexedDB transaction aborted'));
    tx.onerror = (event) => { failure ??= (event.target as IDBRequest).error; };
    const check = tx.objectStore('metadata').get('state');
    check.onsuccess = () => {
      try {
        if (check.result?.cleanup_pending) throw new Error('Device cleanup is in progress. Close other tabs and reload.');
        if ((check.result?.revision ?? 0) !== revision) throw new StalePreparation('Learning data changed during preparation');
        const apply = () => {
          for (const write of writes) {
            const store = tx.objectStore(write.store);
            if (write.clear) store.clear(); else if (write.remove !== undefined) store.delete(write.remove); else store.put(write.value);
          }
        };
        if (!card) apply();
        else {
          const current = tx.objectStore('cards').get(card.id);
          current.onsuccess = () => {
            if (!current.result || current.result.revision !== card.revision) {
              failure = new CardRevisionConflict('Review card changed before commit'); tx.abort();
            } else { try { apply(); } catch (cause) { failure = cause; tx.abort(); } }
          };
        }
      } catch (cause) { failure = cause; tx.abort(); }
    };
  });
}
