import { mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { noteConflict } from './sync-conflict-fixture';

const cases = [
  { locale: 'zh', theme: 'white', title: '云端同步（Google Drive）', color: 'rgb(247, 247, 244)', conflicts: '同步冲突' },
  { locale: 'en', theme: 'sepia', title: 'Cloud sync (Google Drive)', color: 'rgb(248, 242, 230)', conflicts: 'Sync conflicts' },
  { locale: 'fr', theme: 'dark', title: 'Synchronisation cloud (Google Drive)', color: 'rgb(21, 21, 21)', conflicts: 'Conflits de synchronisation' },
] as const;

for (const item of cases) {
  test(`${item.locale} sync controls and comparison inherit the ${item.theme} theme`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: item.locale, theme: item.theme } }], sync_status: [{ value: { ...syncView, conflicts: 1 } }],
      'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [noteConflict] } }] });
    await page.goto('/'); await expect(page.locator('.app')).toHaveAttribute('data-theme', item.theme);
    await page.locator('.sidebar nav button').nth(7).click();
    await expect(page.getByRole('region', { name: item.title, exact: true })).toContainText('fixture@example.invalid');
    await expect(page.locator('.app')).toHaveCSS('background-color', item.color);
    const root = resolve('../../target/issue-237/screens'); await mkdir(root, { recursive: true });
    await page.screenshot({ path: resolve(root, `${item.locale}-${item.theme}-settings.png`), fullPage: true });
    await page.locator('.sync-sidebar button').click();
    await expect(page.getByRole('heading', { name: item.conflicts, exact: true })).toBeVisible();
    await page.getByRole('button', { name: /école.*note-conflict/ }).click();
    await expect(page.locator('.sync-sidebar')).toBeInViewport();
    await page.screenshot({ path: resolve(root, `${item.locale}-${item.theme}-conflict.png`), fullPage: true });
    await page.setViewportSize({ width: 390, height: 844 });
    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await page.screenshot({ path: resolve(root, `${item.locale}-${item.theme}-narrow.png`), fullPage: true });
  });
}
