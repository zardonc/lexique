/** Retain caches named by live documents; unresponsive old pages defer collection. */
export const staticCacheWorker = `
async function documentCache(client) {
  const channel = new MessageChannel();
  return new Promise(resolve => {
    const finish = value => { clearTimeout(timeout); channel.port1.close(); resolve(value); };
    const timeout = setTimeout(() => finish(null), 2000);
    channel.port1.onmessage = event => finish(typeof event.data === 'string' ? event.data : null);
    try { client.postMessage({ type: 'LEXIQUE_DOCUMENT_CACHE' }, [channel.port2]); }
    catch { finish(null); }
  });
}
async function pruneCaches() {
  if (self.registration.installing || self.registration.waiting) return;
  const clients = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
  const names = await Promise.all(clients.map(documentCache));
  if (names.includes(null)) return;
  const retained = new Set([CACHE, ...names]);
  for (const name of await caches.keys()) {
    if (self.registration.installing || self.registration.waiting) return;
    if (name.startsWith('lexique-static-') && !retained.has(name)) await caches.delete(name);
  }
}
self.addEventListener('activate', event => { event.waitUntil(self.clients.claim().then(pruneCaches)); });
self.addEventListener('message', event => {
  if (event.data?.type === 'LEXIQUE_ACTIVATE') {
    self.skipWaiting();
    event.source?.postMessage({ type: 'LEXIQUE_UPDATE_ACCEPTED' });
  }
  if (event.data?.type === 'LEXIQUE_PRUNE_CACHES') event.waitUntil(pruneCaches());
});
`;
