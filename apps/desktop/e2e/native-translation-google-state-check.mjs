/* global process, window */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';

assert.equal(process.argv.length, 5, 'Expected resources, native test host and new destination');
const [resources, binary, destination] = process.argv.slice(2).map((path) => resolve(path));
const previous = process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT;
process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT = 'http://127.0.0.1:9/translate_a/single';
let fixture, page;
const invoke = (command, args = {}) => page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
function picker(filename, filenameId) {
  const args = ['-NoProfile', '-NonInteractive', '-File', resolve('e2e/native-input-helper.ps1'), '-SourcePid', String(fixture.hostPid()), '-SourceExecutable', join(destination, 'Lexique.exe')];
  const run = (extra) => {
    const result = spawnSync('pwsh', [...args, ...extra], { windowsHide: true, encoding: 'utf8', timeout: 8000 });
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  };
  const controls = run(['-Action', 'picker-controls']);
  assert.equal(controls.pid, fixture.hostPid());
  assert.equal(controls.controls.filter((control) => control.class === 'Edit' && control.id === filenameId && control.visible && control.enabled).length, 1);
  const result = run(['-Action', 'picker-select', '-Text', filename, '-FilenameControlId', String(filenameId)]);
  assert.equal(result.dialog, controls.dialog); assert.equal(result.disappeared, true);
}
try {
  fixture = await native24Fixture(resources, binary, destination, ['translation_google::tests::native_translation_host', '--exact', '--ignored', '--nocapture']);
  page = await fixture.start();
  const initial = await invoke('translation_settings', { locale: 'en' });
  const backup = join(destination, 'google.lexique-backup');
  const exported = await invoke('backup_export_start');
  picker(backup, 1001);
  await expect.poll(async () => (await invoke('backup_operation_status', { operation: exported.operation })).state, { timeout: 10000 }).toBe('completed');
  const archive = spawnSync('python', ['-B', '-X', 'utf8', '-c', "import zipfile,json,sys; z=zipfile.ZipFile(sys.argv[1]); print(json.dumps({'entries':z.namelist(),'snapshot':json.loads(z.read('snapshot.json'))}))", backup], { windowsHide: true, encoding: 'utf8', timeout: 5000 });
  assert.equal(archive.status, 0, archive.stderr);
  assert.ok(!archive.stdout.includes('translation-preferences'));
  assert.ok(!archive.stdout.includes('service-credentials'));
  const preferences = { ...initial.preferences, active_provider: 'google', source_language: 'fr', target_language: 'zh-CN' };
  await invoke('translation_settings', { locale: 'en', preferences });
  await invoke('review_auto_enroll', { enabled: true });
  const preview = await invoke('backup_preview_start');
  picker(backup, 1148);
  await expect.poll(async () => (await invoke('backup_preview_status', { operation: preview.operation })).state, { timeout: 10000 }).toBe('preview_ready');
  page = await fixture.followRestart(() => invoke('backup_restore_start', { operation: preview.operation }));
  await expect.poll(async () => (await invoke('startup_status')).state, { timeout: 10000 }).toBe('ready');
  assert.equal(await invoke('review_auto_enroll'), false);
  const restored = await invoke('translation_settings', { locale: 'en' });
  assert.deepEqual(restored.preferences, preferences);
  assert.deepEqual(restored.keys, { deepl: 'missing', openai_compatible: 'missing' });
  const config = join(destination, 'Lexique-data/config/service-credentials.json');
  await assert.rejects(readFile(config), { code: 'ENOENT' });
  await invoke('translation_settings', { locale: 'en', preferences: { ...preferences, active_provider: 'disabled' } });
  const downgradable = await invoke('translation_settings', { locale: 'en' });
  assert.equal(downgradable.preferences.active_provider, 'disabled');
  await writeFile(join(destination, 'google-state-result.json'), JSON.stringify({ backupIsolation: true, restorePreservesGoogle: true, learningPreferencesRestored: true, zeroCredentialSlots: true, downgradeSelection: 'disabled', restored }, null, 2));
  await fixture.stop(true);
} finally {
  if (fixture) await fixture.finish();
  if (previous === undefined) delete process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT;
  else process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT = previous;
}
