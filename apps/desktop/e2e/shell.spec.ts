import { expect, test } from '@playwright/test';
import { openSettings } from './interface-controls';
import { nativeFixture } from './native-fixture';

test('settings defer unopened groups and preserve a speech draft across tabs', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await openSettings(page);
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preferences'))).toEqual([]);
  await openSettings(page, 'speech');
  await page.getByLabel('法语声线').selectOption('male');
  const reads = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preferences').length);
  await openSettings(page, 'interface');
  await openSettings(page, 'speech');
  await expect(page.getByLabel('法语声线')).toHaveValue('male');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preferences').length)).toBe(reads);
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preferences' && call.args?.preferences))).toEqual([]);
});

test('grouped navigation, command bar and settings stay keyboard accessible', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: '词典', exact: true })).toBeVisible();
  await expect(page.getByRole('banner').getByRole('combobox')).toHaveCount(0);
  await expect(page.locator('.nav-group').first().getByRole('button')).toHaveText(['词典', '动词变位', '翻译']);
  await page.getByRole('button', { name: '收起导航' }).click();
  await expect(page.getByRole('button', { name: '展开导航' })).toBeVisible();
  await page.getByRole('button', { name: '闪卡复习', exact: true }).click();
  await expect(page.getByRole('heading', { name: '闪卡复习', exact: true })).toBeVisible();
  await expect(page.getByText('浏览器预览无法读取复习队列。')).toBeVisible();
  await openSettings(page);
  await expect(page.locator('input[name="interface-theme"]').first()).toHaveValue('neo_ink');
  await expect(page.locator('input[name="interface-theme"]').first()).toHaveAccessibleName('新中式水墨');
  const tabs = page.locator('.settings-menu');
  await expect(tabs.getByRole('tab')).toHaveCount(7);
  await tabs.getByRole('tab', { name: '界面', exact: true }).focus();
  await page.keyboard.press('ArrowDown');
  await expect(tabs.getByRole('tab', { name: '词典与资源', exact: true })).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Home');
  await expect(page.getByRole('group', { name: '界面语言', exact: true })).toBeVisible();
  await page.getByRole('radio', { name: 'Français', exact: true }).check();
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
  await expect(page.locator('input[name="interface-theme"]').first()).toHaveAccessibleName('Encre chinoise');
  await page.getByRole('radio', { name: 'English', exact: true }).check();
  await expect(page.locator('input[name="interface-theme"]').first()).toHaveAccessibleName('Neo-Ink');
  await page.getByRole('radio', { name: '中文', exact: true }).check();
  await page.getByRole('link', { name: '跳到主要内容' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('main')).toBeFocused();
});

for (const viewport of [{ width: 1180, height: 800 }, { width: 360, height: 600 }]) {
  test(`three themes preserve geometry and local assets at ${viewport.width}×${viewport.height}`, async ({ page }) => {
    await page.setViewportSize(viewport);
    const external: string[] = [], errors: string[] = [];
    page.on('request', (request) => { if (!request.url().startsWith('http://127.0.0.1:1420/') && /^https?:/.test(request.url())) external.push(request.url()); });
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto('/');
    const lookup = page.locator('.command-lookup'), conjugation = page.locator('.command-conjugation');
    await expect(conjugation).toHaveAccessibleName('查询变位');
    await expect(conjugation.locator('svg')).toHaveClass(/lucide-table-properties/);
    await expect(page.locator('.sidebar button[data-page="1"] svg')).toHaveClass(/lucide-table-properties/);
    const lookupBox = await lookup.boundingBox(), conjugationBox = await conjugation.boundingBox();
    expect(lookupBox).toMatchObject({ width: 44, height: 44 });
    expect(conjugationBox).toMatchObject({ width: 66, height: 44 });
    await openSettings(page);
    await page.evaluate(async () => {
      await Promise.all([document.fonts.load('400 16px "Noto Serif"'), document.fonts.load('600 16px "Noto Serif"'),
        document.fonts.load('400 16px "JetBrains Mono"'), document.fonts.load('600 16px "JetBrains Mono"')]);
    });
    const geometry = () => page.locator('.sidebar, .topbar, .workspace, .command-capsule').evaluateAll((items) => items.map((item) => {
      const { x, y, width } = item.getBoundingClientRect(); return { x, y, width, paddingRight: getComputedStyle(item).paddingRight };
    }));
    await page.locator('.workspace').evaluate((element) => element.scrollTo(0, 0));
    const baseline = await geometry();
    for (const theme of ['e_ink', 'neo_ink', 'gray_eink']) {
      await page.locator(`input[name="interface-theme"][value="${theme}"]`).click();
      await expect(page.locator('.app')).toHaveAttribute('data-theme', theme);
      await page.locator('.workspace').evaluate((element) => element.scrollTo(0, 0));
      expect(await geometry()).toEqual(baseline);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      await page.screenshot({ path: `test-results/shell-${viewport.width}-${theme}.png`, animations: 'disabled' });
    }
    expect(external).toEqual([]); expect(errors).toEqual([]);
  });
}

test('compact navigation expands over the canvas and reduced motion disables transitions', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 600 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');
  await expect(page.locator('.app')).toHaveAttribute('data-collapsed', 'true');
  const width = await page.locator('main').evaluate((item) => item.getBoundingClientRect().width);
  await page.getByRole('button', { name: '展开导航' }).click();
  await expect(page.locator('.sidebar .nav-label').first()).toBeVisible();
  expect(await page.locator('main').evaluate((item) => item.getBoundingClientRect().width)).toBe(width);
  await page.getByRole('button', { name: '收起导航' }).click();
  await expect(page.locator('.sidebar .nav-label').first()).toBeHidden();
  await expect(page.locator('.nav-active')).toHaveCSS('transition-duration', '0s');
  await expect(page.locator('.lx-enter').first()).toHaveCSS('animation-name', 'none');
});

test('reduced transparency removes the landscape and surface blur', async ({ page }) => {
  const session = await page.context().newCDPSession(page);
  await session.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-transparency', value: 'reduce' }] });
  await page.goto('/');
  await expect(page.locator('.app')).toHaveCSS('background-image', 'none');
  for (const surface of ['.sidebar', '.topbar', '.page-content']) {
    await expect(page.locator(surface)).toHaveCSS('backdrop-filter', 'none');
  }
  await session.detach();
});
