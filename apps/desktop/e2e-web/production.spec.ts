import { test, expect } from '@playwright/test';
import { create, save } from './helpers';

test('static production artifact rates and persists undo with its emitted WASM', async ({ page, baseURL }) => {
  test.skip(process.env.WEB_PRODUCTION !== '1', 'Run against the built Web artifact');
  const errors: string[] = [], wasm: number[] = [];
  page.on('pageerror', (error) => errors.push(error.message)); page.on('response', (response) => { if (response.url().endsWith('.wasm')) wasm.push(response.status()); });
  await page.goto(baseURL!); await page.getByLabel('Language', { exact: true }).selectOption('en');
  await create(page, 'école'); await save(page); await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('recognition'); await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click(); await page.getByRole('button', { name: 'Easy', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled(); await page.reload();
  await page.getByRole('button', { name: 'Review', exact: true }).click(); await page.getByRole('button', { name: 'Undo last rating', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'école', exact: true })).toBeVisible();
  expect(errors).toEqual([]); expect(wasm).toEqual([200, 200]);
});
