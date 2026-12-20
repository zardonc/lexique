import { defineConfig } from '@playwright/test';
const production = process.env.WEB_PRODUCTION === '1';
const port = process.env.WEB_PORT ?? '1430';

export default defineConfig({
  testDir: './e2e-web', timeout: 30_000, workers: 1,
  reporter: [['list']], outputDir: '../../target/issue-280/playwright',
  use: { baseURL: `http://127.0.0.1:${port}/${production ? 'index.html' : 'web.html'}`, timezoneId: 'UTC', trace: 'retain-on-failure', screenshot: 'only-on-failure',
    launchOptions: { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } },
  webServer: { command: production ? process.env.WEB_BFF === '1' ? 'node e2e-web/pwa-server.mjs' : `pnpm exec vite preview --config vite.web.config.ts --host 127.0.0.1 --port ${port} --strictPort`
    : `pnpm exec vite --config vite.web.config.ts --mode web --port ${port} --strictPort`, url: `http://127.0.0.1:${port}/${production ? 'index.html' : 'web.html'}`,
    reuseExistingServer: false, timeout: 60_000 },
});
