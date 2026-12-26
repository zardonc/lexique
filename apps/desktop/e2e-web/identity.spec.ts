import { test, expect } from '@playwright/test';
import { start, create, save, openWord, stored } from './helpers';

test('search ignores accents while NFC identity preserves distinct accented words', async ({ page }) => {
  await start(page); await create(page, 'côte'); await save(page); await create(page, 'cote'); await save(page);
  await page.getByRole('searchbox').fill('cote'); await expect(page.locator('.vocabulary-list li')).toHaveCount(2);
  await create(page, 'co\u0302te'); await page.locator('#personal-notes').fill('preserve duplicate draft');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Already in notebook', { exact: false })).toBeVisible();
  await expect(page.locator('#personal-notes')).toHaveValue('preserve duplicate draft');
  const rows = await stored(page); expect(rows.vocabulary).toHaveLength(2); expect(rows.sync_outbox).toHaveLength(2);
});

test('interface language and all three themes persist without desktop capability entry points', async ({ page }) => {
  await start(page); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  for (const theme of ['e_ink', 'gray_eink', 'neo_ink']) {
    await page.getByLabel('Theme', { exact: true }).selectOption(theme); await expect(page.locator('.app')).toHaveAttribute('data-theme', theme);
  }
  await page.getByLabel('Language', { exact: true }).selectOption('fr'); await expect(page.getByRole('button', { name: 'Paramètres', exact: true })).toBeVisible();
  await page.reload(); await expect(page.getByLabel('Language', { exact: true })).toHaveValue('fr');
  await expect(page.getByRole('button', { name: /Dictionary|Conjugation|OCR|AI/ })).toHaveCount(0);
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'neo_ink');
});

test('two enrollments retain exactly the same card identities', async ({ page }) => {
  await start(page); await create(page, 'école'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click(); await expect(page.getByTestId('web-cards')).toContainText('listening');
  const first = await stored(page); await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await page.reload(); await openWord(page, 'école'); const second = await stored(page);
  expect(second.cards).toEqual(first.cards); expect(second.sync_outbox).toEqual(first.sync_outbox);
});
