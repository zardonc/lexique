import { defineConfig } from 'vite';
import { fileURLToPath } from 'node:url';

const DEV_PORT = 1420;

export default defineConfig({
  clearScreen: false,
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  optimizeDeps: { include: ['tesseract.js'] },
  server: { host: '127.0.0.1', port: DEV_PORT, strictPort: true },
  build: { target: ['es2022', 'safari15'] },
});
