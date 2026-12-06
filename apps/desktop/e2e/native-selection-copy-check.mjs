/* global process, window, console */
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';

const [resources, binary, notepad, destination] = process.argv.slice(2).map(path => resolve(path));
const app = await native24Fixture(resources, binary, destination);
const report = { passed: false, checks: [], alerts: [] };
let source, page;
try {
  page = await app.start();
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const settings = join(destination, 'notepad-settings');
  const file = join(destination, 'selection.txt');
  await mkdir(settings);
  await writeFile(file, 'bonjour');
  source = spawn(notepad, ['-multiInst', '-nosession', '-noPlugin', '-ro', `-settingsDir=${settings}`, file], { windowsHide: true });
  app.ownHelper(source);
  await delay(700);
  const run = (action, altOnly = false) => {
    const result = spawnSync('pwsh', ['-NoProfile', '-File', resolve('e2e/native-input-helper.ps1'), '-Action', action,
      '-SourcePid', String(source.pid), '-Key', '68', ...(altOnly ? ['-AltOnly'] : ['-WithShift'])],
    { windowsHide: true, encoding: 'utf8', timeout: 10000 });
    assert.equal(result.status, 0, result.stderr);
  };
  for (const shortcut of ['Alt+D', 'Ctrl+Alt+Shift+D']) {
    const status = await page.evaluate(shortcut => window.__TAURI_INTERNALS__.invoke('selection_shortcut', { shortcut }), shortcut);
    assert.equal(status.registered, true);
    await page.getByLabel('原文', { exact: true }).fill('waiting for capture');
    const clipboard = spawnSync('pwsh', ['-NoProfile', '-Command', "Set-Clipboard 'older unrelated fixture text'"], { windowsHide: true, encoding: 'utf8', timeout: 10000 });
    assert.equal(clipboard.status, 0, clipboard.stderr);
    run('select-all');
    run('shortcut', shortcut === 'Alt+D');
    await expect(page.getByLabel('原文', { exact: true })).toHaveValue('bonjour', { timeout: 8000 });
    const retained = spawnSync('pwsh', ['-NoProfile', '-Command', "if ((Get-Clipboard -Raw) -ne 'bonjour') { throw 'Clipboard did not retain captured selection' }"], { windowsHide: true, encoding: 'utf8', timeout: 10000 });
    assert.equal(retained.status, 0, retained.stderr);
    report.checks.push(`${shortcut}: Notepad++ copy capture and clipboard retention`);
  }
  report.passed = true;
} catch (error) {
  if (page && !page.isClosed()) report.alerts = await page.getByRole('alert').allTextContents();
  console.log(JSON.stringify(report));
  throw error;
} finally {
  if (source?.exitCode === null) {
    const exited = once(source, 'exit');
    source.kill();
    await exited;
  }
  try { await writeFile(join(destination, 'report.json'), JSON.stringify(report)); }
  finally { await app.finish(); }
}
console.log(JSON.stringify(report));
