import { test, expect, chromium } from '@playwright/test';
import { grammar, stored, runtimeCall } from './helpers';

test('classified grammar ratings, undo and outbox survive refresh and forced browser close', async ({ baseURL }, info) => {
  const profile = info.outputPath('grammar-profile'), options = { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH, headless: true, timezoneId: 'UTC' };
  const first = await chromium.launchPersistentContext(profile, options);
  let rating: unknown;
  try {
    const page = await first.newPage(); await page.goto(baseURL!); await page.getByLabel('Language', { exact: true }).selectOption('en');
    await page.getByText('Manage categories', { exact: true }).click(); await page.getByLabel('New category name', { exact: true }).fill('Articles');
    await page.getByRole('button', { name: 'Create category', exact: true }).click();
    await grammar(page, 'Articles');
    await page.getByRole('group', { name: 'Record categories', exact: true }).getByLabel('Articles', { exact: true }).check();
    await page.getByRole('button', { name: 'Save note', exact: true }).click();
    await page.getByRole('button', { name: 'Review', exact: true }).click(); await page.getByRole('button', { name: 'Show answer', exact: true }).click();
    await expect(page.locator('.review-answer')).toContainText('le'); await page.getByRole('button', { name: 'Easy', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled();
    await page.reload(); await page.getByRole('button', { name: 'Review', exact: true }).click();
    await page.getByRole('button', { name: 'Undo last rating', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Which article?', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Show answer', exact: true }).click(); await page.getByRole('button', { name: 'Easy', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled();
    rating = await runtimeCall(page, 'undoTarget');
    const browser = first.browser()!, session = await browser.newBrowserCDPSession();
    const disconnected = new Promise<void>((resolve) => browser.once('disconnected', resolve));
    void session.send('Browser.crash').catch(() => {}); await disconnected;
  } finally { await first.close().catch(() => {}); }
  const second = await chromium.launchPersistentContext(profile, options);
  try {
    const page = await second.newPage(); await page.goto(baseURL!);
    expect(await runtimeCall(page, 'undoTarget')).toEqual(rating);
    const rows = await stored(page);
    expect(rows.grammar).toMatchObject([{ title: 'Articles', category_ids: [1], card: { id: 1, question: 'Which article?', answer: 'le' } }]);
    expect(rows.cards).toMatchObject([{ revision: 3, card: { phase: 'review' } }]); expect(rows.ratings).toHaveLength(2);
    expect(rows.ratings).toEqual(expect.arrayContaining([expect.objectContaining({ undone: true }), expect.objectContaining({ undone: false })]));
    expect(rows.sync_outbox.filter((row) => (row as { operation: { op_type: string } }).operation.op_type === 'card.rate')).toHaveLength(2);
    expect(rows.sync_outbox.filter((row) => (row as { operation: { op_type: string } }).operation.op_type === 'card.undo')).toHaveLength(1);
    await page.getByRole('button', { name: 'Review', exact: true }).click(); await page.getByRole('button', { name: 'Undo last rating', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Which article?', exact: true })).toBeVisible();
  } finally { await second.close(); }
});
