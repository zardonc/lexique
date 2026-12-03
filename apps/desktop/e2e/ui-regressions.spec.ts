import { expect, test } from '@playwright/test';
import { nativeFixture, record } from './native-fixture';
import { openSettings } from './interface-controls';

const timestamp = Date.parse('2026-12-02T12:00:00Z');

test('notebook list renders stored millisecond dates for vocabulary and grammar', async ({ page }) => {
  const grammar = { id: 2, title: 'Une règle', body: '', category_ids: [], card: null, revision: 1, created_at: timestamp, updated_at: timestamp };
  await nativeFixture(page, { vocabulary_list: [{ value: [{ ...record, created_at: timestamp, updated_at: timestamp }] }], grammar_list: [{ value: [grammar] }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
  await expect(page.locator('.vocabulary-list time')).toHaveAttribute('datetime', '2026-12-02T12:00:00.000Z');
  await page.getByRole('tab', { name: '语法', exact: true }).click();
  await expect(page.locator('.vocabulary-list time')).toHaveAttribute('datetime', '2026-12-02T12:00:00.000Z');
});

for (const width of [390, 640]) {
  test(`French preview fits ${width}px with wider fallback font metrics`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'fr', theme: 'neo_ink' } }] });
    await page.goto('/');
    await page.addStyleTag({ content: '.preview-label { font-family: Verdana, sans-serif; }' });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
  });
}

test('source text and expanded example original use full narrow-window width', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 900 });
  await nativeFixture(page, { vocabulary_list: [{ value: [{ ...record, example_fr: 'Une école.', example_source: record.reference }] }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
  await page.locator('.vocabulary-list button').click();
  await page.getByRole('button', { name: '查看例句原文', exact: true }).click();
  const original = page.getByRole('region', { name: '查看例句原文', exact: true });
  await expect(original).toBeVisible();
  const widths = await original.evaluate((element) => ({ original: element.getBoundingClientRect().width, source: element.parentElement!.getBoundingClientRect().width }));
  expect(widths.original).toBeGreaterThanOrEqual(widths.source * 0.9);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test('editor select and frequency retry provide forty pixel interaction targets', async ({ page }) => {
  await nativeFixture(page, { vocabulary_list: [{ value: [record] }], frequency_lookup: [{ error: 'Frequency unavailable' }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
  const retry = page.getByRole('button', { name: '重试词频', exact: true });
  await expect(retry).toBeVisible();
  expect((await retry.boundingBox())!.height).toBeGreaterThanOrEqual(40);
  await page.locator('.vocabulary-list button').click();
  expect((await page.locator('#example-sense').boundingBox())!.height).toBeGreaterThanOrEqual(40);
});

test('inactive backup panel is absent from the accessibility tree', async ({ page }) => {
  await nativeFixture(page); await page.goto('/');
  await expect(page.getByRole('tabpanel', { name: '备份与恢复', exact: true })).toHaveCount(0);
  await expect(page.locator('[data-slot="tabs-content"]').last()).toHaveAttribute('tabindex', '-1');
  await openSettings(page, 'speech');
  await expect(page.getByRole('tabpanel', { name: '备份与恢复', exact: true })).toHaveCount(0);
  await openSettings(page, 'backup');
  await expect(page.getByRole('tabpanel', { name: '备份与恢复', exact: true })).toHaveCount(1);
});

test('speech controls stack at narrow width and show the selected preset', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await nativeFixture(page); await page.goto('/'); await openSettings(page, 'speech');
  const voice = page.getByLabel('法语声线'), slider = page.getByRole('slider', { name: '朗读语速' });
  await expect(voice).toBeEnabled();
  const voiceBox = (await voice.boundingBox())!, sliderBox = (await slider.boundingBox())!;
  expect(voiceBox.height).toBeLessThanOrEqual(48);
  expect(sliderBox.y).toBeGreaterThan(voiceBox.y + voiceBox.height);
  await expect(page.getByRole('button', { name: '正常 180 WPM', exact: true })).toHaveAttribute('aria-pressed', 'true');
});

test('whitespace global query does not submit or leave the current page', async ({ page }) => {
  await nativeFixture(page); await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
  const query = page.getByLabel('全局查词或变位');
  await query.fill('   ');
  await expect(page.getByRole('button', { name: '全局词典查询', exact: true })).toBeDisabled();
  await query.press('Enter');
  await expect(page.getByRole('tab', { name: '生词', exact: true })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup'))).toHaveLength(0);
});

test('dictionary headword has a frequency marker in the reading card', async ({ page }) => {
  await nativeFixture(page); await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await expect(page.locator('.lookup-reading .frequency-badge')).toBeVisible();
  await expect(page.locator('.lookup-aside .dictionary-source')).toBeVisible();
  await expect(page.locator('.lookup-aside .vocabulary-summary')).toHaveCount(0);
});

test('e ink source dialog does not move or scale during its entrance', async ({ page }) => {
  await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme: 'e_ink' } }] });
  await page.goto('/');
  await page.addStyleTag({ content: '.lx-dialog-content { animation-play-state: paused !important; }' });
  await page.getByLabel('法语词或词组').fill('école');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await page.getByRole('button', { name: `来源: ${record.reference.dictionary}`, exact: true }).click();
  const geometry = await page.getByRole('dialog').evaluate((element) => {
    const animations = element.getAnimations();
    const box = () => { const value = element.getBoundingClientRect(); return { x: value.x, y: value.y, width: value.width, height: value.height }; };
    for (const animation of animations) animation.currentTime = 0;
    const start = box();
    for (const animation of animations) animation.currentTime = Number(animation.effect!.getTiming().duration);
    return { start, end: box() };
  });
  expect(geometry.start).toEqual(geometry.end);
});

test('saved notes produce a dismissible success notification without losing the saved record', async ({ page }) => {
  const saved = { ...record, revision: 2, notes: 'Une note enregistrée.' };
  await nativeFixture(page, { vocabulary_list: [{ value: [record] }], vocabulary_save: [{ error: 'Disk full' }, { value: { outcome: 'updated', record: saved } }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
  await page.locator('.vocabulary-list button').click();
  await page.getByLabel('独立笔记', { exact: true }).fill(saved.notes);
  await page.locator('.vocabulary-editor').getByRole('button', { name: '保存', exact: true }).click();
  const notification = page.getByRole('region', { name: '通知', exact: true });
  await expect(page.getByRole('alert')).toContainText('Disk full');
  await expect(notification).toHaveCount(0);
  await page.locator('.vocabulary-editor').getByRole('button', { name: '保存', exact: true }).click();
  await expect(notification).toContainText('已保存');
  await notification.getByRole('button', { name: '关闭', exact: true }).click();
  await expect(notification).toBeHidden();
  await expect(page.getByLabel('独立笔记', { exact: true })).toHaveValue(saved.notes);
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'vocabulary_save'))).toHaveLength(2);
});

test('collect feedback identifies an unsaved draft without persisting it', async ({ page }) => {
  await nativeFixture(page); await page.goto('/');
  await page.getByLabel('法语词或词组').fill('école'); await page.getByRole('button', { name: '查词', exact: true }).click();
  await page.getByRole('button', { name: '加入生词本', exact: true }).click();
  await expect(page.getByRole('region', { name: '通知', exact: true })).toContainText('已加入笔记草稿，尚未保存。');
  await expect(page.locator('#personal-notes')).toBeFocused();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'vocabulary_save'))).toHaveLength(0);
});

test('copy success can be repeated, dismisses safely and retains the plain translated text', async ({ page, context }) => {
  await page.clock.install();
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const settings = { preferences: { active_provider: 'deepl', source_language: 'fr', target_language: 'en', deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' } }, keys: { deepl: 'configured', openai_compatible: 'missing' } };
  await nativeFixture(page, { translation_settings: [{ value: settings }], translation_execute: [{ value: { text: 'Hello', source: 'fr', target: 'en' } }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }));
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  const copy = page.getByRole('button', { name: '复制译文', exact: true }), notification = page.getByRole('region', { name: '通知', exact: true });
  await copy.click(); await expect(notification).toContainText('已复制译文');
  await expect(copy).toBeFocused();
  await notification.getByRole('button', { name: '关闭', exact: true }).click();
  await expect(copy).toBeFocused();
  await copy.click(); await expect(notification).toContainText('已复制译文');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('Hello');
  await notification.getByRole('button', { name: '关闭', exact: true }).focus();
  await page.clock.fastForward(4000);
  await expect(notification).toBeVisible();
  await page.clock.fastForward(750);
  await copy.focus();
  await page.clock.fastForward(3250);
  await expect(notification).toBeVisible();
  await page.clock.fastForward(750);
  await expect(notification).toBeHidden();
});
