/* global process, window, console */
import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { chooseInterface, openSettings } from './interface-controls.mjs';

assert.equal(process.argv.length, 5, 'Expected resource package, fresh binary and new destination');
const [resources, binary, destination] = process.argv.slice(2).map((path) => resolve(path));
const fixture = await native24Fixture(resources, binary, destination);
const evidence = { passed: false, checks: [] };
let page;
async function invoke(command, args = {}) {
  return page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
}
try {
  page = await fixture.start(); page.setDefaultTimeout(8000);
  assert.equal(await invoke('plugin:window|is_decorated', { label: 'main' }), false);
  const title = await page.locator('.titlebar-brand strong').boundingBox(), toggle = await page.locator('.nav-toggle').boundingBox();
  assert.ok(toggle.x + toggle.width < title.x);
  await page.getByRole('button', { name: '最大化窗口', exact: true }).click();
  assert.equal(await invoke('plugin:window|is_maximized', { label: 'main' }), true);
  await page.getByRole('button', { name: '还原窗口', exact: true }).click();
  assert.equal(await invoke('plugin:window|is_maximized', { label: 'main' }), false);
  await page.locator('.window-titlebar').dblclick({ position: { x: 300, y: 20 } });
  await expect(page.getByRole('button', { name: '还原窗口', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '还原窗口', exact: true }).click();
  await page.screenshot({ path: join(destination, 'native-titlebar.png'), animations: 'disabled' });
  evidence.checks.push('Integrated undecorated titlebar, left navigation toggle, maximize and native double-click restore');
  await openSettings(page, 'speech');
  const slider = page.getByRole('slider', { name: '朗读语速' });
  await expect(page.getByRole('button', { name: '保存语音偏好', exact: true })).toBeEnabled();
  await slider.focus(); await expect(slider).toBeFocused(); await slider.press('End');
  await expect(slider).toHaveAttribute('aria-valuenow', '240');
  await page.getByRole('button', { name: '保存语音偏好', exact: true }).click();
  await expect(page.getByText('语音偏好已保存。', { exact: true })).toBeVisible();
  assert.deepEqual(await invoke('speech_preferences'), { voice: 'female', wpm: 240 });
  await chooseInterface(page, 'locale', 'en'); await chooseInterface(page, 'theme', 'gray_eink');
  assert.deepEqual(await invoke('interface_preferences'), { locale: 'en', theme: 'gray_eink' });
  evidence.checks.push('Native WPM and interface preferences saved through UI');
  const request = { operation: 'ui-batch4-native-note', headword: 'école', notes: 'Original native note',
    example_fr: '', example_zh: '', example_sense: null, more_examples: [], id: null, revision: null };
  const saved = await invoke('vocabulary_save', { request }); assert.equal(saved.outcome, 'created');
  await page.locator('.sidebar [data-page="2"]').click();
  await page.locator('.vocabulary-list button').filter({ hasText: 'école' }).click();
  await page.getByLabel('Personal notes', { exact: true }).fill('Saved through the new leave dialog');
  const settings = page.locator('.sidebar [data-page="7"]'); await settings.click();
  const dialog = page.getByRole('dialog', { name: 'You have unsaved changes', exact: true });
  await expect(dialog.getByRole('button', { name: 'Keep editing', exact: true })).toBeFocused();
  await page.keyboard.press('Escape'); await expect(dialog).toHaveCount(0); await expect(settings).toBeFocused();
  assert.equal((await invoke('vocabulary_list', { query: '', sort: 'updated-desc' }))[0].notes, request.notes);
  await page.getByRole('button', { name: 'Close window', exact: true }).click();
  await expect(dialog).toBeVisible(); await page.keyboard.press('Escape'); await expect(dialog).toHaveCount(0);
  assert.equal((await invoke('vocabulary_list', { query: '', sort: 'updated-desc' }))[0].notes, request.notes);
  evidence.checks.push('Custom close button retained the native unsaved-note guard');
  await settings.press('Enter'); await dialog.getByRole('button', { name: 'Save and leave', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const records = await invoke('vocabulary_list', { query: '', sort: 'updated-desc' });
  assert.equal(records.length, 1); assert.equal(records[0].notes, 'Saved through the new leave dialog');
  evidence.checks.push('Escape retained native data; explicit save persisted the draft');
  await page.screenshot({ path: join(destination, 'native-settings.png'), fullPage: true, animations: 'disabled' });
  await fixture.stop(true); page = await fixture.start();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'gray_eink');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  assert.deepEqual(await invoke('speech_preferences'), { voice: 'female', wpm: 240 });
  assert.deepEqual(await invoke('vocabulary_list', { query: '', sort: 'updated-desc' }), records);
  evidence.checks.push('Native restart retained preferences and the complete saved record');
  await page.getByRole('button', { name: 'Minimize window', exact: true }).click();
  assert.equal(await invoke('plugin:window|is_minimized', { label: 'main' }), true);
  evidence.checks.push('Custom minimize button minimized the native window');
  await fixture.stop(true);
  evidence.passed = true;
} catch (error) {
  evidence.error = String(error);
  if (page && !page.isClosed()) await page.screenshot({ path: join(destination, 'failure.png') }).catch(() => {});
  throw error;
} finally {
  await writeFile(join(destination, 'results.json'), JSON.stringify(evidence, null, 2));
  await fixture.finish();
}
console.log(JSON.stringify(evidence));
