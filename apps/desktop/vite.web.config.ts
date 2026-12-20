import { defineConfig } from 'vite';
import { fileURLToPath } from 'node:url';
import { cpSync } from 'node:fs';
import { webServiceWorker } from './web-service-worker';

export default defineConfig({
  publicDir: false,
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  server: { host: '127.0.0.1', port: 1430, strictPort: true },
  build: {
    outDir: 'dist-web', target: ['es2022', 'safari15'],
    rollupOptions: { input: 'web.html', treeshake: { moduleSideEffects: false } },
  },
  plugins: [{ name: 'web-runtime-boundary', apply: 'build', enforce: 'post', generateBundle(_options, bundle) {
    const html = bundle['web.html'];
    if (html?.type === 'asset') { delete bundle['web.html']; bundle['index.html'] = { ...html, fileName: 'index.html' }; }
    for (const item of Object.values(bundle)) {
      if (item.type === 'chunk' && Object.keys(item.modules).some((id) => /@tauri-apps|tesseract|src-tauri/.test(id))) {
        this.error('Desktop capability entered the web bundle');
      }
    }
  }, closeBundle() {
    cpSync(new URL('./public/notices', import.meta.url), new URL('./dist-web/notices', import.meta.url), { recursive: true });
  } }, webServiceWorker()],
});
