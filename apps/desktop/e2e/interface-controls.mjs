import { expect } from '@playwright/test';

export async function openSettings(page, group = 'interface') {
  await page.locator('.sidebar [data-page="7"]').click();
  if (await page.locator('dialog[open], [role="dialog"][data-state="open"]').count()) return;
  await page.locator(`[data-settings-group="${group}"]`).click();
}

export async function chooseInterface(page, choice, value) {
  const previous = await page.locator('.sidebar [aria-current="page"]').getAttribute('data-page');
  const group = await page.locator('.settings-menu [data-state="active"]').getAttribute('data-settings-group');
  const search = page.locator('#dictionary-key, #conjugation-key');
  const query = await search.count() ? await search.inputValue() : '';
  await openSettings(page);
  await page.locator(`.interface-settings input[name="interface-${choice}"][value="${value}"]`).click();
  if (choice === 'locale') await expect(page.locator('html')).toHaveAttribute('lang', value === 'zh' ? 'zh-CN' : value);
  else await expect(page.locator('.app')).toHaveAttribute('data-theme', value);
  if (previous === '7' && group) await page.locator(`[data-settings-group="${group}"]`).click();
  else if (previous !== null) {
    await page.locator(`.sidebar [data-page="${previous}"]`).click();
    if (query && (previous === '0' || previous === '1')) {
      await search.fill(query);
      await page.locator(previous === '0' ? '.command-lookup' : '.command-conjugation').click();
    }
  }
}
