import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { dictionary, nativeFixture } from './native-fixture';
import { messages } from '../src/content';
import { conjugationMessages } from '../src/conjugation-content';
import simple from './fixtures/conjugation.json' with { type: 'json' };
import etre from './fixtures/conjugation-etre.json' with { type: 'json' };
import avoir from './fixtures/conjugation-avoir.json' with { type: 'json' };
import order from './fixtures/conjugation-order.json' with { type: 'json' };

async function searchConjugation(page: Page, key: string, label: string) {
  await page.locator('.command-bar input').fill(key);
  await page.getByRole('button', { name: label, exact: true }).click();
}

test('conjugation fallback shows the global prompt and highlights the original infinitive', async ({ page }) => {
  await nativeFixture(page, {
    conjugation_lookup: [{ value: { query: 'etre', match_kind: 'approximate', tables: [etre] } }],
    conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: order }],
  });
  await page.goto('/');
  await page.locator('#dictionary-key').fill('etre');
  await page.getByRole('button', { name: '查询变位', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('.conjugation-table h3')).toHaveText('être');
  await expect(page.locator('[data-tense=W] .conjugation-cell[data-matched=true]')).toContainText('近似匹配');
  await expect(page.locator('.conjugation-match')).not.toContainText(['完全匹配']);
});

for (const [locale, theme, width] of [['zh', 'neo_ink', 1366], ['en', 'e_ink', 360], ['fr', 'gray_eink', 1366]] as const) {
  test(`conjugation prompt follows displayed results in ${locale} and ${theme}`, async ({ page }) => {
    const text = messages[locale], conjugation = conjugationMessages[locale];
    const result = (query: string, match_kind: 'exact' | 'approximate') => ({ query, match_kind, tables: [etre] });
    await page.setViewportSize({ width, height: 768 });
    await nativeFixture(page, {
      interface_preferences: [{ value: { locale, theme } }],
      conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: order }],
      conjugation_lookup: [
        { value: result('Être', 'approximate') }, { value: result('ETRE', 'approximate'), gate: 'pending' },
        { value: result('être', 'exact') }, { value: result('etre', 'approximate') },
        { value: { query: 'absent', match_kind: 'exact', tables: [] } }, { value: result('etre', 'approximate') },
        { error: { code: 'corrupt', message: 'damaged conjugation' } }, { value: result('etre', 'approximate') },
      ],
    });
    await page.goto('/');
    await page.getByRole('button', { name: text.modules[1], exact: true }).click();
    const prompt = page.locator('.command-bar .approximate-result');
    const search = (key: string) => searchConjugation(page, key, conjugation.search);
    await search('Être');
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await page.locator('.command-bar input').fill('unsubmitted');
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await expect(page.locator('.conjugation-table h3')).toHaveText('être');
    await page.getByRole('button', { name: text.modules[2], exact: true }).click();
    await expect(prompt).toHaveCount(0);
    await page.getByRole('button', { name: text.modules[1], exact: true }).click();
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await search('ETRE');
    await expect(page.locator('.conjugation').getByRole('status')).toHaveText(conjugation.loading);
    await expect(prompt).toHaveCount(0);
    await page.evaluate(() => window.testNative.release('pending'));
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await search('être');
    await expect(page.locator('.conjugation-match')).toHaveText([`✓ ${conjugation.exact}`]);
    await expect(prompt).toHaveCount(0);
    await search('etre'); await expect(prompt).toHaveText(text.dictionary.approximate);
    await search('absent');
    await expect(page.locator('.conjugation').getByRole('status')).toHaveText(conjugation.noMatch);
    await expect(prompt).toHaveCount(0);
    await search('etre'); await expect(prompt).toHaveText(text.dictionary.approximate);
    await search('broken');
    await expect(page.locator('.conjugation').getByRole('alert')).toContainText(conjugation.corrupt);
    await expect(prompt).toHaveCount(0);
    await search('etre'); await expect(prompt).toHaveText(text.dictionary.approximate);
    await page.getByRole('button', { name: text.modules[0], exact: true }).click();
    await expect(prompt).toHaveCount(0);
    await expect(page.locator('.app')).toHaveAttribute('data-theme', theme);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
  });
}

test('approximate candidates count every matching cell and retain their highlights when switching verbs', async ({ page }) => {
  await nativeFixture(page, {
    conjugation_lookup: [{ value: { ...simple.sommes, query: 'SOMMES', match_kind: 'approximate' } }],
    conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: order }],
  });
  await page.goto('/'); await page.locator('#dictionary-key').fill('SOMMES');
  await page.getByRole('button', { name: '查询变位', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  const choices = page.locator('.conjugation-choices');
  await expect(choices.getByRole('button', { name: /^être/ })).toContainText('个近似匹配单元格: 1');
  await expect(choices.getByRole('button', { name: /^sommer/ })).toContainText('个近似匹配单元格: 3');
  await choices.getByRole('button', { name: /^sommer/ }).click();
  await expect(page.locator('.conjugation-cell[data-matched=true]')).toHaveCount(3);
  await expect(page.locator('.conjugation-match')).toHaveText(['✓ 近似匹配', '✓ 近似匹配', '✓ 近似匹配']);
  await choices.getByRole('button', { name: /^être/ }).click();
  await expect(page.locator('.conjugation-cell[data-matched=true]')).toHaveCount(1);
  await expect(page.locator('.conjugation-match')).toHaveText(['✓ 近似匹配']);
  await expect(page.locator('#conjugation-key')).toHaveValue('SOMMES');
});

test('unaccented inflection suggests the exact dictionary lemma and preserves fallback when opening conjugation', async ({ page }) => {
  const verb = { ...dictionary, entries: [{ ...dictionary.entries[0], key: 'être', grammar: ['v'] }] };
  const fallback = { query: 'etait', match_kind: 'approximate', tables: [etre] };
  await nativeFixture(page, {
    dictionary_lookup: [{ value: { ...dictionary, entries: [] } }, { value: verb }],
    conjugation_lookup: [{ value: fallback }],
    conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: order }],
  });
  await page.goto('/'); await page.locator('#dictionary-key').fill('etait');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await page.getByRole('button', { name: '查询原形：être', exact: true }).click();
  await expect(page.locator('.dictionary-entry h3')).toHaveText('être');
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
  await page.getByRole('button', { name: '变位↗: être', exact: true }).click();
  await expect(page.locator('.conjugation-table h3')).toHaveText('être');
  await expect(page.locator('#conjugation-key')).toHaveValue('etait');
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('[data-tense=I] .conjugation-cell[data-matched=true]')).toHaveCount(1);
});

for (const key of ['etre', 'Être']) test(`dictionary conjugation link rejects ${key} as a different lemma`, async ({ page }) => {
  await nativeFixture(page, {
    dictionary_lookup: [{ value: { ...dictionary, entries: [{ ...dictionary.entries[0], key, grammar: ['v'] }] } }],
    conjugation_lookup: [{ value: { query: key, match_kind: 'approximate', tables: [etre] } }],
  });
  await page.goto('/'); await page.locator('#dictionary-key').fill(key);
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect(page.locator('.lookup-aside')).toContainText('此词典动词没有已验证的变位关联。');
  await expect(page.getByRole('button', { name: `变位↗: ${key}`, exact: true })).toHaveCount(0);
});

test('straight apostrophe and Unicode whitespace remain exact expression matches', async ({ page }) => {
  const query = "  j'ai\u00a0  ";
  await nativeFixture(page, {
    conjugation_lookup: [{ value: { query, match_kind: 'exact', tables: [avoir] } }],
    conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: order }],
  });
  await page.goto('/'); await searchConjugation(page, query, '查询变位');
  await expect(page.locator('[data-tense=P] .conjugation-cell[data-matched=true]')).toContainText('完全匹配');
  await expect(page.locator('[data-tense=P] .conjugation-expression[data-matched=true]')).toHaveText(['j’ai']);
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
});

test('browser preview keeps the conjugation prompt hidden', async ({ page }) => {
  await page.goto('/'); await page.locator('#dictionary-key').fill('etre');
  await page.getByRole('button', { name: '查询变位', exact: true }).click();
  await expect(page.locator('.conjugation').getByRole('status')).toContainText('浏览器预览无法读取内置变位数据');
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
});
