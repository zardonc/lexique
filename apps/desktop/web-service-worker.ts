import type { Plugin } from 'vite';
import { deviceLifecycleWorker } from './web-device-lifecycle';
import { staticCacheWorker } from './web-static-cache';

/** The generated allowlist is the whole cache boundary; requests never add entries. */
export function webServiceWorker(): Plugin {
  return { name: 'web-static-service-worker', enforce: 'post', configureServer(server) {
    server.middlewares.use('/sw.js', (_request, response) => {
      response.setHeader('Content-Type', 'text/javascript');
      response.end(deviceLifecycleWorker + `self.addEventListener('install', event => event.waitUntil(self.skipWaiting()));
self.addEventListener('activate', event => event.waitUntil(self.clients.claim()));`);
    });
  }, generateBundle(_options, bundle) {
    this.emitFile({ type: 'asset', fileName: 'icon.svg', source: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 192 192"><rect width="192" height="192" rx="36" fill="#f4f1ea"/><path d="M60 44h20v92h60v20H60z" fill="#303632"/></svg>' });
    this.emitFile({ type: 'asset', fileName: 'manifest.webmanifest', source: JSON.stringify({ name: 'Lexique', short_name: 'Lexique',
      start_url: '/', scope: '/', display: 'standalone', background_color: '#f4f1ea', theme_color: '#f4f1ea',
      icons: [{ src: '/icon.svg', sizes: 'any', type: 'image/svg+xml', purpose: 'any' }] }) });
    const assets = Object.keys(bundle).filter((name) => /\.(?:html|js|css|wasm|woff2?|ttf|otf)$/.test(name)).map((name) => `/${name}`).sort();
    const html = bundle['index.html'];
    const version = assets.join('|') + (html?.type === 'asset' ? String(html.source) : '');
    if (html?.type === 'asset') html.source = String(html.source).replace('</head>', `<meta name="lexique-static-cache" content="${encodeURIComponent('lexique-static-' + version)}" /></head>`);
    this.emitFile({ type: 'asset', fileName: 'sw.js', source: `
${deviceLifecycleWorker}
const ASSETS = ${JSON.stringify(assets)};
const CACHE = 'lexique-static-' + ${JSON.stringify(version)};
self.addEventListener('install', event => {
  event.waitUntil(caches.open(CACHE).then(cache => cache.addAll(ASSETS.map(url => new Request(url, { cache: 'reload' })))));
});
${staticCacheWorker}
self.addEventListener('fetch', event => {
  const url = new URL(event.request.url);
  if (event.request.method !== 'GET' || url.origin !== self.location.origin || url.search) return;
  const path = url.pathname === '/' ? '/index.html' : url.pathname;
  if (!ASSETS.includes(path) && !/\\.(?:js|css|wasm|woff2?|ttf|otf)$/.test(path)) return;
  event.respondWith((async () => {
    const current = await (await caches.open(CACHE)).match(path);
    if (current) return current;
    for (const name of await caches.keys()) {
      if (!name.startsWith('lexique-static-')) continue;
      const retained = await (await caches.open(name)).match(path);
      if (retained) return retained;
    }
    return fetch(event.request);
  })());
});
` });
  } };
}
