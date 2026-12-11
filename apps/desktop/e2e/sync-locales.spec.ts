import { mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { noteConflict } from './sync-conflict-fixture';
import { syncMessages } from '../src/sync-content';

const cases = [
  { locale: 'zh', title: '云端同步（Google Drive）', conflicts: '同步冲突' },
  { locale: 'en', title: 'Cloud sync (Google Drive)', conflicts: 'Sync conflicts' },
  { locale: 'fr', title: 'Synchronisation cloud (Google Drive)', conflicts: 'Conflits de synchronisation' },
] as const;
const themes = [
  { theme: 'neo_ink', color: 'rgb(242, 236, 224)', surface: 'rgba(250, 246, 238, 0.9)' },
  { theme: 'e_ink', color: 'rgb(248, 248, 245)', surface: 'rgb(255, 255, 255)' },
  { theme: 'gray_eink', color: 'rgb(234, 234, 229)', surface: 'rgb(246, 246, 242)' },
] as const;

for (const [locale, hint] of [['zh', '请升级应用'], ['en', 'Upgrade the app'], ['fr', 'Mettez l’application à jour']] as const) {
  test(`${locale} unsupported cloud formats show an upgrade prompt without repair actions`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale, theme: 'neo_ink' } }],
      sync_status: [{ value: { ...syncView, state: 'upgrade_required', error: 'Unsupported protocol version 2' } }] });
    await page.goto('/'); await page.locator('.sync-sidebar button').click();
    const text = syncMessages[locale];
    const panel = page.getByRole('region', { name: text.title, exact: true });
    await expect(panel.getByRole('alert').filter({ hasText: hint })).toBeVisible();
    await expect(panel.getByRole('button', { name: text.recheck, exact: true })).toHaveCount(0);
    await expect(panel.getByRole('button', { name: text.newRepair, exact: true })).toHaveCount(0);
    await expect(panel.getByRole('button', { name: text.syncNow, exact: true })).toBeDisabled();
  });
}

for (const item of cases) for (const theme of themes) {
  test(`${item.locale} sync controls and comparison inherit the ${theme.theme} theme`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: item.locale, theme: theme.theme } }], sync_status: [{ value: { ...syncView, conflicts: 1 } }],
      'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [noteConflict] } }] });
    await page.goto('/'); await expect(page.locator('.app')).toHaveAttribute('data-theme', theme.theme);
    await page.locator('.sidebar > button[data-page="7"]').click();
    await page.getByRole('tab', { name: item.title, exact: true }).click();
    await expect(page.getByRole('region', { name: item.title, exact: true })).toContainText('fixture@example.invalid');
    const panel = page.getByRole('region', { name: item.title, exact: true });
    await panel.getByText(syncMessages[item.locale].advanced, { exact: true }).click();
    await expect(panel.getByLabel(syncMessages[item.locale].clientSecret, { exact: true })).toHaveAttribute('type', 'password');
    await expect(page.locator('.app')).toHaveCSS('background-color', theme.color);
    const root = resolve('../../target/pr239-ui/screens'); await mkdir(root, { recursive: true });
    await page.screenshot({ path: resolve(root, `${item.locale}-${theme.theme}-settings.png`), fullPage: true });
    await page.locator('.sync-sidebar button').click();
    await expect(page.getByRole('heading', { name: item.conflicts, exact: true })).toBeVisible();
    await page.getByRole('button', { name: /école.*note-conflict/ }).click();
    await expect(page.locator('.sync-compare > section').first()).toHaveCSS('background-color', theme.surface);
    await expect(page.locator('.sync-sidebar')).toBeInViewport();
    await page.screenshot({ path: resolve(root, `${item.locale}-${theme.theme}-conflict.png`), fullPage: true });
    await page.setViewportSize({ width: 344, height: 600 });
    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(344);
    await expect.poll(() => page.locator('.workspace').evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(1);
    await expect(page.locator('.sync-sidebar')).toBeInViewport();
    await page.screenshot({ path: resolve(root, `${item.locale}-${theme.theme}-narrow.png`), fullPage: true });
  });
}
