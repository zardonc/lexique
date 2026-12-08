/* global process, window, Buffer, console */
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { rm, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { chooseInterface, openSettings } from './interface-controls.mjs';

const [resourcePath, binaryPath, destinationPath, scenario, archivePath] = process.argv.slice(2);
assert.ok(resourcePath && binaryPath && destinationPath && archivePath);
assert.ok(['online', 'local'].includes(scenario));
const destination = resolve(destinationPath), archive = resolve(archivePath);
const fixture = await native24Fixture(resourcePath, binaryPath, destination);
const report = { passed: false, scenario, checks: [], alerts: [] };
let page;
async function invoke(command, args = {}) {
  return page.evaluate(async ({ command, args }) => {
    try { return await window.__TAURI_INTERNALS__.invoke(command, args); }
    catch (error) { throw new Error(typeof error === 'string' ? error : JSON.stringify(error)); }
  }, { command, args });
}
async function picker(action, filename = '', filenameId = 0) {
  const child = spawn('pwsh', ['-NoProfile', '-File', resolve('e2e/native-input-helper.ps1'),
    '-Action', action, '-SourcePid', String(fixture.hostPid()), '-SourceExecutable', join(destination, 'Lexique.exe'),
    '-WaitMs', '4000', '-Text', filename, '-FilenameControlId', String(filenameId)], { windowsHide: true });
  fixture.ownHelper(child);
  let output = '', errors = '';
  child.stdout.on('data', bytes => { output += bytes.toString(); });
  child.stderr.on('data', bytes => { errors += bytes.toString(); });
  const code = await new Promise((done, reject) => { child.once('error', reject); child.once('exit', done); });
  assert.equal(code, 0, errors || output);
  return JSON.parse(output);
}
async function importZip(filename) {
  const observed = picker('picker-controls').catch(async error => {
    report.pickerWindows = await picker('picker-windows');
    throw error;
  }); observed.catch(() => {});
  const clicked = page.getByRole('button', { name: 'Import local ZIP', exact: true }).click({ noWaitAfter: true }); clicked.catch(() => {});
  const controls = await observed;
  const edits = controls.controls.filter(control => control.class === 'Edit' && control.id === 1148 && control.visible && control.enabled);
  assert.equal(edits.length, 1, JSON.stringify(controls));
  const selected = await picker(filename ? 'picker-select' : 'picker-cancel', filename, edits[0].id);
  await clicked;
  assert.equal(selected.disappeared, true);
}
try {
  // Remove only this fixture's bundled pack to exercise installation with the accepted Full binary.
  await rm(join(destination, 'speech'), { recursive: true, force: true });
  page = await fixture.start(); page.setDefaultTimeout(6000);
  await chooseInterface(page, 'locale', 'en');
  await openSettings(page, 'speech');
  assert.deepEqual(await invoke('speech_pack_status'), { installed: false, source: null, download_available: true });
  await expect(page.getByRole('button', { name: 'Download and install', exact: true })).toBeEnabled();
  await expect(page.getByRole('button', { name: 'Import local ZIP', exact: true })).toBeEnabled();
  if (scenario === 'local') {
    await importZip('');
    await expect(page.getByRole('button', { name: 'Import local ZIP', exact: true })).toBeEnabled();
    assert.equal((await invoke('speech_pack_status')).installed, false);
    const invalid = join(destination, 'invalid-speech.zip');
    await writeFile(invalid, 'invalid speech archive');
    await importZip(invalid);
    await expect(page.getByRole('alert')).toContainText('Speech pack checksum mismatch');
    assert.equal((await invoke('speech_pack_status')).installed, false);
    report.checks.push('Native picker cancellation and invalid ZIP preserve missing state; retry remains available');
    await importZip(archive);
  } else {
    await page.getByRole('button', { name: 'Download and install', exact: true }).click();
  }
  await expect(page.getByText('Installed — offline speech is available.', { exact: true })).toBeVisible({ timeout: 45_000 });
  assert.deepEqual(await invoke('speech_pack_status'), { installed: true, source: 'installed', download_available: true });
  await expect(page.getByRole('alert')).toHaveCount(0);
  report.checks.push(scenario === 'online' ? 'Production HTTPS download, pinned ZIP checksum and installation' : 'Native file picker, pinned local ZIP checksum and installation');
  for (const [text, language] of [['Bonjour', 'fr'], ['Hello', 'en']]) {
    const audio = await invoke('speech_preview', { text, language, voice: 'female' });
    const bytes = Buffer.from(audio.bytes);
    assert.equal(bytes.subarray(0, 4).toString(), 'OggS');
    assert.ok(bytes.includes(Buffer.from('OpusHead')));
  }
  report.checks.push('Installed resources produce real French and English Ogg Opus speech');
  await fixture.stop(); page = await fixture.start();
  assert.deepEqual(await invoke('speech_pack_status'), { installed: true, source: 'installed', download_available: true });
  report.checks.push('Installed resource status persists after native restart');
  report.passed = true;
} catch (error) {
  report.error = String(error);
  if (page && !page.isClosed()) report.alerts = await page.getByRole('alert').allTextContents();
  throw error;
} finally {
  await fixture.finish();
  await writeFile(join(destination, 'report.json'), JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report));
}
