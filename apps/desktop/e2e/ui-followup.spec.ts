import { expect, test } from '@playwright/test';
import { dictionary, nativeFixture, record } from './native-fixture';
import { openSettings } from './interface-controls';

test('typing the next query retains the current CEFR grade without repeating IPC', async ({ page }) => {
  await nativeFixture(page, { cefr_lookup: [{ value: { imported: true, entries: [{ key: 'école', sense_id: null, level: 'B1' }] } }] });
  await page.goto('/');
  const input = page.getByLabel('法语词或词组');
  await input.fill('école'); await input.press('Enter');
  await expect(page.locator('.lookup-actions .cefr-badge')).toHaveText('B1');
  const reads = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'cefr_lookup').length);
  expect(reads).toBeGreaterThan(0);
  await input.pressSequentially(' nouvelle');
  await expect(page.locator('.lookup-actions .cefr-badge')).toHaveText('B1');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'cefr_lookup').length)).toBe(reads);
});

test('no dictionary matches retain their source and attribution dialog', async ({ page }) => {
  await nativeFixture(page, { dictionary_lookup: [{ value: { ...dictionary, entries: [] } }] });
  await page.goto('/'); await page.getByLabel('法语词或词组').fill('introuvable');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect(page.locator('.dictionary-source')).toContainText(dictionary.source.title);
  await page.getByRole('button', { name: `来源: ${dictionary.source.title}`, exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText(dictionary.source.attribution);
});

test('narrow dictionary tabs stay on one row and the marker follows the selected tab', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await nativeFixture(page); await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école'); await page.getByRole('button', { name: '查词', exact: true }).click();
  const tabs = page.locator('.dictionary-tabs');
  const positions = await tabs.getByRole('tab').evaluateAll((elements) => elements.map((element) => element.getBoundingClientRect().top));
  expect(new Set(positions).size).toBe(1);
  await tabs.getByRole('tab').last().click();
  await expect.poll(() => tabs.evaluate((element) => {
    const selected = element.querySelector('[aria-selected="true"]')!.getBoundingClientRect();
    const marker = element.querySelector('.tab-indicator')!.getBoundingClientRect();
    return Math.abs(selected.x - marker.x) < 1 && Math.abs(selected.width - marker.width) < 1 && marker.top >= selected.bottom;
  })).toBe(true);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test('frequency badges keep natural height', async ({ page }) => {
  await nativeFixture(page); await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école'); await page.getByRole('button', { name: '查词', exact: true }).click();
  const badge = page.locator('.lookup-actions .frequency-badge'); await expect(badge).toBeVisible();
  expect((await badge.boundingBox())!.height).toBeLessThan(36);
});

test('grammar title uses a forty pixel input', async ({ page }) => {
  const grammar = { id: 2, title: 'Une règle', body: '', category_ids: [], card: null, revision: 1, created_at: 1000, updated_at: 1000 };
  await nativeFixture(page, { grammar_list: [{ value: [grammar] }] }); await page.goto('/');
  await page.locator('.sidebar [data-page="2"]').click(); await page.getByRole('tab', { name: '语法', exact: true }).click();
  await page.locator('.vocabulary-list button').click();
  expect((await page.locator('#grammar-title').boundingBox())!.height).toBeGreaterThanOrEqual(40);
});

for (const [group, button, message] of [
  ['speech', '保存语音偏好', '语音偏好已保存。'],
  ['review', '保存复习设置', '已保存'],
  ['shortcuts', '保存取词快捷键', '取词快捷键已保存。'],
  ['shortcuts', '保存截图快捷键', '截图快捷键已保存。'],
  ['services', '保存当前翻译服务', '服务设置已保存'],
] as const) {
  test(`${button} confirms accepted settings with a dismissible toast`, async ({ page }) => {
    await nativeFixture(page); await page.goto('/'); await openSettings(page, group);
    await page.getByRole('button', { name: button, exact: true }).click();
    const notification = page.getByRole('region', { name: '通知', exact: true });
    await expect(notification).toContainText(message);
    await notification.getByRole('button', { name: '关闭', exact: true }).click();
    await expect(notification).toBeHidden();
  });
}

test('save and leave notifies only after the saved record is accepted', async ({ page }) => {
  const saved = { ...record, revision: 2, notes: 'Saved on leaving' };
  await nativeFixture(page, { vocabulary_list: [{ value: [record] }], vocabulary_save: [{ error: 'Disk full' }, { value: { outcome: 'updated', record: saved } }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click(); await page.locator('.vocabulary-list button').click();
  await page.getByLabel('独立笔记', { exact: true }).fill(saved.notes); await page.locator('.sidebar [data-page="7"]').click();
  const dialog = page.getByRole('dialog'); await dialog.getByRole('button', { name: '保存后离开', exact: true }).click();
  await expect(dialog.getByRole('alert')).toContainText('Disk full');
  const notification = page.getByRole('region', { name: '通知', exact: true }); await expect(notification).toHaveCount(0);
  await dialog.getByRole('button', { name: '保存后离开', exact: true }).click();
  await expect(dialog).toBeHidden(); await expect(notification).toContainText('已保存');
});

test('an unavailable translation save retains the replacement key and reports no success', async ({ page }) => {
  await nativeFixture(page); await page.goto('/'); await openSettings(page, 'services');
  await page.getByRole('tab', { name: 'DeepL', exact: true }).click();
  const service = page.getByRole('group', { name: 'DeepL', exact: true });
  const key = service.getByLabel('替换 API 密钥', { exact: true });
  await key.fill('synthetic-replacement');
  await page.evaluate(() => {
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
    const invoke = native.invoke;
    native.invoke = async (command, args) => command === 'translation_settings' && args?.preferences ? null : invoke(command, args);
  });
  await service.getByRole('button', { name: '保存服务设置', exact: true }).click();
  await expect(page.locator('.settings-pane[data-state="active"]')).toContainText('服务设置操作失败');
  await expect(key).toHaveValue('synthetic-replacement');
  await expect(page.getByRole('region', { name: '通知', exact: true })).toHaveCount(0);
});
