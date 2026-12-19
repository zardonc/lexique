import { expect, test } from '@playwright/test';
import { nativeFixture, record } from './native-fixture';
import { openSettings } from './interface-controls';
import { previewReady } from './backup-restore-fixture';

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) for (const width of [1180, 360]) {
  test(`${theme} settings fit ${width}px, keep non-secret drafts, and clear secret drafts across groups`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: width === 360 ? 600 : 800 });
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }] });
    await page.goto('/');
    for (const group of ['interface', 'dictionaries', 'speech', 'review', 'shortcuts', 'ocr', 'services', 'backup']) {
      await openSettings(page, group);
      const pane = page.locator('.settings-pane[data-state="active"]');
      await expect(pane).toBeVisible();
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      if (group === 'services') {
        await pane.getByRole('tab', { name: 'DeepL', exact: true }).click();
        await pane.locator('input[type="password"]').first().fill('fixture-draft-key');
        await pane.getByRole('tab', { name: 'AI 翻译', exact: true }).click();
        await pane.getByLabel('翻译模型覆写（可选）').fill('draft-model-override');
      }
      await page.evaluate(() => scrollTo(0, 0));
      await page.screenshot({ path: testInfo.outputPath(`${group}-${theme}-${width}.png`), fullPage: true, animations: 'disabled' });
    }
    await openSettings(page, 'services');
    const pane = page.locator('.settings-pane[data-state="active"]');
    await pane.getByRole('tab', { name: 'DeepL', exact: true }).click();
    const key = pane.locator('input[type="password"]').first();
    await expect(key).toHaveAttribute('type', 'password');
    await expect(key).toHaveValue('');
    await pane.getByRole('tab', { name: 'AI 翻译', exact: true }).click();
    await expect(pane.getByLabel('翻译模型覆写（可选）')).toHaveValue('draft-model-override');
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && call.args?.preferences))).toEqual([]);
  });
}

test('restore confirmation loops focus, cancels safely and resets acknowledgement on reopen', async ({ page }) => {
  await nativeFixture(page, { backup_preview_start: [{ value: previewReady }] });
  await page.goto('/'); await openSettings(page, 'backup');
  await page.getByRole('button', { name: '选择备份', exact: true }).click();
  const trigger = page.getByRole('button', { name: '恢复整份备份', exact: true });
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: '确认恢复整份备份', exact: true });
  const confirm = dialog.getByRole('button', { name: '确认并恢复', exact: true });
  const cancel = dialog.getByRole('button', { name: '取消', exact: true });
  await expect(cancel).toBeFocused(); await expect(confirm).toBeDisabled();
  await cancel.press('Tab'); await expect(dialog.getByRole('checkbox')).toBeFocused();
  await page.keyboard.press('Shift+Tab'); await expect(cancel).toBeFocused();
  await dialog.getByRole('checkbox').check(); await expect(confirm).toBeEnabled();
  await page.keyboard.press('Escape'); await expect(dialog).toHaveCount(0); await expect(trigger).toBeFocused();
  await trigger.press('Enter'); await expect(dialog.getByRole('checkbox')).not.toBeChecked();
  await expect(confirm).toBeDisabled(); await cancel.click();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'backup_restore_start'))).toEqual([]);
});

test('leave dialog keeps the draft after Escape and failed save, then returns keyboard focus', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await nativeFixture(page, { vocabulary_list: [{ value: [record] }], vocabulary_save: [{ error: 'fixture save unavailable' }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
  await page.locator('.vocabulary-list button').click();
  await page.getByLabel('独立笔记', { exact: true }).fill('keep this draft');
  const trigger = page.locator('.sidebar [data-page="7"]'); await trigger.click();
  const dialog = page.getByRole('dialog');
  const stay = dialog.getByRole('button', { name: '继续编辑', exact: true });
  await expect(stay).toBeFocused();
  expect(await dialog.evaluate((element) => parseFloat(getComputedStyle(element).animationDuration))).toBeLessThan(0.001);
  await page.keyboard.press('Escape'); await expect(dialog).toHaveCount(0); await expect(trigger).toBeFocused();
  await expect(page.getByLabel('独立笔记', { exact: true })).toHaveValue('keep this draft');
  await trigger.press('Enter');
  await dialog.getByRole('button', { name: '保存后离开', exact: true }).click();
  await expect(dialog.getByRole('alert')).toContainText('fixture save unavailable');
  await stay.click(); await expect(dialog).toHaveCount(0);
  await expect(page.getByLabel('独立笔记', { exact: true })).toHaveValue('keep this draft');
});
