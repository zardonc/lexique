import { expect, test } from '@playwright/test';
import { nativeFixture, dictionary } from './native-fixture';
import coloring from './fixtures/conjugation-coloring.json' with { type: 'json' };
import order from './fixtures/conjugation-order.json' with { type: 'json' };

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  for (const width of [1366, 820, 360]) {
    test(`${theme} shared shell and every page fit at ${width}px`, async ({ page }, testInfo) => {
      await page.setViewportSize({ width, height: 900 });
      await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }] });
      await page.goto('/');
      await expect(page.locator('.sidebar')).toHaveCSS('border-right-width', '1px');
      const title = await page.locator('.titlebar-brand').boundingBox();
      const search = await page.locator('.command-capsule').boundingBox();
      expect(title!.x).toBeLessThan(25);
      expect(search!.y).toBeGreaterThanOrEqual(title!.y + title!.height);
      const lookup = await page.locator('.command-lookup').boundingBox();
      const conjugation = await page.locator('.command-conjugation').boundingBox();
      expect(conjugation!.width / lookup!.width).toBe(1.5);
      const selection = await page.locator('.selection-command').boundingBox();
      expect(Math.abs(selection!.y - lookup!.y)).toBeLessThan(3);
      await expect(page.locator('.command-conjugation')).toHaveCSS('border-top-width', '1px');
      await expect(page.locator('.command-conjugation')).toHaveCSS('box-shadow', /inset/);
      for (const route of [0, 1, 2, 3, 4, 5, 6, 7]) {
        if (route === 4 || route === 6) {
          await expect(page.locator('.sidebar [data-page="' + route + '"]')).toBeDisabled();
          continue;
        }
        await page.locator('.sidebar [data-page="' + route + '"]').click();
        await expect(page.locator('.topbar input')).toHaveCount(1);
        await expect(page.locator('.dictionary input, .conjugation input')).toHaveCount(0);
        await expect(page.locator('.page-content')).not.toHaveCSS('font-family', /Ma Shan Zheng|Quintessential/);
        for (const selector of ['.page-content', '.command-capsule', '.topbar']) {
          await expect(page.locator(selector)).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
          await expect(page.locator(selector)).toHaveCSS('border-top-width', '0px');
          await expect(page.locator(selector)).toHaveCSS('box-shadow', 'none');
        }
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
        if (width !== 820) await page.screenshot({ path: testInfo.outputPath('page-' + route + '.png') });
      }
    });
  }
}

test('translation lookup offers one conjugation action and preserves the selected query', async ({ page }) => {
  await nativeFixture(page, {
    dictionary_lookup: [{ value: { ...dictionary, entries: [{ ...dictionary.entries[0], key: 'laver', grammar: ['v'] }] } }],
    conjugation_lookup: [{ value: { query: 'laver', match_kind: 'exact', tables: [coloring.laver] } }],
    conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: order }],
  });
  await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('laver');
  await page.getByRole('button', { name: '查询输入', exact: true }).click();
  const actions = page.locator('.translation-lookup-actions');
  await expect(actions.getByRole('button')).toHaveCount(1);
  await actions.getByRole('button', { name: '变位↗', exact: true }).click();
  await expect(page.locator('.conjugation-block')).toHaveCount(23);
  await expect(page.locator('.command-bar input')).toHaveValue('laver');
});

test('water-ink fonts load Chinese, brush numerals and French extended Latin offline', async ({ page }) => {
  await page.goto('/');
  await page.evaluate(() => document.fonts.ready);
  expect(await page.evaluate(async () => (await document.fonts.load('400 18px "Ma Shan Zheng"', '保存取消0123456789')).length)).toBe(1);
  expect(await page.evaluate(async () => (await document.fonts.load('400 18px "Quintessential"', 'ÀÂÆÇÉÈÊËÎÏÔŒÙÛÜŸàâæçéèêëîïôœùûüÿ')).length)).toBe(1);
  await page.context().setOffline(true);
  await page.locator('.sidebar [data-page="1"]').click();
  await expect(page.locator('#main-page-heading')).toHaveCSS('font-family', /^"Ma Shan Zheng", Quintessential/);
});
