import { openSettings } from './interface-controls';
import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';

test('startup reads saved interface language and theme together', async ({ page }) => {
  await nativeFixture(page, { interface_preferences: [{ value: { locale: 'fr', theme: 'gray_eink' } }] });
  await page.goto('/'); await openSettings(page);
  await expect(page.getByRole('heading', { name: 'Réglages', exact: true })).toBeVisible();
  await expect(page.locator('input[name="interface-locale"][value="fr"]')).toBeChecked();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'gray_eink');
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
});

test('failed startup reads disable choices and allow a keyboard retry', async ({ page }) => {
  await nativeFixture(page, { interface_preferences: [{ error: 'Settings disk temporarily unavailable' }] });
  await page.goto('/'); await openSettings(page);
  await expect(page.getByRole('banner').getByRole('alert')).toContainText('Settings disk temporarily unavailable');
  await expect(page.locator('input[name="interface-locale"]').first()).toBeDisabled();
  const retry = page.getByRole('button', { name: '重试界面偏好', exact: true });
  await expect(retry).toBeEnabled();
  await page.evaluate(() => {
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
    const invoke = native.invoke;
    native.invoke = async (command, args) => command === 'interface_preferences' ? { locale: 'en', theme: 'e_ink' } : invoke(command, args);
  });
  await retry.focus(); await retry.press('Enter');
  await expect(page.getByRole('heading', { name: 'Settings', exact: true })).toBeVisible();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'e_ink');
  await expect(page.locator('input[name="interface-locale"]').first()).toBeEnabled();
  await expect(page.getByRole('banner').getByRole('alert')).toHaveCount(0);
});

test('a pending save keeps the confirmed language and blocks another choice', async ({ page }) => {
  await nativeFixture(page, { interface_preferences: [
    { value: { locale: 'zh', theme: 'neo_ink' } }, { value: { locale: 'zh', theme: 'neo_ink' } },
    { gate: 'interface-save', value: { locale: 'en', theme: 'neo_ink' } },
  ] });
  await page.goto('/'); await openSettings(page);
  await page.locator('input[name="interface-locale"][value="en"]').click();
  await expect(page.locator('input[name="interface-locale"][value="zh"]')).toBeChecked();
  await expect(page.locator('input[name="interface-locale"]').first()).toBeDisabled();
  await expect(page.locator('input[name="interface-theme"]').first()).toBeDisabled();
  await expect(page.getByRole('banner')).toContainText('正在保存界面偏好');
  await page.evaluate(() => window.testNative.release('interface-save'));
  await expect(page.getByRole('heading', { name: 'Settings', exact: true })).toBeVisible();
  await expect(page.locator('input[name="interface-locale"]').first()).toBeEnabled();
  await expect(page.getByRole('region', { name: 'Notifications', exact: true })).toContainText('Interface preferences saved.');
  await page.getByRole('region', { name: 'Notifications', exact: true }).getByRole('button', { name: 'Close', exact: true }).click();
  await page.locator('.sidebar [data-page="0"]').click(); await openSettings(page);
  await expect(page.getByRole('region', { name: 'Notifications', exact: true })).toHaveCount(0);
});

test('a failed save preserves the confirmed pair and retries the requested pair', async ({ page }) => {
  await nativeFixture(page, { interface_preferences: [
    { value: { locale: 'zh', theme: 'neo_ink' } }, { value: { locale: 'zh', theme: 'neo_ink' } },
    { error: 'Interface database is read-only' }, { value: { locale: 'en', theme: 'neo_ink' } },
  ] });
  await page.goto('/'); await openSettings(page);
  await page.locator('input[name="interface-locale"][value="en"]').click();
  await expect(page.getByRole('banner').getByRole('alert')).toContainText('Interface database is read-only');
  await expect(page.locator('input[name="interface-locale"][value="zh"]')).toBeChecked();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'neo_ink');
  const retry = page.getByRole('button', { name: '重试界面偏好', exact: true });
  await expect(page.getByRole('region', { name: '通知', exact: true })).toHaveCount(0);
  await retry.focus(); await retry.press('Enter');
  await expect(page.getByRole('heading', { name: 'Settings', exact: true })).toBeVisible();
  await expect(page.locator('input[name="interface-theme"][value="neo_ink"]')).toBeChecked();
  await expect(page.getByRole('banner').getByRole('alert')).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Notifications', exact: true })).toContainText('Interface preferences saved.');
});

test('a reply that differs from the requested pair is not confirmed', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/'); await openSettings(page);
  await page.locator('input[name="interface-locale"][value="en"]').click();
  await page.evaluate(() => {
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
    const invoke = native.invoke;
    native.invoke = async (command, args) => command === 'interface_preferences' ? { locale: 'en', theme: 'neo_ink' } : invoke(command, args);
  });
  await page.locator('input[name="interface-theme"][value="gray_eink"]').click();
  await expect(page.getByRole('banner').getByRole('alert')).toContainText('Saved interface preferences differ from the request');
  await expect(page.locator('input[name="interface-theme"][value="neo_ink"]')).toBeChecked();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'neo_ink');
});

test('native interface controls accept every language and theme with accessible labels', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/'); await openSettings(page);
  for (const [locale, label, tag] of [['zh', '界面语言', 'zh-CN'], ['en', 'Interface language', 'en'], ['fr', 'Langue de l’interface', 'fr']]) {
    await page.locator(`input[name="interface-locale"][value="${locale}"]`).click();
    await expect(page.getByRole('group', { name: label }).locator(`input[value="${locale}"]`)).toBeChecked();
    await expect(page.locator('html')).toHaveAttribute('lang', tag);
    for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
      await page.locator(`input[name="interface-theme"][value="${theme}"]`).click();
      await expect(page.locator('.app')).toHaveAttribute('data-theme', theme);
    }
  }
});

test('browser preview explains its temporary choices and resets on reload', async ({ page }) => {
  await page.goto('/'); await openSettings(page);
  await expect(page.getByRole('banner')).toContainText('语言和主题仅在本次预览中使用，不会保存');
  await page.locator('input[name="interface-locale"][value="fr"]').click();
  await page.locator('input[name="interface-theme"][value="e_ink"]').click();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'e_ink');
  await expect(page.getByRole('banner')).toContainText('la langue et le thème sont temporaires');
  await expect(page.locator('.success-toast')).toBeHidden();
  await page.reload(); await openSettings(page);
  await expect(page.locator('input[name="interface-locale"][value="zh"]')).toBeChecked();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'neo_ink');
});

for (const [name, value] of [
  ['unknown language', { locale: 'de', theme: 'neo_ink' }],
  ['unknown theme', { locale: 'zh', theme: 'blue' }],
  ['legacy white theme', { locale: 'zh', theme: 'white' }],
  ['legacy sepia theme', { locale: 'zh', theme: 'sepia' }],
  ['legacy dark theme', { locale: 'zh', theme: 'dark' }],
  ['unknown field', { locale: 'zh', theme: 'neo_ink', path: 'external' }],
  ['missing theme', { locale: 'zh' }],
] as const) {
  test(`an invalid saved interface reply with ${name} stays visibly unavailable`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value }] });
    await page.goto('/'); await openSettings(page);
    await expect(page.getByRole('banner').getByRole('alert')).toBeVisible();
    await expect(page.locator('input[name="interface-locale"]').first()).toBeDisabled();
    await expect(page.getByRole('button', { name: '重试界面偏好', exact: true })).toBeEnabled();
    await expect(page.getByRole('banner')).not.toContainText('界面偏好已保存');
  });
}

test('the runtime rejects invalid interface requests before native IPC', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/'); await openSettings(page);
  const accepted = await page.evaluate(async () => {
    const path = '/src/platform/runtime.ts';
    const { runtime } = await import(path);
    const accepted: unknown[] = [];
    for (const value of [{ locale: 'de', theme: 'neo_ink' }, { locale: 'zh', theme: 'blue' }, { locale: 'zh', theme: 'neo_ink', path: 'external' }]) {
      try { await runtime.interfacePreferences(value); accepted.push(value); } catch { /* Rejected at the public request boundary. */ }
    }
    return accepted;
  });
  expect(accepted).toEqual([]);
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'interface_preferences' && call.args?.preferences !== null))).toEqual([]);
});
