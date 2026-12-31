import { expect, test } from '@playwright/test';
import { nativeFixture, dictionary, record } from './native-fixture';
import conjugations from './fixtures/conjugation.json' with { type: 'json' };
import { defaultConjugationOrder } from '../src/platform/conjugation';

const conjugation = conjugations.sommes;

test('global dictionary lookup preserves catalog order and visible source failures', async ({ page }) => {
  await nativeFixture(page, { dictionary_settings: [{ value: [
    { id: 'builtin-core', title: 'Lexique FR–EN–ZH', content_hash: null, availability: 'available' },
    { id: 'mdx-1', title: 'backup.mdx', content_hash: 'b'.repeat(64), availability: 'available' },
  ] }], dictionary_lookup: [{ error: { code: 'missing', message: 'Core dictionary missing' } }, { value: { ...dictionary, dictionary_id: 'mdx-1', source: { ...dictionary.source, title: 'backup.mdx' } } }] });
  await page.goto('/');
  await page.getByRole('button', { name: '闪卡复习', exact: true }).click();
  await page.locator('.command-bar input').fill('école');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect(page.locator('#dictionary-key')).toHaveValue('école');
  await expect(page.locator('.dictionary [role="tab"][aria-selected="true"]')).toContainText('backup.mdx');
  await expect(page.locator('.dictionary')).toContainText('部分词典读取失败');
  const calls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').map((call) => call.args));
  expect(calls).toEqual([{ key: 'école', dictionary_id: 'builtin-core' }, { key: 'école', dictionary_id: 'mdx-1' }]);
});

test('a newer global query ignores a late dictionary response', async ({ page }) => {
  const fort = { ...dictionary, entries: [{ ...dictionary.entries[0], key: 'fort' }] };
  await nativeFixture(page, { dictionary_lookup: [{ gate: 'old-query', value: dictionary }, { value: fort }] });
  await page.goto('/');
  await page.locator('.command-bar input').fill('école');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length)).toBe(1);
  await page.locator('.command-bar input').fill('fort');
  await page.locator('.command-bar input').press('Enter');
  await expect(page.locator('.dictionary-entry h3')).toHaveText('fort');
  await page.evaluate(() => window.testNative.release('old-query'));
  await expect(page.locator('.dictionary-entry h3')).toHaveText('fort');
});

test('the shared conjugation action queries immediately and preserves errors', async ({ page }) => {
  await nativeFixture(page, { conjugation_lookup: [{ value: conjugation }, { value: conjugation }, { error: { code: 'corrupt', message: 'Conjugation resource corrupt' } }],
    conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: defaultConjugationOrder }] });
  await page.goto('/');
  await page.locator('.command-bar input').fill(conjugation.query);
  await page.getByRole('button', { name: '查询变位', exact: true }).click();
  await expect(page.locator('#conjugation-key')).toHaveValue(conjugation.query);
  await expect(page.locator('.conjugation-choices button')).toHaveCount(conjugation.tables.length);
  await page.locator('.command-bar input').fill('avoir');
  await page.getByRole('button', { name: '查询变位', exact: true }).click();
  await expect(page.locator('.conjugation [role="alert"]')).toContainText('Conjugation resource corrupt');
});

test('global lookup waits for the existing unsaved-note decision', async ({ page }) => {
  await nativeFixture(page, { vocabulary_list: [{ value: [record] }] });
  await page.goto('/');
  await page.getByRole('button', { name: '笔记', exact: true }).click();
  await page.locator('.vocabulary-list button').click();
  await page.getByLabel('独立笔记').fill('未保存的笔记');
  const reads = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length);
  await page.locator('.command-bar input').fill('fort');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '有尚未保存的修改' });
  await expect(dialog).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length)).toBe(reads);
  await dialog.getByRole('button', { name: '继续编辑', exact: true }).click();
  await expect(page.getByLabel('独立笔记')).toHaveValue('未保存的笔记');
});
