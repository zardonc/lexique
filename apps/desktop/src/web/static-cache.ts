/** Report the version of this document, including after another tab activates an update. */
export function observeStaticCache() {
  const marker = document.querySelector<HTMLMetaElement>('meta[name="lexique-static-cache"]');
  const name = marker ? decodeURIComponent(marker.content) : null;
  const report = (event: MessageEvent) => {
    if (event.data?.type === 'LEXIQUE_DOCUMENT_CACHE') event.ports[0]?.postMessage(name);
  };
  const prune = () => navigator.serviceWorker.controller?.postMessage({ type: 'LEXIQUE_PRUNE_CACHES' });
  navigator.serviceWorker.addEventListener('message', report);
  navigator.serviceWorker.addEventListener('controllerchange', prune);
  window.addEventListener('focus', prune);
  void navigator.serviceWorker.ready.then(prune);
  return () => { navigator.serviceWorker.removeEventListener('message', report); navigator.serviceWorker.removeEventListener('controllerchange', prune); window.removeEventListener('focus', prune); };
}
