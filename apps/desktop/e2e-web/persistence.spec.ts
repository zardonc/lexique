import { test, expect, chromium } from '@playwright/test';
import { create, save, openWord, stored } from './helpers';

test('confirmed records and dual cards survive a forced browser crash', async ({ baseURL }, info) => {
  const profile = info.outputPath('persistent-profile');
  const options = { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH, headless: true };
  const first = await chromium.launchPersistentContext(profile, options);
  try {
    const page = await first.newPage(); await page.goto(baseURL!); await page.getByLabel('Language', { exact: true }).selectOption('en');
    await create(page, 'école'); await page.locator('#personal-notes').fill('survives crash'); await save(page);
    await page.getByRole('button', { name: 'Add to review', exact: true }).click();
    await expect(page.getByTestId('web-cards')).toContainText('listening');
    await test.step('force browser process termination', async () => {
      const browser = first.browser()!;
      const session = await browser.newBrowserCDPSession();
      const disconnected = new Promise<void>((resolve) => browser.once('disconnected', resolve));
      void session.send('Browser.crash').catch(() => {});
      await disconnected;
    });
  } finally { await first.close().catch(() => {}); }
  const reopened = await chromium.launchPersistentContext(profile, options);
  try {
    const page = await reopened.newPage(); await page.goto(baseURL!); await openWord(page, 'école');
    await expect(page.locator('#personal-notes')).toHaveValue('survives crash');
    await expect(page.getByTestId('web-cards')).toContainText('recognition');
    await expect(page.getByTestId('web-cards')).toContainText('listening');
    const rows = await stored(page);
    expect(rows.cards).toHaveLength(2); expect(rows.sync_identities).toHaveLength(3); expect(rows.sync_outbox).toHaveLength(3);
  } finally { await reopened.close(); }
});
