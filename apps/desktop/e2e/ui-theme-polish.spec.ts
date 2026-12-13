import { expect, test } from '@playwright/test';
import { dictionary, nativeFixture } from './native-fixture';
import coloring from './fixtures/conjugation-coloring.json' with { type: 'json' };
import order from './fixtures/conjugation-order.json' with { type: 'json' };

const entry = { ...dictionary.entries[0], key: 'laver', grammar: ['v'],
  senses: [{ translations: ['洗', '清洗'], definitions: [], senses: [] }] };

test('neo_ink warm paper and visible landscape', async ({ page }, testInfo) => {
  await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme: 'neo_ink' } }] });
  await page.goto('/');
  const app = page.locator('.app');
  await expect(app).toHaveAttribute('data-theme', 'neo_ink');
  const background = await app.evaluate(async (element) => {
    const style = getComputedStyle(element);
    const image = new Image();
    image.src = style.backgroundImage.match(/url\("([^"]+)"\)/)![1];
    await image.decode();
    return { color: style.backgroundColor, layers: style.backgroundImage, width: image.naturalWidth, height: image.naturalHeight };
  });
  await page.locator('.command-capsule input').fill('école');
  await page.locator('.command-capsule input').press('Enter');
  await expect(page.locator('.dictionary-entry')).toHaveCount(2);
  await page.screenshot({ path: testInfo.outputPath('warm-paper.png'), fullPage: true });
  const [red, , blue] = background.color.match(/\d+/g)!.map(Number);
  expect(red - blue).toBeGreaterThanOrEqual(15);
  expect(background.layers).not.toContain('linear-gradient');
  expect(background.width).toBe(1536);
  expect(background.height).toBe(1024);
  await page.setViewportSize({ width: 720, height: 900 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('warm-paper-compact.png'), fullPage: true });
  const session = await page.context().newCDPSession(page);
  await session.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-transparency', value: 'reduce' }] });
  await expect(app).toHaveCSS('background-image', 'none');
  await expect(page.locator('.sidebar')).toHaveCSS('background-color', 'rgb(234, 225, 208)');
  await session.detach();
});

for (const [theme, locale, action] of [
  ['neo_ink', 'zh', '变位↗'], ['e_ink', 'en', 'Conjugation↗'], ['gray_eink', 'fr', 'Conjugaison↗'],
]) {
  test(`${theme} themed focus, single headword action and compact dictionary links`, async ({ page }, testInfo) => {
    await nativeFixture(page, {
      interface_preferences: [{ value: { locale, theme } }],
      dictionary_lookup: [{ value: { ...dictionary, entries: [entry, { ...entry, ordinal: 2 }] } }],
      conjugation_lookup: [{ value: { query: 'laver', match_kind: 'exact', tables: [coloring.laver] } }],
      conjugation_preferences: [{ value: { mode: 'verbal' } }], conjugation_block_order: [{ value: order }],
    });
    await page.goto('/');
    const input = page.locator('.command-capsule input');
    await input.click();
    const primaryRgb = await input.evaluate((element) => {
      const probe = document.createElement('span'); probe.style.color = 'var(--lx-primary)'; element.parentElement!.append(probe);
      const value = getComputedStyle(probe).color; probe.remove(); return value;
    });
    await expect(input).toHaveCSS('border-top-color', primaryRgb);
    await expect(input).toHaveCSS('outline-style', 'none');
    await expect(page.locator('.ink-inscription')).toHaveCount(0);
    await input.fill('laver'); await input.press('Enter');
    await expect(page.locator('.dictionary-entry')).toHaveCount(2);
    const actions = page.locator('.lookup-aside .conjugation-link button');
    await expect(actions).toHaveCount(1);
    await expect(actions).toHaveText(action);
    await actions.click();
    await expect(page.locator('.conjugation-block')).toHaveCount(23);
    const block = page.locator('.conjugation-block').first();
    await expect(block).toHaveCSS('border-top-width', '1px');
    const surface = await block.evaluate((element) => {
      const probe = document.createElement('span'); probe.style.background = 'var(--lx-surface)'; element.append(probe);
      const color = getComputedStyle(probe).backgroundColor; probe.remove(); return color;
    });
    await expect(block).toHaveCSS('background-color', surface);
    await expect(page.locator('.conjugation-colored').first()).toHaveCSS('background-color', theme === 'neo_ink' ? 'rgb(224, 231, 220)' : theme === 'e_ink' ? 'rgb(231, 231, 225)' : 'rgb(223, 226, 220)');
    const links = page.locator('.dictionary-link button');
    await expect(links).toHaveCount(2);
    for (const link of await links.all()) {
      expect((await link.boundingBox())!.width).toBeLessThanOrEqual(240);
      await expect(link).toContainText('laver');
      await expect(link.locator('.dictionary-link-summary')).toContainText('洗');
    }
    await page.screenshot({ path: testInfo.outputPath('desktop.png'), fullPage: true });
    await page.setViewportSize({ width: 720, height: 900 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.screenshot({ path: testInfo.outputPath('compact.png'), fullPage: true });
  });
}

test('one dictionary action selects the exact lemma and retains distinct conjugation choices', async ({ page }) => {
  const alternate = { ...coloring.laver, lemma: 'LAVER', cells: coloring.laver.cells.map((cell) => ({ ...cell, lemma: 'LAVER' })) };
  await nativeFixture(page, {
    dictionary_lookup: [{ value: { ...dictionary, entries: [entry] } }],
    conjugation_lookup: [{ value: { query: 'laver', match_kind: 'exact', tables: [coloring.laver, alternate] } }],
    conjugation_preferences: [{ value: { mode: 'main' } }], conjugation_block_order: [{ value: order }],
  });
  await page.goto('/');
  await page.locator('.command-capsule input').fill('laver');
  await page.locator('.command-capsule input').press('Enter');
  const actions = page.locator('.lookup-aside .conjugation-link button');
  await expect(actions).toHaveCount(1); await actions.click();
  await expect(page.locator('.conjugation-choices button')).toHaveCount(2);
  await expect(page.locator('.conjugation-table h3')).toHaveText('laver');
  const choices = page.locator('.conjugation-choices');
  await expect(choices.getByRole('button', { name: /^laver ·/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(choices.getByRole('button', { name: /^LAVER ·/ })).toHaveAttribute('aria-pressed', 'false');
  await choices.getByRole('button', { name: /^LAVER ·/ }).click();
  await expect(page.locator('.conjugation-table h3')).toHaveText('LAVER');
  await expect(choices.getByRole('button', { name: /^laver ·/ })).toHaveAttribute('aria-pressed', 'false');
  await choices.getByRole('button', { name: /^laver ·/ }).click();
  await expect(page.locator('.conjugation-table h3')).toHaveText('laver');
});
