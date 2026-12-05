import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) test(`${theme} titlebar joins the app and places navigation before the title`, async ({ page }) => {
  await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }] });
  await page.goto('/');
  const title = await page.locator('.titlebar-brand strong').boundingBox();
  const toggle = await page.locator('.nav-toggle').boundingBox();
  expect(toggle!.x + toggle!.width).toBeLessThan(title!.x);
  await expect(page.locator('.window-titlebar')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(page.locator('.window-titlebar')).toHaveCSS('border-bottom-width', '0px');
  await expect(page.locator('.window-titlebar')).toHaveAttribute('data-tauri-drag-region', '');
  await expect(page.locator('.window-controls button')).toHaveCount(3);
  await page.setViewportSize({ width: 360, height: 600 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test('native window actions preserve maximize state and report failures', async ({ page }) => {
  await nativeFixture(page, {
    'plugin:window|minimize': [{ error: 'fixture minimize failed' }],
  });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: '词典', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '最大化窗口', exact: true }).click();
  await expect(page.getByRole('button', { name: '还原窗口', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '还原窗口', exact: true }).click();
  await expect(page.getByRole('button', { name: '最大化窗口', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '最小化窗口', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('fixture minimize failed');
  await page.getByRole('button', { name: '关闭窗口', exact: true }).click();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'plugin:window|close').length)).toBe(1);
});
