import { expect, test } from '@playwright/test';
import { dictionary, nativeFixture } from './native-fixture';
import { messages } from '../src/content';
import { readFileSync } from 'node:fs';

const bundled = { ...dictionary, dictionary_id: 'mdx-1', match_kind: 'approximate', approximate_candidates: ['être'],
  source: { ...dictionary.source, title: 'user-dictionary.mdx' },
  entries: [{ ordinal: 1, key: 'être', pronunciations: [], grammar: [], senses: [], html: '<p>to be</p>' }] };

test('translation MDX quick lookup preserves the original approximate query and source on full navigation', async ({ page }) => {
  await nativeFixture(page, { dictionary_settings: [{ value: [
    { id: 'builtin-core', title: 'Lexique FR–EN–ZH', content_hash: null, availability: 'available' },
    { id: 'mdx-1', title: 'user-dictionary.mdx', content_hash: 'a'.repeat(64), availability: 'available' },
  ] }], dictionary_lookup: [{ value: bundled }] });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await page.getByLabel('原文', { exact: true }).fill('ETRE');
  await page.getByRole('button', { name: '查询输入', exact: true }).click();
  await expect(page.locator('.translation-lookup-card')).toContainText('近似结果');
  await page.getByRole('link', { name: '完整词条 ↗', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.getByRole('tab', { name: 'user-dictionary.mdx', exact: true })).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('#dictionary-key')).toHaveValue('ETRE');
  await expect(page.locator('.dictionary').frameLocator('iframe[title="user-dictionary.mdx"]').getByText('to be', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length)).toBe(1);
});

const catalog = [
  { id: 'mdx-1', title: 'accented.mdx', content_hash: null, availability: 'available' },
  { id: 'mdx-2', title: 'exact.mdx', content_hash: null, availability: 'available' },
  { id: 'mdx-3', title: 'damaged dictionary', content_hash: null, availability: 'available' },
  { id: 'builtin-core', title: 'Lexique FR–EN–ZH', content_hash: null, availability: 'available' },
];
const peaches = { ...bundled, dictionary_id: 'mdx-1', source: { ...bundled.source, title: 'accented.mdx' },
  approximate_candidates: ['péché', 'pêche'], entries: [{ ...bundled.entries[0], key: 'péché', html: '<p>sin</p>' }] };
const peach = { ...peaches, match_kind: 'exact', approximate_candidates: [], entries: [{ ...peaches.entries[0], key: 'pêche', html: '<p>peach</p>' }] };

for (const [locale, theme, width] of [['zh', 'neo_ink', 1366], ['en', 'e_ink', 360], ['fr', 'gray_eink', 1366]] as const) {
  test(`MDX tab caches restore candidates and exact, empty and error states in ${locale}`, async ({ page }) => {
    const text = messages[locale].dictionary;
    await page.setViewportSize({ width, height: 768 });
    await nativeFixture(page, { interface_preferences: [{ value: { locale, theme } }], dictionary_settings: [{ value: catalog }], dictionary_lookup: [
      { value: peaches }, { value: peach },
      { value: { ...peach, dictionary_id: 'mdx-2' } },
      { value: { ...dictionary, dictionary_id: 'builtin-core', entries: [] } },
      { error: { code: 'corrupt', message: 'damaged MDX' } },
    ] });
    await page.goto('/');
    await page.locator('#dictionary-key').fill('peche');
    await page.locator('#dictionary-key').press('Enter');
    const prompt = page.locator('.command-bar .approximate-result');
    await expect(prompt).toHaveText(text.approximate);
    await page.locator('.dictionary-candidates').getByRole('button', { name: 'pêche', exact: true }).click();
    await expect(page.locator('.dictionary-entry h3')).toHaveText('pêche');
    for (const title of ['exact.mdx', 'Lexique FR–EN–ZH', 'damaged dictionary']) {
      await page.getByRole('tab', { name: title, exact: true }).click();
      await expect(prompt).toHaveCount(0);
      await expect(page.locator('.dictionary-candidates')).toHaveCount(0);
      if (title === 'Lexique FR–EN–ZH') await expect(page.locator('.dictionary')).toContainText(text.noMatch);
      if (title === 'damaged dictionary') await expect(page.locator('.dictionary [role="alert"]')).toContainText('damaged MDX');
      await page.getByRole('tab', { name: 'accented.mdx', exact: true }).click();
      await expect(prompt).toHaveText(text.approximate);
      await expect(page.locator('.dictionary-candidates').getByRole('button', { name: 'pêche', exact: true })).toHaveAttribute('aria-pressed', 'true');
      await expect(page.locator('#dictionary-key')).toHaveValue('peche');
    }
    await page.getByRole('tab', { name: 'damaged dictionary', exact: true }).click();
    await expect(page.locator('.dictionary [role="alert"]')).toContainText('damaged MDX');
    const calls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup'));
    expect(calls.map((call) => call.args?.dictionary_id)).toEqual(['mdx-1', 'mdx-1', 'mdx-2', 'builtin-core', 'mdx-3']);
    expect(calls[1].args?.allow_approximate).toBe(false);
  });
}

test('recognized OCR selection keeps the approximate MDX result when opening the dictionary', async ({ page }) => {
  const school = { ...bundled, approximate_candidates: ['École'], entries: [{ ...bundled.entries[0], key: 'École', html: '<p>school</p>' }] };
  await nativeFixture(page, { dictionary_settings: [{ value: [
    { id: 'builtin-core', title: 'Lexique FR–EN–ZH', content_hash: null, availability: 'available' },
    { id: 'mdx-1', title: 'user-dictionary.mdx', content_hash: 'a'.repeat(64), availability: 'available' },
  ] }], dictionary_lookup: [{ value: school }] });
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const image = { width: 948, height: 159, data_url: `data:image/png;base64,${readFileSync(new URL('./fixtures/ocr-french.png', import.meta.url)).toString('base64')}` };
  await page.evaluate((image) => window.testNative.emit('selection-input', { kind: 'image', request: 7, image, recognize: true }), image);
  const field = page.getByLabel('原文', { exact: true });
  await expect(field).toHaveValue(/L'école d'aujourd'hui/);
  await field.focus();
  await field.press('Control+Home');
  await field.press('ArrowRight');
  await field.press('ArrowRight');
  for (let i = 0; i < 5; i++) await field.press('Shift+ArrowRight');
  await page.getByRole('button', { name: '查询输入', exact: true }).click();
  await expect(page.locator('.translation-lookup-card')).toContainText('近似结果');
  await page.getByRole('link', { name: '完整词条 ↗', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('#dictionary-key')).toHaveValue('école');
  await expect(page.locator('.dictionary .dictionary-entry h3')).toHaveText('École');
  await expect(page.getByRole('tab', { name: 'user-dictionary.mdx', exact: true })).toHaveAttribute('aria-selected', 'true');
});

test('captured text reuses interactive MDX lookup and restores approximate state after a tab visit', async ({ page }) => {
  await nativeFixture(page, { dictionary_settings: [{ value: [
    { id: 'builtin-core', title: 'Lexique FR–EN–ZH', content_hash: null, availability: 'available' },
    { id: 'mdx-1', title: 'user-dictionary.mdx', content_hash: 'a'.repeat(64), availability: 'available' },
  ] }], dictionary_lookup: [{ value: bundled }, { value: { ...dictionary, dictionary_id: 'builtin-core', entries: [] } }] });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: '词典', exact: true })).toBeVisible();
  await page.evaluate(() => {
    window.testNative.emit('selection-input', { kind: 'pending', request: 1 });
    window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'ETRE' });
  });
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('ETRE');
  await page.getByRole('button', { name: '查询输入', exact: true }).click();
  await expect(page.locator('.translation-lookup-card')).toContainText('近似结果');
  await page.getByRole('link', { name: '完整词条 ↗', exact: true }).click();
  await page.getByRole('tab', { name: 'Lexique FR–EN–ZH', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
  await expect(page.locator('.dictionary')).toContainText('未找到');
  await page.getByRole('tab', { name: 'user-dictionary.mdx', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('#dictionary-key')).toHaveValue('ETRE');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length)).toBe(2);
});
