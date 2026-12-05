import { expect, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { nativeFixture, record } from './native-fixture';

const grammar = { id: 2, title: 'Le subjonctif', body: 'Une note indépendante.', category_ids: [],
  card: { id: 20, question: 'Il faut que tu …', answer: 'viennes' }, revision: 1, created_at: 1000, updated_at: 1000 };
const progress = { phase: 'new', memory: null, last_review_at: null, due_at: null };
const rated = { status: 'committed', result: { card: progress, elapsed_days: 0, step_seconds: 60, interval_days: null,
  model: { version: 'test', parameters: [] }, retention_percent: 90, timezone_database: 'test' } };
const queue = { queue: { cards: [{ id: 1, vocabulary_id: record.id, kind: 'recognition' }], reason: null, available_at: null },
  record, audio_pending: false, audio_error: null };

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  for (const width of [1180, 360]) {
    test(`${theme} learning views fit ${width}px and preserve drafts on list return`, async ({ page }, testInfo) => {
      await page.setViewportSize({ width, height: width === 360 ? 600 : 800 });
      await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }], vocabulary_list: [{ value: [record] }],
        grammar_list: [{ value: [grammar] }], review_queue: [{ value: queue }] });
      const external: string[] = [];
      page.on('request', (request) => { if (/^https?:/.test(request.url()) && !request.url().startsWith('http://127.0.0.1:1420')) external.push(request.url()); });
      await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
      await page.locator('.vocabulary-list button').click();
      const detail = page.locator('.notebook-detail');
      await expect(page.locator('#personal-notes')).toBeFocused();
      await page.locator('#personal-notes').fill('Brouillon conservé.');
      if (width === 360) {
        await page.getByRole('button', { name: '返回列表', exact: true }).click();
        await expect(page.getByRole('tab', { name: '生词', exact: true })).toBeFocused();
        await expect(detail).toBeHidden();
        await expect(page.locator('.vocabulary-list button')).toContainText('有未保存修改');
        await page.getByRole('button', { name: '查看与编辑', exact: true }).click();
        await expect(page.locator('#personal-notes')).toBeFocused();
      } else {
        const list = await page.locator('.learning-list-pane').boundingBox(), editor = await detail.boundingBox();
        expect(list && editor && editor.x > list.x + list.width).toBe(true);
        await expect(page.locator('.vocabulary-list li')).toHaveCSS('backdrop-filter', 'none');
      }
      await expect(page.locator('#personal-notes')).toHaveValue('Brouillon conservé.');
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      await page.evaluate(() => window.scrollTo(0, 0));
      await page.screenshot({ path: testInfo.outputPath(`notebook-${theme}-${width}.png`), fullPage: true, animations: 'disabled' });
      await page.locator('.notebook-editor-toolbar').getByRole('button', { name: '取消', exact: true }).click();
      await page.getByRole('dialog').getByRole('button', { name: '放弃修改', exact: true }).click();
      await expect(page.locator('#personal-notes')).toHaveCount(0);
      await page.getByRole('tab', { name: '语法', exact: true }).click();
      await page.locator('.vocabulary-list button').click();
      await expect(page.locator('#grammar-title')).toBeFocused();
      await page.evaluate(() => window.scrollTo(0, 0));
      await page.screenshot({ path: testInfo.outputPath(`grammar-${theme}-${width}.png`), fullPage: true, animations: 'disabled' });
      await page.locator('.sidebar [data-page="3"]').click();
      await expect(page.locator('.queue-review-card h3')).toHaveText(record.headword);
      await page.getByRole('button', { name: '显示答案', exact: true }).press('Enter');
      await expect(page.getByRole('button', { name: '记得', exact: true })).toBeEnabled();
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      await page.evaluate(() => window.scrollTo(0, 0));
      await page.screenshot({ path: testInfo.outputPath(`review-${theme}-${width}.png`), fullPage: true, animations: 'disabled' });
      expect(external).toEqual([]);
    });
  }
}

test('keyboard ratings advance immediately, ignore text input and do not submit twice while pending', async ({ page }) => {
  const second = { ...queue, queue: { ...queue.queue, cards: [{ id: 2, vocabulary_id: 2, kind: 'recognition' }] }, record: { ...record, id: 2, headword: 'bonjour' } };
  await nativeFixture(page, { review_queue: [{ value: queue }, { value: second }, { value: { ...queue, queue: { cards: [], reason: null, available_at: null }, record: null } }],
    review_rate: [{ value: rated, gate: 'rating' }, { value: rated }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="3"]').click();
  await page.getByRole('button', { name: '显示答案' }).press('Enter');
  const good = page.getByRole('button', { name: '记得', exact: true });
  await expect(good).toBeEnabled();
  await page.locator('.command-capsule input').fill('texte'); await page.locator('.command-capsule input').press('3');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'review_rate'))).toHaveLength(0);
  await good.focus();
  await page.evaluate(() => { document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: '3', bubbles: true })); document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: '3', bubbles: true })); });
  await expect(page.locator('.queue-review-card').getByRole('button', { name: '重试', exact: true })).toBeDisabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'review_rate'))).toHaveLength(1);
  await page.evaluate(() => window.testNative.release('rating'));
  await expect(page.locator('.queue-review-card h3')).toHaveText('bonjour');
  await expect(page.getByRole('button', { name: '显示答案' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: '轻松', exact: true })).toBeEnabled();
  await page.keyboard.press('4');
  await expect(page.getByText('本轮完成', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'review_rate').map((call) => call.args?.request)))
    .toMatchObject([{ card_id: 1, rating: 'good' }, { card_id: 2, rating: 'easy' }]);
});

test('source dialog blocks background rating shortcuts and closing restores them', async ({ page }) => {
  await nativeFixture(page, { review_queue: [{ value: { ...queue, record: { ...record,
    example_fr: 'Une école.', example_source: record.reference } } }], review_rate: [{ value: rated }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="3"]').click();
  await page.getByRole('button', { name: '显示答案', exact: true }).press('Enter');
  await expect(page.getByRole('button', { name: '记得', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: '查看例句原文', exact: true }).click();
  await page.getByRole('button', { name: `来源: ${record.reference.dictionary}`, exact: true }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: '关闭', exact: true }).press('3');
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'review_rate'))).toHaveLength(0);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await page.getByRole('button', { name: '记得', exact: true }).press('3');
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'review_rate').length)).toBe(1);
});

test('listening hides all answer content and reduced motion disables reveals', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const audio = { bytes: [...readFileSync(new URL('../../../docs/evidence/issue-14/supertonic-opus/female-normal-01-48k.opus', import.meta.url))], voice: 'female' };
  await nativeFixture(page, { review_queue: [{ value: { ...queue, queue: { ...queue.queue, cards: [{ id: 1, vocabulary_id: 1, kind: 'listening' }] } } }], speech_cached: [{ value: audio }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="3"]').click();
  const card = page.locator('.queue-review-card');
  await expect(card.getByRole('button', { name: '重播', exact: true })).toHaveCount(1);
  const replay = card.getByRole('button', { name: '重播', exact: true });
  await expect(replay).toHaveText('');
  await expect(replay).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await replay.hover();
  await expect(replay).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(card).not.toContainText(record.headword);
  await expect(card).not.toContainText('e.kɔl');
  await expect(card).not.toContainText('学校');
  await expect(card.locator('.review-answer')).toHaveCount(0);
  await card.getByRole('button', { name: '显示答案' }).click();
  await expect(card.locator('.review-answer')).toHaveCSS('animation-name', 'none');
  await expect(card).toContainText(record.headword);
});

test('import Escape preserves a failed cancellation and restores focus after retry', async ({ page }) => {
  const preview = { operation: 'import-dialog', source: { format: 'csv', filename: 'notes.csv' }, columns: ['headword', 'notes'],
    mapping: { headword: 0, notes: 1, example_fr: null, example_zh: null }, error: null,
    groups: [{ rows: [2], status: 'create', error: null, existing: null, content: { headword: 'bonjour', notes: 'Note', examples: null } }] };
  await nativeFixture(page, { note_import_preview: [{ value: preview }], note_import_cancel: [{ error: 'cancel failed' }, { value: null }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="2"]').click();
  const trigger = page.getByRole('button', { name: '导入 CSV', exact: true });
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: 'CSV 导入预览', exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: '取消导入', exact: true }).focus();
  await page.keyboard.press('Tab');
  await expect(dialog.getByRole('button', { name: '导入 CSV', exact: true })).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(dialog.getByRole('button', { name: '取消导入', exact: true })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(dialog.getByRole('alert')).toContainText('cancel failed');
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(trigger).toBeFocused();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'note_import_commit'))).toHaveLength(0);
});
