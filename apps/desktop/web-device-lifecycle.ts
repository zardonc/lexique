/** Browser client identities survive the gap between a navigation and its runtime. */
export const deviceLifecycleWorker = `
const TEMPORARY_SESSION = 'lexique-temporary-session';
let navigations = Promise.resolve();
async function temporarySession(change) {
  if (!(await indexedDB.databases()).some(db => db.name === 'lexique_learning_v1')) return;
  const db = await new Promise((resolve, reject) => {
    const request = indexedDB.open('lexique_learning_v1');
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
  db.onversionchange = () => db.close();
  try {
    if (!db.objectStoreNames.contains('metadata')) return;
    return await new Promise((resolve, reject) => {
      const tx = db.transaction('metadata', change ? 'readwrite' : 'readonly', { durability: 'strict' });
      const store = tx.objectStore('metadata'), request = store.get(TEMPORARY_SESSION);
      let session;
      request.onsuccess = () => { session = request.result; if (session && change) { change(session); store.put(session); } };
      tx.oncomplete = () => resolve(session);
      tx.onabort = () => reject(tx.error || new Error('Temporary session handoff failed'));
      tx.onerror = () => {};
    });
  } finally { db.close(); }
}
self.addEventListener('fetch', event => {
  const previous = event.replacesClientId || event.clientId;
  if (!previous || !event.resultingClientId || !['/', '/index.html', '/web.html'].includes(new URL(event.request.url).pathname)) return;
  navigations = navigations.then(() => temporarySession(session => {
    session.clients = (session.clients || []).map(id => id === previous ? event.resultingClientId : id);
  }));
  event.waitUntil(navigations);
});
self.addEventListener('message', event => {
  if (!['LEXIQUE_SESSION_CLIENT', 'LEXIQUE_SESSION_ACTIVE'].includes(event.data?.type) || !event.ports[0]) return;
  event.waitUntil((async () => {
    try {
      if (event.data.type === 'LEXIQUE_SESSION_CLIENT') { event.ports[0].postMessage({ value: event.source.id }); return; }
      await navigations;
      const session = await temporarySession();
      const clients = session?.value === event.data.sentinel ? session.clients || [] : [];
      const live = await Promise.all(clients.map(id => self.clients.get(id)));
      event.ports[0].postMessage({ value: live.some(client => client !== undefined) });
    } catch (cause) { event.ports[0].postMessage({ error: String(cause) }); }
  })());
});
`;
