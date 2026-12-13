import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { dictionary, nativeFixture } from './native-fixture';
import coloring from './fixtures/conjugation-coloring.json' with { type: 'json' };
import order from './fixtures/conjugation-order.json' with { type: 'json' };

async function expectConjugationContrast(page: Page) {
  const contrast = await page.locator('.conjugation').evaluate((root) => {
    const rgb = (color: string) => color.match(/[\d.]+/g)!.map(Number);
    const luminance = (color: number[]) => color.slice(0, 3).map((value) => {
      const channel = value / 255;
      return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
    }).reduce((sum, value, index) => sum + value * [0.2126, 0.7152, 0.0722][index], 0);
    return [...root.querySelectorAll('.conjugation-metadata p, .conjugation-block dt, .conjugation-colored, .dictionary-link-summary, .dictionary-link-ipa, .segmented button:not(:disabled), .speech-action button:not(:disabled)')].map((element) => {
      const ancestors: Element[] = [];
      for (let current: Element | null = element; current; current = current.parentElement) ancestors.unshift(current);
      const background = ancestors.reduce((base, ancestor) => {
        const color = rgb(getComputedStyle(ancestor).backgroundColor), alpha = color[3] ?? 1;
        return base.map((value, index) => value * (1 - alpha) + color[index] * alpha);
      }, [255, 255, 255]);
      const foreground = luminance(rgb(getComputedStyle(element).color)), behind = luminance(background);
      return { text: element.textContent, ratio: (Math.max(foreground, behind) + 0.05) / (Math.min(foreground, behind) + 0.05) };
    });
  });
  for (const sample of contrast) expect(sample.ratio, sample.text ?? '').toBeGreaterThanOrEqual(4.5);
}

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) test(`${theme} related entries and conjugation controls remain compact and readable`, async ({ page }, testInfo) => {
  const lookup = { ...dictionary, entries: [{ ordinal: 6448, key: 'laver', pronunciations: ['la.ve'], grammar: ['v'],
    senses: [{ translations: ['洗'], definitions: [], senses: [] }] }] };
  await nativeFixture(page, {
    interface_preferences: [{ value: { locale: 'zh', theme } }],
    dictionary_lookup: [{ value: lookup }],
    conjugation_lookup: [{ value: { match_kind: 'exact', query: 'laver', tables: [coloring.laver] } }],
    conjugation_preferences: [{ value: { mode: 'ending' } }],
    conjugation_block_order: [{ value: order }],
  });
  await page.goto('/');
  const toggle = page.getByRole('button', { name: '收起导航', exact: true });
  await expect(toggle).toHaveText('');
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
  await toggle.click(); await expect(page.locator('.app')).toHaveAttribute('data-collapsed', 'true');
  await page.getByRole('button', { name: '展开导航', exact: true }).click();
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('.command-conjugation')).not.toHaveCSS('border-radius', await page.locator('.command-lookup').evaluate((element) => getComputedStyle(element).borderRadius));
  await expect(page.locator('.command-conjugation')).toHaveCSS('box-shadow', /inset/);
  await page.locator('.sidebar [data-page="1"]').click();
  await page.locator('#conjugation-key').fill('laver');
  await page.locator('#conjugation-key').press('Enter');
  await expect(page.locator('.conjugation-block')).toHaveCount(23);
  const surface = await page.locator('.app').evaluate((element) => {
    const probe = document.createElement('span'); probe.style.backgroundColor = 'var(--lx-surface)'; element.append(probe);
    const color = getComputedStyle(probe).backgroundColor; probe.remove(); return color;
  });
  await expect(page.locator('.conjugation-block').first()).toHaveCSS('background-color', surface);
  await expect(page.locator('.conjugation-expression').first()).not.toHaveCSS('font-family', /Ma Shan Zheng|Quintessential/);
  await expect(page.locator('.conjugation-table h3').first()).not.toHaveCSS('font-family', /Ma Shan Zheng|Quintessential/);
  await expect(page.locator('.dictionary-link-summary').first()).not.toHaveCSS('font-family', /Ma Shan Zheng|Quintessential/);
  await expect(page.locator('.dictionary-link')).toContainText('洗');
  await expect(page.locator('.dictionary-link')).toContainText('la.ve');
  await expect(page.getByRole('button', { name: '打开词典: laver', exact: true })).toBeEnabled();
  const firstBlock = await page.locator('.conjugation-block').first().boundingBox();
  expect(firstBlock!.y).toBeLessThan(650);
  const speech = page.locator('.speech-action button').first();
  await expect(speech).toHaveText('');
  await expect(speech).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await speech.hover();
  await expect(speech).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await speech.focus();
  await expect(speech).toHaveCSS('outline-style', 'solid');
  await expectConjugationContrast(page);
  if (theme === 'neo_ink') {
    expect(await page.evaluate(async () => (await document.fonts.load('400 32px "Ma Shan Zheng"', '动词变位')).length)).toBe(1);
    await expect(page.locator('#main-page-heading')).toHaveCSS('font-family', /^"Ma Shan Zheng"/);
  } else await expect(page.locator('#main-page-heading')).not.toHaveCSS('font-family', /Ma Shan Zheng/);
  await page.screenshot({ path: testInfo.outputPath(`compact-${theme}.png`) });
});

test('MDX related entry previews render one line of safe text and retain full dictionary navigation', async ({ page }) => {
  const lookup = { ...dictionary, entries: [{ ordinal: 1, key: 'laver', pronunciations: [], grammar: [], senses: [],
    html: `<div style="color:white;background:black" onclick="window.previewExecuted=true">wash<br>clean</div><p>${'A long dictionary explanation. '.repeat(25)}</p><script>window.previewExecuted=true</script><img src="https://example.invalid/preview.png">` }] };
  await nativeFixture(page, {
    dictionary_lookup: [{ value: lookup }],
    conjugation_lookup: [{ value: { match_kind: 'exact', query: 'laver', tables: [coloring.laver] } }],
    conjugation_preferences: [{ value: { mode: 'ending' } }], conjugation_block_order: [{ value: order }],
  });
  await page.goto('/');
  await page.locator('.sidebar [data-page="1"]').click();
  await page.locator('#conjugation-key').fill('laver');
  await page.locator('#conjugation-key').press('Enter');
  const summary = page.locator('.dictionary-link-summary');
  await expect(summary).toContainText('wash clean');
  await expect(summary).not.toContainText('previewExecuted');
  await expect(summary.locator('*')).toHaveCount(0);
  expect((await summary.boundingBox())!.height).toBeLessThanOrEqual(50);
  expect(await page.evaluate(() => Reflect.get(window, 'previewExecuted'))).toBeUndefined();
  await page.getByRole('button', { name: '打开词典: laver', exact: true }).click();
  await expect(page.locator('.dictionary-html')).toBeVisible();
});
