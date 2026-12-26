import { test, expect } from '@playwright/test';
import { start, runtimeCall, failWrite, stored } from './helpers';

test('grammar notes and question cards keep their identity when titles change or repeat', async ({ page }) => {
  await start(page);
  await page.getByRole('tab', { name: 'Grammar', exact: true }).click();
  await page.getByRole('button', { name: 'New grammar note', exact: true }).click();
  await page.locator('#grammar-title').fill('Articles');
  await page.locator('#grammar-body').fill('Use the definite article.');
  await page.getByRole('button', { name: 'Save note', exact: true }).click();
  await page.getByRole('button', { name: 'Make question-answer card', exact: true }).click();
  await page.locator('#grammar-question').fill('Which article?');
  await page.locator('#grammar-answer').fill('le');
  await page.getByRole('button', { name: 'Save and add to review', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Save question-answer card', exact: true })).toBeDisabled();
  const exchange = (await stored(page)).metadata.find((row) => (row as { key: string }).key === 'grammar-exchange:1');
  await page.locator('#grammar-title').fill('Definite articles');
  await page.getByRole('button', { name: 'Save note', exact: true }).click();
  await page.reload();
  await page.getByRole('tab', { name: 'Grammar', exact: true }).click();
  await page.locator('.vocabulary-list button').filter({ hasText: 'Definite articles' }).click();
  await expect(page.locator('#grammar-question')).toHaveValue('Which article?');
  await expect(page.locator('#grammar-answer')).toHaveValue('le');
  expect((await stored(page)).metadata.find((row) => (row as { key: string }).key === 'grammar-exchange:1')).toEqual(exchange);
  await page.getByRole('button', { name: 'New grammar note', exact: true }).click();
  await page.locator('#grammar-title').fill('Definite articles');
  await page.getByRole('button', { name: 'Save note', exact: true }).click();
  expect(await runtimeCall(page, 'listGrammar', '', 'updated-desc')).toMatchObject({ ok: true, result: [
    { id: 2, title: 'Definite articles', card: null }, { id: 1, title: 'Definite articles', card: { id: 1 } },
  ] });
});

test('failed grammar note save retains both note and independent question drafts', async ({ page }) => {
  await start(page);
  await page.getByRole('button', { name: 'New grammar note', exact: true }).click();
  await page.locator('#grammar-title').fill('Articles'); await page.locator('#grammar-body').fill('original note');
  await page.getByRole('button', { name: 'Save note', exact: true }).click();
  await page.getByRole('button', { name: 'Make question-answer card', exact: true }).click();
  await page.locator('#grammar-question').fill('independent draft'); await page.locator('#grammar-body').fill('edited note');
  await failWrite(page, 'abort', 'grammar');
  await page.getByRole('button', { name: 'Save note', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('aborted');
  await expect(page.locator('#grammar-body')).toHaveValue('edited note');
  await expect(page.locator('#grammar-question')).toHaveValue('independent draft');
  await page.getByRole('button', { name: 'Save note', exact: true }).click();
  await expect(page.locator('#grammar-question')).toHaveValue('independent draft');
  expect(await runtimeCall(page, 'getGrammar', 1)).toMatchObject({ ok: true, result: { body: 'edited note', card: null } });
});
