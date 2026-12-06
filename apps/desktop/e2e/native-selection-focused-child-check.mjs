/* global process, window, document, console */
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';

const [resources, binary, destination] = process.argv.slice(2, 5).map(path => resolve(path));
const altOnly = process.argv[5] === 'Alt+D';
assert.ok(resources && binary && destination);
const app = await native24Fixture(resources, binary, destination);
const source = await native24Fixture(resources, binary, join(destination, 'source'));
const report = { passed: false, alerts: [], checks: [] };
let page;
let editor;
try {
  page = await app.start();
  const status = await page.evaluate(shortcut => window.__TAURI_INTERNALS__.invoke('selection_shortcut', { shortcut }), altOnly ? 'Alt+D' : 'Ctrl+Alt+Shift+F11');
  assert.equal(status.registered, true);
  const documentPage = await source.start();
  await documentPage.setContent('<!doctype html><title>Selection source fixture</title><button id="focus">Focus</button><p id="word">école</p>');
  const run = (action, pid = source.hostPid()) => spawnSync('pwsh', ['-NoProfile', '-File', resolve('e2e/native-input-helper.ps1'), '-Action', action,
    '-SourcePid', String(pid), '-Key', altOnly ? '68' : '122', ...(altOnly ? ['-AltOnly'] : ['-WithShift'])], { windowsHide: true, encoding: 'utf8', timeout: 10000 });
  const focused = run('focus'); assert.equal(focused.status, 0, focused.stderr);
  await documentPage.locator('#focus').click();
  await documentPage.locator('#word').evaluate(node => {
    const range = document.createRange(); range.selectNodeContents(node);
    window.getSelection().removeAllRanges(); window.getSelection().addRange(range);
  });
  await expect(documentPage.locator('#focus')).toBeFocused();
  const pressed = run('shortcut'); assert.equal(pressed.status, 0, pressed.stderr);
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('école', { timeout: 8000 });
  report.checks.push('focused child document selection');
  for (const text of ['être à l’école', 'é'.repeat(4999) + '😀fin']) {
    await documentPage.setContent('<!doctype html><textarea aria-label="source"></textarea>');
    const focused = run('focus'); assert.equal(focused.status, 0, focused.stderr);
    await documentPage.getByLabel('source').fill(text);
    await documentPage.getByLabel('source').evaluate(node => { node.focus(); node.setSelectionRange(0, node.value.length); });
    const pressed = run('shortcut'); assert.equal(pressed.status, 0, pressed.stderr);
    await expect(page.getByLabel('原文', { exact: true })).toHaveValue([...text].slice(0, 5000).join(''), { timeout: 8000 });
    report.checks.push(text.length < 50 ? 'focused editable selection' : '5000 Unicode character limit');
  }
  for (const [html, message] of [
    ['<input type="password" value="fixture">', 'Password fields are not read'],
    ['<button>Source without a selection</button>', '没有选中文字'],
  ]) {
    await documentPage.setContent('<!doctype html>' + html);
    const focused = run('focus'); assert.equal(focused.status, 0, focused.stderr);
    await documentPage.locator('input, button').click();
    const pressed = run('shortcut'); assert.equal(pressed.status, 0, pressed.stderr);
    await expect(page.getByRole('alert')).toContainText(message, { timeout: 8000 });
    assert.ok(!(await page.getByRole('alert').allTextContents()).join().includes('0x00000000'));
    report.checks.push(message);
  }
  editor = spawn('pwsh', ['-NoProfile', '-File', resolve('e2e/native-input-helper.ps1'), '-Action', 'editor',
    '-Title', 'Lexique focused-child regression editor', '-Text', '  école  '], { windowsHide: true, stdio: 'ignore' });
  app.ownHelper(editor);
  await delay(1500);
  assert.equal(editor.exitCode, null);
  const editorPressed = run('shortcut', editor.pid); assert.equal(editorPressed.status, 0, editorPressed.stderr);
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('  école  ', { timeout: 8000 });
  report.checks.push('Windows RichEdit text selection');
  const raw = page.getByLabel('原文', { exact: true });
  await raw.fill('école');
  const ownFocused = run('focus', app.hostPid()); assert.equal(ownFocused.status, 0, ownFocused.stderr);
  await raw.evaluate(node => { node.focus(); node.setSelectionRange(0, node.value.length); });
  const ownPressed = run('shortcut', app.hostPid()); assert.equal(ownPressed.status, 0, ownPressed.stderr);
  await expect(raw).toHaveValue('école', { timeout: 8000 });
  report.checks.push('selection within Lexique');
  report.passed = true;
} catch (error) {
  if (page && !page.isClosed()) report.alerts = await page.getByRole('alert').allTextContents();
  console.log(JSON.stringify(report));
  throw error;
} finally {
  await writeFile(join(destination, 'report.json'), JSON.stringify(report));
  if (editor?.exitCode === null) {
    const exited = once(editor, 'exit');
    spawnSync('taskkill.exe', ['/PID', String(editor.pid), '/T', '/F'], { windowsHide: true });
    await exited;
  }
  try { await source.finish(); } finally { await app.finish(); }
}
console.log(JSON.stringify(report));
