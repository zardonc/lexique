import { expect, test } from '@playwright/test';
import type { Locator } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { nativeFixture } from './native-fixture';
import conjugation from './fixtures/conjugation.json' with { type: 'json' };
import order from './fixtures/conjugation-order.json' with { type: 'json' };

async function expectLookupActionsAligned(actions: Locator) {
  const play = await actions.locator('.speech-action button').boundingBox();
  const collect = await actions.getByRole('button', { name: '加入生词本', exact: true }).boundingBox();
  expect(play).not.toBeNull();
  expect(collect).not.toBeNull();
  expect(Math.abs(play!.y - collect!.y)).toBeLessThan(1);
  expect(Math.abs(play!.height - collect!.height)).toBeLessThan(1);
  const icons = await actions.locator('button > svg').evaluateAll((elements) => elements.map((element) => {
    const box = element.getBoundingClientRect();
    return box.y + box.height / 2;
  }));
  expect(Math.max(...icons) - Math.min(...icons)).toBeLessThan(1);
}

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  for (const width of [1366, 360]) {
    test(`${theme} lookup views fit a ${width}px viewport`, async ({ page }, testInfo) => {
      await page.setViewportSize({ width, height: 900 });
      await nativeFixture(page, {
        interface_preferences: [{ value: { locale: 'zh', theme } }],
        conjugation_preferences: [{ value: { mode: 'ending' } }],
        conjugation_block_order: [{ value: order }],
      });
      await page.addInitScript((lookup) => {
        const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: { key: string }) => Promise<unknown> };
        const invoke = native.invoke;
        native.invoke = (command, args) => command === 'conjugation_lookup'
          ? Promise.resolve(args?.key === 'sommes' ? lookup : { query: args?.key, match_kind: 'exact', tables: [] }) : invoke(command, args);
      }, conjugation.sommes);
      await page.goto('/');
      await page.getByLabel('法语词或词组').fill('école');
      await page.getByRole('button', { name: '查词', exact: true }).click();
      await expect(page.locator('.lookup-aside')).toBeVisible();
      await expect(page.locator('.dictionary').getByRole('alert')).toHaveCount(0);
      await expectLookupActionsAligned(page.locator('.lookup-actions'));
      if (theme === 'e_ink') {
        await expect(page.getByRole('tab', { selected: true })).toHaveCSS('color', 'rgb(255, 255, 255)');
        await expect(page.locator('.lookup-actions .speech-action button')).toHaveCSS('color', 'rgb(10, 10, 10)');
      }
      const reading = await page.locator('.lookup-reading').boundingBox();
      const aside = await page.locator('.lookup-aside').boundingBox();
      expect(reading && aside && (width === 360 ? aside.y > reading.y : aside.x > reading.x)).toBe(true);
      await expect(page.locator('.dictionary')).toHaveJSProperty('scrollWidth', await page.locator('.dictionary').evaluate((element) => element.clientWidth));
      await page.screenshot({ path: testInfo.outputPath(`dictionary-${theme}-${width}.png`), fullPage: true });
      await page.locator('.sidebar [data-page="1"]').click();
      await page.locator('#conjugation-key').fill('sommes');
      await page.locator('#conjugation-key').press('Enter');
      await page.getByRole('button', { name: /^être ·/ }).click();
      await expect(page.locator('.conjugation-block')).toHaveCount(23);
      await expect(page.locator('.conjugation')).toHaveJSProperty('scrollWidth', await page.locator('.conjugation').evaluate((element) => element.clientWidth));
      await page.screenshot({ path: testInfo.outputPath(`conjugation-${theme}-${width}.png`), fullPage: true });
      await page.getByRole('button', { name: '翻译', exact: true }).click();
      await page.getByLabel('原文', { exact: true }).fill('Où est le café ?');
      await expect(page.locator('.translation-workspace')).toBeVisible();
      await expect(page.locator('.lookup-input')).toHaveJSProperty('scrollWidth', await page.locator('.lookup-input').evaluate((element) => element.clientWidth));
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      await page.screenshot({ path: testInfo.outputPath(`translation-${theme}-${width}.png`), fullPage: true });
    });
  }
}

test('source dialog traps focus and tab indicator follows keyboard selection with reduced motion', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await nativeFixture(page);
  await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  const trigger = page.locator('.dictionary-source').getByRole('button', { name: /^来源:/ });
  await trigger.click();
  const close = page.getByRole('dialog').getByRole('button', { name: '关闭', exact: true });
  await expect(close).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(close).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(trigger).toBeFocused();
  const first = page.getByRole('tab').first();
  await first.focus();
  await first.press('ArrowRight');
  await expect(page.getByRole('tab').nth(1)).toHaveAttribute('aria-selected', 'true');
  expect(await page.locator('.dictionary-tabs').evaluate((list) => {
    const selected = list.querySelector('[aria-selected="true"]')!.getBoundingClientRect();
    const indicator = list.querySelector('.tab-indicator')!.getBoundingClientRect();
    return Math.abs(selected.x - indicator.x) < 1 && Math.abs(selected.width - indicator.width) < 1;
  })).toBe(true);
  await expect(page.locator('.tab-indicator')).toHaveCSS('transition-duration', '0s');
});

test('speech pulse follows actual audio playback and ends when paused', async ({ page }) => {
  const audio = { bytes: [...readFileSync(new URL('../../../docs/evidence/issue-15/audio/native-ecole-female.opus', import.meta.url))], voice: 'female' };
  await page.addInitScript(() => {
    const play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () { this.loop = true; Reflect.set(window, 'lookupAudio', this); return play.call(this); };
  });
  await nativeFixture(page, { speech_preview: [{ value: audio }] });
  await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  const button = page.getByRole('button', { name: /播放单词: école/ });
  await expect(button).toHaveAttribute('aria-pressed', 'false');
  await button.click();
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  await expect(button).toHaveClass(/lx-pulse/);
  await page.evaluate(() => { const audio = Reflect.get(window, 'lookupAudio') as HTMLMediaElement; audio.pause(); });
  await expect(button).toHaveAttribute('aria-pressed', 'false');
  await expect(button).not.toHaveClass(/lx-pulse/);
});
