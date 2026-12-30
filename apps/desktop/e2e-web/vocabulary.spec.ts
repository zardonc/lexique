import { test, expect } from '@playwright/test';

test('manual vocabulary retains notes, categories and both cards after reopening', async ({ page, context }) => {
  await page.goto('/web.html');
  await page.getByLabel('Language', { exact: true }).selectOption('en');
  await page.getByText('Manage categories', { exact: true }).click();
  await page.getByLabel('New category name', { exact: true }).fill('School');
  await page.getByRole('button', { name: 'Create category', exact: true }).click();
  await expect(page.getByLabel('Category name: School', { exact: true })).toBeVisible();
  await page.getByLabel('Headword', { exact: true }).fill('école');
  await page.getByRole('button', { name: 'Create vocabulary', exact: true }).click();
  await page.locator('#personal-notes').fill('school note');
  await page.locator('#example-fr').fill('Je vais à l’école.');
  await page.getByRole('group', { name: 'Record categories', exact: true }).getByLabel('School', { exact: true }).check();
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: /^Saved$/ }).first()).toBeVisible();
  await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('recognition');
  await expect(page.getByTestId('web-cards')).toContainText('listening');
  await page.close();
  const reopened = await context.newPage();
  await reopened.goto('/web.html');
  await reopened.locator('.vocabulary-list button').filter({ hasText: 'école' }).click();
  await expect(reopened.locator('#personal-notes')).toHaveValue('school note');
  await expect(reopened.locator('#example-fr')).toHaveValue('Je vais à l’école.');
  await expect(reopened.getByRole('group', { name: 'Record categories', exact: true }).getByLabel('School', { exact: true })).toBeChecked();
  await expect(reopened.getByTestId('web-cards')).toContainText('listening');
  await expect(reopened.getByTestId('web-pending')).toContainText('5');
});
