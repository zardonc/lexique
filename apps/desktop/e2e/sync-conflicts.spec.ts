import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { syncView } from './sync-fixture';
import { cardConflict, cardHistory, categoryConflict, grammarConflict, noteConflict, resolution, vocabularyValue } from './sync-conflict-fixture';

for (const fixture of [grammarConflict, cardConflict]) for (const deletedFirst of [false, true]) {
  test(`deletion conflict only permits confirming ${fixture.entity.entity_kind} deletion (deleted first: ${deletedFirst})`, async ({ page }) => {
    const deleted = { op_ids: ['delete-op'], value: { kind: 'deleted', value: fixture.entity.entity_kind } } as const;
    const conflict = { ...fixture, branch_a: deletedFirst ? deleted : fixture.branch_a, branch_b: deletedFirst ? fixture.branch_a : deleted };
    await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }, { value: syncView }],
      'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [conflict] } }],
      'sync_action:resolve': [{ value: resolution(conflict, deleted.value, 'delete-op') }],
      ...(fixture.conflict_kind === 'card_progress' ? { 'sync_action:card_history': [{ value: { kind: 'card_history', data: cardHistory } }] } : {}) });
    await page.goto('/'); await page.locator('.sync-sidebar button').click();
    await page.getByRole('button', { name: new RegExp(conflict.conflict_id) }).click();
    const edited = page.getByRole('region', { name: `分支 ${deletedFirst ? 2 : 1}`, exact: true });
    await expect(edited.getByRole('button', { name: '保留此分支', exact: true })).toBeDisabled();
    await expect(page.getByRole('button', { name: '用此内容编辑合并', exact: true })).toHaveCount(0);
    await expect(page.getByRole('group', { name: '合并内容', exact: true })).toHaveCount(0);
    await page.getByRole('button', { name: '确认删除', exact: true }).click();
    await expect(page.getByRole('status').filter({ hasText: '冲突已解决' })).toBeVisible();
    expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'resolve').at(-1)?.args?.action))
      .toEqual({ action: 'resolve', conflict_id: conflict.conflict_id, selected_op_id: 'delete-op' });
  });
}

test('vocabulary conflict compares examples and submits one merged result then reloads learning', async ({ page }) => {
  const merged = { ...vocabularyValue, value: { ...vocabularyValue.value, notes: 'Notes réunies', example_fr: 'Mon école.' } };
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }, { value: { ...syncView, conflicts: 0 } }],
    'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [noteConflict] } }, { value: { kind: 'conflicts', data: [] } }],
    'sync_action:resolve': [{ value: resolution(noteConflict, merged) }] });
  await page.goto('/');
  await page.locator('.sync-sidebar button').click();
  await page.getByRole('button', { name: /école.*note-conflict/ }).click();
  await expect(page.getByRole('region', { name: '分支 1', exact: true })).toContainText('Je vais à l’école.');
  await expect(page.getByRole('region', { name: '分支 2', exact: true })).toContainText('L’école est grande.');
  const form = page.getByRole('group', { name: '合并内容', exact: true });
  await form.getByLabel('笔记', { exact: true }).fill('Notes réunies');
  await form.getByLabel('法语例句', { exact: true }).first().fill('Mon école.');
  await page.getByRole('button', { name: '保存合并内容', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '冲突已解决' })).toBeVisible();
  const request = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'resolve').at(-1)?.args?.action);
  expect(request).toEqual({ action: 'resolve', conflict_id: 'note-conflict', result: merged });
  await page.getByRole('button', { name: '笔记', exact: true }).click();
  await expect(page.locator('.sidebar nav button').nth(3)).toBeEnabled();
});

test('grammar question and answer conflicts merge through the saved grammar-card contract', async ({ page }) => {
  const conflict = { ...grammarConflict, conflict_id: 'grammar-card-conflict', branch_a: { op_ids: ['question-op-left'], value: { kind: 'grammar_card', value: { card_sync_id: '9'.repeat(32), question: 'Quand ?', answer: 'Avant.' } } },
    branch_b: { op_ids: ['question-op-right'], value: { kind: 'grammar_card', value: { card_sync_id: '9'.repeat(32), question: 'Pourquoi ?', answer: 'Après.' } } } } as const;
  const merged = { ...conflict.branch_a.value, value: { ...conflict.branch_a.value.value, question: 'Comment ?', answer: 'Ensemble.' } };
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }, { value: syncView }],
    'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [conflict] } }], 'sync_action:resolve': [{ value: resolution(conflict, merged) }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await page.getByRole('button', { name: /Quand.*grammar-card-conflict/ }).click();
  const form = page.getByRole('group', { name: '合并内容', exact: true });
  await form.getByLabel('问题', { exact: true }).fill('Comment ?'); await form.getByLabel('答案', { exact: true }).fill('Ensemble.');
  await page.getByRole('button', { name: '保存合并内容', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '冲突已解决' })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'resolve').at(-1)?.args?.action)).toEqual({ action: 'resolve', conflict_id: conflict.conflict_id, result: merged });
});

test('copying an example from the other branch retains its exact source and sense', async ({ page }) => {
  const example = { fr: 'Exemple distant.', zh: '远端例句。', sense: 2, source: { dictionary_id: null, dictionary: 'Fixture dictionary', lookup_key: 'école', version: '1', attribution: null, license: null, source_url: null, license_url: null, sha256: 'a'.repeat(64) } };
  const conflict = { ...noteConflict, branch_b: { ...noteConflict.branch_b, value: { ...vocabularyValue, value: { ...vocabularyValue.value, more_examples: [example] } } } };
  const merged = { ...vocabularyValue, value: { ...vocabularyValue.value, more_examples: [...vocabularyValue.value.more_examples, example] } };
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }, { value: syncView }],
    'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [conflict] } }], 'sync_action:resolve': [{ value: resolution(conflict, merged) }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await page.getByRole('button', { name: /école.*note-conflict/ }).click();
  await page.getByRole('region', { name: '分支 2', exact: true }).locator('.sync-example').filter({ hasText: 'Exemple distant.' }).getByRole('button', { name: '添加例句', exact: true }).click();
  await page.getByRole('button', { name: '保存合并内容', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '冲突已解决' })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'resolve').at(-1)?.args?.action)).toEqual({ action: 'resolve', conflict_id: conflict.conflict_id, result: merged });
});

test('category rename offers only its two proposed names and submits the first stable operation ID', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }, { value: syncView }],
    'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [categoryConflict] } }],
    'sync_action:resolve': [{ value: resolution(categoryConflict, categoryConflict.branch_b.value) }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await page.getByRole('button', { name: /Temps.*category-conflict/ }).click();
  await expect(page.locator('.sync-conflicts input, .sync-conflicts textarea')).toHaveCount(0);
  await expect(page.getByRole('region', { name: '分支 1', exact: true })).toContainText('Temps');
  const right = page.getByRole('region', { name: '分支 2', exact: true });
  await expect(right).toContainText('Verbes');
  await right.getByRole('button', { name: '保留此分支' }).click();
  await expect(page.getByRole('status').filter({ hasText: '冲突已解决' })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'resolve').at(-1)?.args?.action)).toEqual({ action: 'resolve', conflict_id: 'category-conflict', selected_op_id: 'rename-op-right' });
});

test('grammar merge preserves both saved comparisons and commits the edited title and body', async ({ page }) => {
  if (grammarConflict.branch_a.value.kind !== 'grammar') throw new Error('Expected grammar fixture');
  const merged = { ...grammarConflict.branch_a.value, value: { ...grammarConflict.branch_a.value.value, title: 'Temps réunis', body: 'Texte réuni' } };
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }, { value: syncView }],
    'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [grammarConflict] } }], 'sync_action:resolve': [{ value: resolution(grammarConflict, merged) }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await page.getByRole('button', { name: /Passé composé.*grammar-conflict/ }).click();
  const form = page.getByRole('group', { name: '合并内容', exact: true });
  await form.getByLabel('标题', { exact: true }).fill('Temps réunis'); await form.getByLabel('正文', { exact: true }).fill('Texte réuni');
  await page.getByRole('button', { name: '保存合并内容', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '冲突已解决' })).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'resolve').at(-1)?.args?.action)).toEqual({ action: 'resolve', conflict_id: 'grammar-conflict', result: merged });
});

test('resolution errors preserve edits and show the cause without claiming branches changed', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }],
    'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [noteConflict] } }], 'sync_action:resolve': [{ error: 'Conflict already resolved on another device' }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await page.getByRole('button', { name: /école.*note-conflict/ }).click();
  const notes = page.getByRole('group', { name: '合并内容', exact: true }).getByLabel('笔记', { exact: true });
  await notes.fill('Keep this draft'); await page.getByRole('button', { name: '保存合并内容', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'Conflict already resolved' })).toBeVisible();
  await expect(page.getByRole('alert').filter({ hasText: '冲突可能已被另一设备修改' })).toHaveCount(0);
  await expect(notes).toHaveValue('Keep this draft');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  const leave = page.getByRole('dialog'); await expect(leave).toBeVisible();
  await leave.getByRole('button', { name: '继续编辑', exact: true }).click();
  await expect(notes).toHaveValue('Keep this draft');
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await leave.getByRole('button', { name: '放弃修改', exact: true }).click();
  await page.getByRole('tab', { name: '云端同步（Google Drive）', exact: true }).click();
  await expect(page.getByRole('heading', { name: '云端同步（Google Drive）', exact: true })).toBeVisible();
});

test('card conflict displays saved ratings, phases and due dates and selects a stable history branch', async ({ page }) => {
  await nativeFixture(page, { sync_status: [{ value: { ...syncView, conflicts: 1 } }, { value: syncView }],
    'sync_action:conflicts': [{ value: { kind: 'conflicts', data: [cardConflict] } }, { value: { kind: 'conflicts', data: [] } }],
    'sync_action:card_history': [{ value: { kind: 'card_history', data: cardHistory } }],
    'sync_action:resolve': [{ value: resolution(cardConflict, cardConflict.branch_b.value, 'rating-op-right') }] });
  await page.goto('/'); await page.locator('.sync-sidebar button').click();
  await page.getByRole('button', { name: /card-conflict/ }).click();
  const left = page.getByRole('region', { name: '分支 1', exact: true }), right = page.getByRole('region', { name: '分支 2', exact: true });
  await expect(left).toContainText('良好'); await expect(left).toContainText('复习'); await expect(left).toContainText('2026/12/2');
  await expect(right).toContainText('重来'); await expect(right).toContainText('重新学习');
  await expect(page.getByRole('button', { name: '保存合并内容', exact: true })).toHaveCount(0);
  await right.getByRole('button', { name: '保留此分支', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '冲突已解决' })).toBeVisible();
  const request = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'sync_action' && (call.args?.action as { action: string }).action === 'resolve').at(-1)?.args?.action);
  expect(request).toEqual({ action: 'resolve', conflict_id: 'card-conflict', selected_op_id: 'rating-op-right' });
});
