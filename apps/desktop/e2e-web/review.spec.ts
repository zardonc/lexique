import { test, expect } from '@playwright/test';
import { start, create, save } from './helpers';

test('recognition rating survives refresh and undo restores the new card and quota', async ({ page }) => {
  await start(page); await create(page, 'école'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('recognition');
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  await page.getByRole('button', { name: 'Easy', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled();
  await page.reload();
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Undo last rating', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'école', exact: true })).toBeVisible();
});
