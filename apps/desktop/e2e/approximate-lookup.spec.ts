import { expect, test } from '@playwright/test';
import { dictionary, nativeFixture } from './native-fixture';
import { messages } from '../src/content';

const approximate = { ...dictionary, match_kind: 'approximate', approximate_candidates: ['école'] };

test('global prompt describes the displayed approximate result', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [{ value: approximate }] });
  await page.goto('/');
  await page.locator('#dictionary-key').fill('ecole');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect(page.locator('.command-bar')).toContainText('近似结果');
});

test('clicking the active dictionary navigation item keeps the approximate prompt', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [{ value: approximate }] });
  await page.goto('/');
  await page.locator('#dictionary-key').fill('ecole');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('.dictionary-entry h3').first()).toHaveText('école');
  await page.locator('.sidebar [data-page="0"]').click();
  await expect(page.locator('.dictionary-entry h3').first()).toHaveText('école');
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await page.locator('.sidebar [data-page="3"]').click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
});

const peaches = { ...dictionary, match_kind: 'approximate', approximate_candidates: ['péché', 'pêche'],
  entries: [{ ...dictionary.entries[0], key: 'péché', senses: [{ translations: ['罪过'], definitions: [], senses: [] }] }] };
const peach = { ...dictionary, entries: [{ ...dictionary.entries[0], key: 'pêche', senses: [{ translations: ['桃子'], definitions: [], senses: [] }] }] };

test('candidate switch preserves the original query and protects an unsaved note', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [{ value: peaches }, { value: peach }] });
  await page.goto('/');
  await page.locator('#dictionary-key').fill('peche');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect(page.locator('.dictionary-entry h3')).toHaveText('péché');
  await page.getByRole('button', { name: '加入生词本', exact: true }).click();
  await page.getByLabel('独立笔记', { exact: true }).fill('keep my note');
  await page.getByRole('button', { name: 'pêche', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: '继续编辑', exact: true }).click();
  await expect(page.locator('.dictionary-entry h3')).toHaveText('péché');
  await expect(page.getByLabel('独立笔记', { exact: true })).toHaveValue('keep my note');
  await page.getByRole('button', { name: 'pêche', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: '放弃修改', exact: true }).click();
  await expect(page.locator('.dictionary-entry h3')).toHaveText('pêche');
  await expect(page.getByText('桃子', { exact: true })).toBeVisible();
  await expect(page.locator('#dictionary-key')).toHaveValue('peche');
  await expect(page.locator('.command-bar')).toContainText('近似结果');
  await expect(page.getByRole('group', { name: '近似词头', exact: true }).getByRole('button', { name: 'pêche', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('region', { name: '最近查询', exact: true }).getByRole('button')).toHaveText(['pêche', 'péché']);
  const calls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').map((call) => call.args));
  expect(calls).toEqual([{ key: 'peche', dictionary_id: 'builtin' }, { key: 'pêche', dictionary_id: 'builtin', allow_approximate: false }]);
});

for (const [locale, theme, width] of [['zh', 'neo_ink', 1366], ['en', 'e_ink', 360], ['fr', 'gray_eink', 1366]] as const) {
  test(`prompt follows displayed result state in ${locale} and ${theme}`, async ({ page }) => {
    const text = messages[locale];
    await page.setViewportSize({ width, height: 768 });
    await nativeFixture(page, { interface_preferences: [{ value: { locale, theme } }], dictionary_lookup: [
      { value: approximate }, { value: { ...dictionary, dictionary_id: 'builtin-fra-eng' } }, { value: { ...dictionary, dictionary_id: 'builtin-core', entries: [] } },
      { error: { code: 'corrupt', message: 'damaged source' } }, { error: { code: 'corrupt', message: 'damaged source' } },
      { error: { code: 'corrupt', message: 'damaged source' } }, { value: approximate, gate: 'loading' },
      { value: dictionary }, { value: approximate },
    ] });
    await page.goto('/');
    await page.locator('#dictionary-key').fill('ecole');
    await page.getByRole('button', { name: text.dictionary.search, exact: true }).click();
    const prompt = page.locator('.command-bar .approximate-result');
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await page.locator('#dictionary-key').fill('unsubmitted');
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await page.getByRole('tab', { name: 'FreeDict fra-eng 0.4.1', exact: true }).click();
    await expect(prompt).toHaveCount(0);
    await page.getByRole('tab', { name: 'FreeDict fra-zho', exact: true }).click();
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await expect(page.locator('#dictionary-key')).toHaveValue('unsubmitted');
    await page.getByRole('tab', { name: 'Lexique core pilot', exact: true }).click();
    await expect(page.locator('.dictionary')).toContainText(text.dictionary.noMatch);
    await expect(prompt).toHaveCount(0);
    await page.getByRole('tab', { name: 'FreeDict fra-zho', exact: true }).click();
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await page.locator('#dictionary-key').fill('broken');
    await page.locator('#dictionary-key').press('Enter');
    await expect(page.locator('.dictionary [role="alert"]')).toContainText('damaged source');
    await expect(prompt).toHaveCount(0);
    await page.locator('#dictionary-key').fill('ecole');
    await page.locator('#dictionary-key').press('Enter');
    await expect(page.getByRole('button', { name: text.dictionary.cancel, exact: true })).toBeVisible();
    await expect(prompt).toHaveCount(0);
    await page.evaluate(() => window.testNative.release('loading'));
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await page.locator('#dictionary-key').fill('école');
    await page.locator('#dictionary-key').press('Enter');
    await expect(page.locator('.dictionary-entry h3').first()).toHaveText('école');
    await expect(prompt).toHaveCount(0);
    await page.locator('#dictionary-key').fill('ecole');
    await page.locator('#dictionary-key').press('Enter');
    await expect(prompt).toHaveText(text.dictionary.approximate);
    await page.getByRole('button', { name: text.modules[3], exact: true }).click();
    await expect(prompt).toHaveCount(0);
  });
}

test('candidate metadata, playback and collection use the selected standard headword', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [{ value: peaches }, { value: peach }], speech_preview: [{ error: 'voice unavailable' }] });
  await page.goto('/');
  await page.locator('#dictionary-key').fill('peche');
  await page.locator('#dictionary-key').press('Enter');
  await page.getByRole('button', { name: 'pêche', exact: true }).click();
  await expect(page.locator('.dictionary-entry h3')).toHaveText('pêche');
  await page.locator('.lookup-actions .speech-action button').click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preview').map((call) => call.args?.text))).toEqual(['pêche']);
  await page.getByRole('button', { name: '加入生词本', exact: true }).click();
  await expect(page.locator('.vocabulary-editor')).toContainText('pêche');
  const calls = await page.evaluate(() => window.testNative.calls);
  expect(calls.filter((call) => call.command === 'vocabulary_find').map((call) => call.args?.headword)).toContain('pêche');
  expect(calls.filter((call) => call.command === 'frequency_lookup').map((call) => call.args?.keys)).toContainEqual(['pêche']);
  expect(calls.filter((call) => call.command === 'cefr_lookup').map((call) => call.args?.queries)).toContainEqual([{ key: 'pêche', sense: null }]);
});

test('failed candidate read clears the approximate prompt', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [{ value: peaches }, { error: { code: 'corrupt', message: 'candidate is damaged' } }] });
  await page.goto('/');
  await page.locator('#dictionary-key').fill('peche');
  await page.locator('#dictionary-key').press('Enter');
  await page.getByRole('button', { name: 'pêche', exact: true }).click();
  await expect(page.locator('.dictionary [role="alert"]')).toContainText('candidate is damaged');
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
  await expect(page.locator('#dictionary-key')).toHaveValue('peche');
});
