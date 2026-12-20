import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './e2e-web', timeout: 30_000, workers: 1,
  reporter: [['list']], outputDir: '../../target/issue-280/playwright',
  use: { baseURL: 'http://127.0.0.1:1430/web.html', trace: 'retain-on-failure', screenshot: 'only-on-failure',
    launchOptions: { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } },
  webServer: { command: 'pnpm exec vite --config vite.web.config.ts --mode web', url: 'http://127.0.0.1:1430/web.html',
    reuseExistingServer: false, timeout: 60_000 },
});
