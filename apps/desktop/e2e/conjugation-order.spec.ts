import { chooseInterface } from './interface-controls';
import { expect, test } from '@playwright/test';
import { nativeFixtureSetup } from './native-fixture';
import coloring from './fixtures/conjugation-coloring.json' with { type: 'json' };
import simple from './fixtures/conjugation.json' with { type: 'json' };
import defaultOrder from './fixtures/conjugation-order.json' with { type: 'json' };

test.beforeEach(async ({ page }) => {
  await nativeFixtureSetup(page, ({ tables, order }) => {
    function preferences(choice?: { mode: string }) {
      if (choice) localStorage.setItem('conjugation-mode', choice.mode);
      return { mode: localStorage.getItem('conjugation-mode') ?? 'ending' };
    }
    function blockOrder(choice?: string[]) {
      const failure = localStorage.getItem('conjugation-order-failure');
      if (choice) {
        if (failure === 'write') throw 'Block order storage is read-only';
        if (failure === 'mismatch') return order;
        localStorage.setItem('conjugation-order', JSON.stringify(choice));
      } else if (failure === 'read') throw 'Saved block order is unreadable';
      const saved = localStorage.getItem('conjugation-order');
      return saved ? JSON.parse(saved) : order;
    }
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string,
      args?: { key?: string; order?: string[]; preferences?: { mode: string } }) => Promise<unknown> };
    native.invoke = async (command: string,
      args?: { key?: string; order?: string[]; preferences?: { mode: string } }) => {
      const systemReplies = { runtime_status: () => ({ version: '0.1.0', schemaVersion: 17, storage: 'sqlite', audioMigration: { pending: 0, failed: 0 } }),
        interface_preferences: () => Reflect.get(args ?? {}, 'preferences') ?? { locale: 'zh', theme: 'neo_ink' } }; if (Object.hasOwn(systemReplies, command)) return Reflect.get(systemReplies, command)();
      if (command === 'conjugation_preferences') return preferences(args?.preferences);
      if (command === 'conjugation_block_order') return blockOrder(args?.order);
      const table = tables[args?.key as keyof typeof tables];
      return command === 'conjugation_lookup' ? { match_kind: 'exact', query: args?.key, tables: table ? [table] : [] } : null;
    };
  }, { tables: { 'nous avions lavé': coloring.laver,
    falloir: { ...simple.falloir.tables[0], verb: { ...simple.falloir.tables[0].verb, blocks: { Y: 'not_applicable' } } },
  }, order: defaultOrder });
  await page.goto('/'); await chooseInterface(page, 'locale', 'en');
  await page.getByRole('button', { name: 'Conjugation', exact: true }).click();
});


test('keyboard reordering fills the vacated position, persists and resets without changing coloring', async ({ page }) => {
  const input = page.locator('.command-bar input');
  await input.fill('nous avions lavé'); await input.press('Enter');
  await page.getByRole('button', { name: 'Off', exact: true }).click();
  const controls = page.locator('.conjugation-order');
  await controls.locator('summary').click();
  const later = controls.locator('[data-order-tense="PQP"]').getByRole('button', { name: /^Move later:/ });
  await later.focus(); await later.press('Space');
  const reordered = [...defaultOrder]; reordered.splice(6, 1); reordered.splice(7, 0, 'PQP');
  const blocks = page.locator('.conjugation-block');
  await expect(blocks.nth(7)).toHaveAttribute('data-tense', 'PQP');
  expect(await blocks.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('data-tense')))).toEqual(reordered);
  await expect(later).toBeFocused();
  await expect(page.locator('[data-tense="PQP"] .conjugation-expression[data-matched="true"] .conjugation-colored')).toHaveCount(0);
  await input.fill('falloir'); await input.press('Enter');
  await expect(page.locator('[data-tense="Y"]')).toContainText('Not applicable (verified)');
  expect(await blocks.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('data-tense')))).toEqual(reordered);
  await page.reload(); await chooseInterface(page, 'locale', 'en');
  await page.getByRole('button', { name: 'Conjugation', exact: true }).click();
  await input.fill('nous avions lavé'); await input.press('Enter');
  await expect(blocks.nth(7)).toHaveAttribute('data-tense', 'PQP');
  await controls.locator('summary').click();
  await controls.getByRole('button', { name: 'Reset block order', exact: true }).click();
  await expect(blocks.nth(6)).toHaveAttribute('data-tense', 'PQP');
  expect(await blocks.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('data-tense')))).toEqual(defaultOrder);
  await expect(page.getByRole('button', { name: 'Off', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(controls.locator('li').first().getByRole('button', { name: /^Move earlier:/ })).toBeDisabled();
  await expect(controls.locator('li').last().getByRole('button', { name: /^Move later:/ })).toBeDisabled();
});

test('failed and mismatched writes preserve the table order and allow a successful retry', async ({ page }) => {
  await page.locator('.command-bar input').fill('nous avions lavé'); await page.locator('.command-conjugation').click();
  const controls = page.locator('.conjugation-order');
  await controls.locator('summary').click();
  const move = controls.locator('[data-order-tense="PQP"]').getByRole('button', { name: /^Move later:/ });
  for (const [failure, message] of [['write', 'read-only'], ['mismatch', 'differs from the request']]) {
    await page.evaluate((value) => localStorage.setItem('conjugation-order-failure', value), failure);
    await move.click();
    await expect(controls.getByRole('alert')).toContainText(message);
    await expect(page.locator('.conjugation-block').nth(6)).toHaveAttribute('data-tense', 'PQP');
  }
  await page.evaluate(() => localStorage.removeItem('conjugation-order-failure'));
  await move.click();
  await expect(controls.getByRole('alert')).toHaveCount(0);
  await expect(page.locator('.conjugation-block').nth(7)).toHaveAttribute('data-tense', 'PQP');
});

test('malformed saved orders require repair and recover', async ({ page }) => {
  for (const saved of ['not-json', JSON.stringify(defaultOrder.slice(1)), JSON.stringify([...defaultOrder.slice(0, -1), 'P']), JSON.stringify([...defaultOrder.slice(0, -1), 'unknown'])]) {
    await page.evaluate((value) => localStorage.setItem('conjugation-order', value), saved);
    await page.reload(); await chooseInterface(page, 'locale', 'en');
    await page.getByRole('button', { name: 'Conjugation', exact: true }).click();
    const controls = page.locator('.conjugation-order');
    await expect(controls.getByRole('alert')).toContainText('Block order failed');
    await controls.locator('summary').click();
    await expect(controls.getByRole('button', { name: 'Reset block order', exact: true })).toBeDisabled();
    await page.evaluate((order) => localStorage.setItem('conjugation-order', JSON.stringify(order)), defaultOrder);
    await controls.getByRole('button', { name: 'Reload block order', exact: true }).click();
    await expect(controls.getByRole('alert')).toHaveCount(0);
    await expect(controls.getByRole('button', { name: 'Reset block order', exact: true })).toBeEnabled();
  }
});

test('mood filtering covers every tense once and respects the saved order', async ({ page }) => {
  await page.locator('.command-bar input').fill('nous avions lavé'); await page.locator('.command-conjugation').click();
  await expect(page.locator('.conjugation-block')).toHaveCount(23);
  const groups = { indicatif: ['P', 'PC', 'I', 'F', 'PQP', 'J', 'PA', 'FA'], conditionnel: ['C', 'CP'],
    subjonctif: ['S', 'SP', 'T', 'SQP'], imperatif: ['Y', 'YP'], infinitif: ['W', 'WP'], participe: ['G', 'K', 'KP'], gerondif: ['GP', 'GPP'] };
  for (const [mood, codes] of Object.entries(groups)) {
    await page.getByLabel('Verb mood', { exact: true }).selectOption(mood);
    expect(await page.locator('.conjugation-block').evaluateAll((nodes) => nodes.map((node) => node.getAttribute('data-tense')))).toEqual(codes);
  }
  await page.getByLabel('Verb mood', { exact: true }).selectOption('all');
  await expect(page.locator('.conjugation-block')).toHaveCount(23);
});

test('opening block order keeps the mood selector in place', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  for (const width of [1366, 900, 676]) {
    await page.setViewportSize({ width, height: 768 });
    const mood = page.getByLabel('Verb mood', { exact: true });
    const summary = page.locator('.conjugation-order summary');
    const before = await mood.boundingBox();
    expect(before).not.toBeNull();
    await summary.click();
    await expect(page.locator('.conjugation-order-panel')).toBeVisible();
    const after = await mood.boundingBox();
    expect(after).not.toBeNull();
    expect(after!.x, `mood x at ${width}px`).toBeCloseTo(before!.x, 0);
    expect(after!.y, `mood y at ${width}px`).toBeCloseTo(before!.y, 0);
    await mood.selectOption('subjonctif');
    await expect(mood).toHaveValue('subjonctif');
    await expect(page.locator('.conjugation-order details')).toHaveAttribute('open', '');
    await summary.click();
    const closed = await mood.boundingBox();
    expect(closed).not.toBeNull();
    expect(closed!.y).toBeCloseTo(before!.y, 0);
  }
});
