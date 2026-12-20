import { expect, test } from '@playwright/test';
import { GraphFixture } from './onedrive-fixture';
import { create, save, openWord } from './helpers';

test.skip(process.env.WEB_PRODUCTION !== '1' || process.env.WEB_BFF !== '1', 'Requires emitted production assets served by the BFF');

test('production BFF CSP permits OneDrive bytes and the UI diagnoses application folder isolation', async ({ page, context }) => {
  test.setTimeout(90_000); const graph = new GraphFixture(); await graph.attach(context);
  const response = await page.goto('/');
  const csp = response!.headers()['content-security-policy'];
  for (const host of ['https://graph.microsoft.com', 'https://*.files.1drv.com', 'https://*.1drv.com', 'https://*.sharepoint.com']) expect(csp).toContain(host);
  await expect(page.getByTestId('web-storage')).toBeVisible();
  await page.getByLabel('Language', { exact: true }).selectOption('en');
  await create(page, 'production OneDrive'); await save(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByLabel('Cloud provider', { exact: true }).selectOption('onedrive');
  await expect(page.getByLabel('Desktop Application ID', { exact: true })).toBeVisible();
  await expect(page.getByText('Application ID: 1111…55555555', { exact: true })).toBeVisible();
  await page.getByLabel('Desktop Application ID', { exact: true }).fill('99999999-2222-3333-4444-888888888888');
  await expect(page.getByRole('alert')).toContainText('OneDrive isolates each application folder');
  await page.getByLabel('Desktop Application ID', { exact: true }).fill('11111111-2222-3333-4444-555555555555');
  await expect(page.getByRole('alert')).toHaveCount(0);
  await page.getByRole('button', { name: 'Create new dataset', exact: true }).click();
  await expect(page.getByTestId('web-sync-status')).toContainText('Synced');
  expect(graph.published.some((path) => path.startsWith('commits/'))).toBe(true);
  const downloads = graph.requests.filter((row) => row.url.startsWith('https://download.files.1drv.com/'));
  const uploads = graph.requests.filter((row) => row.method === 'PUT');
  expect(downloads.length).toBeGreaterThan(0); expect(uploads.length).toBeGreaterThan(0);
  for (const row of [...downloads, ...uploads]) expect(row.authorization).toBeUndefined();
  await page.getByRole('button', { name: 'Disconnect and keep learning', exact: true }).click();
  await page.getByLabel('Cloud provider', { exact: true }).selectOption('google_drive');
  await expect(page.getByLabel('Cloud provider', { exact: true })).toHaveValue('google_drive');
  await page.getByRole('button', { name: 'Notes', exact: true }).click(); await openWord(page, 'production OneDrive');
  await expect(page.locator('#personal-notes')).toBeVisible();
});
