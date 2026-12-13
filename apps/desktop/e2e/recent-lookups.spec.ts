import { expect, test } from '@playwright/test';
import { collect, dictionary, nativeFixture } from './native-fixture';

for (const change of ['query', 'candidate', 'navigation'] as const) {
  test(`displayed headwords survive ${change} while an earlier history operation is pending`, async ({ page }) => {
    const first = { ...dictionary, match_kind: 'approximate', approximate_candidates: ['péché', 'pêche'],
      entries: [{ ...dictionary.entries[0], key: 'péché' }] };
    const second = { ...dictionary, entries: [{ ...dictionary.entries[0], key: 'pêche' }] };
    await nativeFixture(page, { dictionary_recent_lookups: [{ value: [], gate: 'history-read' }, { value: ['pêche', 'péché'] }],
      dictionary_lookup: [{ value: first }, { value: second }] });
    await page.goto('/');
    await expect.poll(() => page.evaluate(() => window.testNative.calls.filter(
      (call) => call.command === 'dictionary_recent_lookups').length)).toBe(1);
    await page.locator('#dictionary-key').fill('peche');
    await page.locator('#dictionary-key').press('Enter');
    await expect(page.locator('.dictionary-entry h3')).toHaveText('péché');
    if (change === 'candidate') {
      await page.getByRole('group', { name: '近似词头', exact: true }).getByRole('button', { name: 'pêche', exact: true }).click();
    } else if (change === 'query') {
      await page.locator('#dictionary-key').fill('pêche');
      await page.locator('#dictionary-key').press('Enter');
    } else {
      await page.locator('.sidebar [data-page="1"]').click();
      await expect(page.locator('.recent-lookups')).toHaveCount(0);
    }
    if (change !== 'navigation') await expect(page.locator('.dictionary-entry h3')).toHaveText('pêche');
    await page.evaluate(() => window.testNative.release('history-read'));
    await expect.poll(() => page.evaluate(() => window.testNative.calls.filter(
      (call) => call.command === 'dictionary_recent_lookups' && call.args?.headword).map((call) => call.args?.headword)))
      .toEqual(change === 'navigation' ? ['péché'] : ['péché', 'pêche']);
    if (change !== 'navigation') await expect(page.getByRole('region', { name: '最近查询', exact: true }).getByRole('button'))
      .toHaveText(['pêche', 'péché']);
  });
}

test('lookup sidebar shows an empty history before the first search', async ({ page }) => {
  await nativeFixture(page, { dictionary_recent_lookups: [{ value: [] }] });
  await page.goto('/');
  const history = page.getByRole('region', { name: '最近查询', exact: true });
  await expect(history).toBeVisible();
  await expect(history).toContainText('还没有最近查询记录。');
  await expect(history.getByRole('button')).toHaveCount(0);
});

test('successful displayed headwords move to front and history stays below collection status', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [{ value: dictionary }] });
  await page.goto('/');
  await page.getByLabel('法语词或词组').fill('ecole');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  const history = page.getByRole('region', { name: '最近查询', exact: true });
  await expect(history.getByRole('button', { name: 'école', exact: true })).toBeVisible();
  await expect(history.getByRole('button', { name: 'ecole', exact: true })).toHaveCount(0);
  await history.getByRole('button', { name: 'école', exact: true }).click();
  await expect(page.getByLabel('法语词或词组')).toHaveValue('école');
  await expect(history.getByRole('button')).toHaveCount(1);
});

test('history clicks wait for the unsaved draft decision', async ({ page }) => {
  await nativeFixture(page, { dictionary_recent_lookups: [{ value: ['être', 'école'] }] });
  await collect(page);
  await page.getByLabel('独立笔记', { exact: true }).fill('keep my draft');
  await page.getByRole('region', { name: '最近查询', exact: true }).getByRole('button', { name: 'être', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '有尚未保存的修改' });
  await expect(dialog).toBeVisible();
  await expect(page.getByLabel('法语词或词组')).toHaveValue('école');
  await dialog.getByRole('button', { name: '继续编辑', exact: true }).click();
  await expect(page.getByLabel('独立笔记', { exact: true })).toHaveValue('keep my draft');
  await page.getByRole('region', { name: '最近查询', exact: true }).getByRole('button', { name: 'être', exact: true }).click();
  await dialog.getByRole('button', { name: '放弃修改', exact: true }).click();
  await expect(page.getByLabel('法语词或词组')).toHaveValue('être');
});

test('empty, failed and cancelled dictionary queries leave history unchanged', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [
    { value: { ...dictionary, entries: [] } }, { error: { code: 'query_failed', message: 'read failed' } },
    { error: { code: 'query_failed', message: 'read failed' } }, { error: { code: 'query_failed', message: 'read failed' } },
    { value: dictionary, gate: 'cancelled-lookup' },
  ] });
  await page.goto('/');
  const search = page.getByLabel('法语词或词组');
  await search.fill('absent'); await search.press('Enter');
  await expect(page.locator('.dictionary')).toContainText('未找到完全匹配');
  await search.fill('failed'); await search.press('Enter');
  await expect(page.locator('.dictionary').getByRole('alert')).toContainText('词典查询失败');
  await search.fill('cancelled'); await search.press('Enter');
  await page.getByRole('button', { name: '取消查询', exact: true }).click();
  await page.evaluate(() => window.testNative.release('cancelled-lookup'));
  await expect(page.getByRole('region', { name: '最近查询', exact: true }).getByRole('button')).toHaveCount(0);
  expect(await page.evaluate(() => window.testNative.calls.some((call) => call.command === 'dictionary_recent_lookups' && call.args?.headword))).toBe(false);
});

test('history write failures stay visible while the displayed dictionary remains usable', async ({ page }) => {
  await nativeFixture(page, { dictionary_recent_lookups: [{ value: [] }, { error: 'Invalid saved recent lookups' }] });
  await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école');
  await page.getByLabel('法语词或词组').press('Enter');
  await expect(page.locator('.dictionary-entry')).toHaveCount(2);
  await expect(page.getByRole('region', { name: '最近查询', exact: true }).getByRole('alert')).toContainText('Invalid saved recent lookups');
});

test('browser preview history uses session memory and stays outside other pages', async ({ page }) => {
  await page.goto('/');
  await page.evaluate(async () => {
    const modulePath = '/src/platform/runtime.ts';
    const { runtime } = await import(modulePath);
    for (const key of ['un', 'deux', 'trois', 'quatre', 'cinq', 'six', 'sept', 'huit', 'neuf', 'dix', 'onze', 'e\u0301cole']) await runtime.recentLookups(key);
    await runtime.recentLookups('trois');
  });
  await page.locator('.sidebar [data-page="1"]').click();
  await expect(page.locator('.recent-lookups')).toHaveCount(0);
  await page.locator('.sidebar [data-page="0"]').click();
  const history = page.getByRole('region', { name: '最近查询', exact: true });
  await expect(history.getByRole('button')).toHaveCount(10);
  await expect(history.getByRole('button').first()).toHaveText('trois');
  await expect(history.getByRole('button').nth(1)).toHaveText('école');
  await page.reload();
  await expect(history.getByRole('button')).toHaveCount(0);
});

for (const locale of ['zh', 'en', 'fr'] as const) {
  for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
    for (const width of [1366, 360]) {
      test(`${locale} ${theme} recent history fits ${width}px before and after lookup`, async ({ page }, testInfo) => {
        const labels = { zh: ['最近查询', '还没有最近查询记录。', '法语词或词组'],
          en: ['Recent lookups', 'No recent lookups yet.', 'French word or phrase'],
          fr: ['Recherches récentes', 'Aucune recherche récente.', 'Mot ou expression en français'] }[locale];
        await page.setViewportSize({ width, height: 900 });
        await nativeFixture(page, { interface_preferences: [{ value: { locale, theme } }] });
        await page.goto('/');
        const history = page.getByRole('region', { name: labels[0], exact: true });
        await expect(history).toContainText(labels[1]);
        await expect(page.locator('.app')).toHaveAttribute('data-theme', theme);
        await page.getByLabel(labels[2]).fill('école'); await page.getByLabel(labels[2]).press('Enter');
        await expect(history.getByRole('button', { name: 'école', exact: true })).toBeVisible();
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
        const reading = await page.locator('.lookup-reading').boundingBox(), aside = await page.locator('.lookup-aside').boundingBox();
        expect(reading && aside && (width === 360 ? aside.y > reading.y : aside.x > reading.x)).toBe(true);
        await history.getByRole('button').focus(); await page.keyboard.press('Enter');
        await expect(page.getByLabel(labels[2])).toHaveValue('école');
        await page.screenshot({ path: testInfo.outputPath(`recent-${locale}-${theme}-${width}.png`), fullPage: true });
      });
    }
  }
}
