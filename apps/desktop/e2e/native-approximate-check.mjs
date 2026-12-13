/* global process, window, setTimeout, clearTimeout */
import assert from 'node:assert/strict';
import { cp, stat, writeFile } from 'node:fs/promises';
import { basename, dirname, join, resolve } from 'node:path';
import { spawn } from 'node:child_process';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { openSettings } from './interface-controls.mjs';
import { inspectPackage } from './native-backup-state.mjs';

const [mode, resources, binary, destinationPath, ...inputs] = process.argv.slice(2);
assert.ok(['behavior', 'backup'].includes(mode) && resources && binary && destinationPath);
const fixture = await native24Fixture(resolve(resources), resolve(binary), resolve(destinationPath));
const { destination } = fixture;
for (const name of ['conjugation', 'frequency']) await cp(join(dirname(resolve(binary)), name), join(destination, name), { recursive: true });
const evidence = { mode, platform: process.platform, passed: false, checks: [] };
let page;
const invoke = (command, args = {}) => page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
async function start() { page = await fixture.start(); page.setDefaultTimeout(8000); await expect(page.locator('.sidebar')).toBeVisible(); }
async function search(key) {
  await page.locator('.sidebar [data-page="0"]').click();
  await page.locator('#dictionary-key').fill(key); await page.locator('#dictionary-key').press('Enter');
  await expect(page.getByRole('tab', { selected: true })).toBeVisible();
}
async function importFiles(paths) {
  await openSettings(page, 'dictionaries');
  const added = [];
  for (const path of paths) {
    const before = await invoke('dictionary_settings');
    const cdp = await page.context().newCDPSession(page);
    const { root } = await cdp.send('DOM.getDocument');
    const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: '#dictionary-import' });
    await cdp.send('DOM.setFileInputFiles', { nodeId, files: [resolve(path)] });
    await cdp.detach();
    await expect(page.getByRole('button', { name: `向前移动: ${basename(path)}`, exact: true })).toBeVisible();
    await expect(page.locator('#dictionary-import')).toBeEnabled();
    const catalog = await invoke('dictionary_settings');
    const source = catalog.find(item => !before.some(previous => previous.id === item.id));
    assert.ok(source); added.push({ ...source, input: resolve(path), bytes: (await stat(path)).size });
  }
  return added;
}
async function behavior() {
  assert.deepEqual(await invoke('dictionary_recent_lookups'), []);
  await expect(page.locator('.lookup-aside .recent-lookups')).toContainText('还没有最近查询记录。');
  const sources = await importFiles(inputs);
  assert.ok(sources.length > 0, 'Use an actual custom MDX');
  const canonical = sources.find(source => basename(source.input) === 'canonical-source-key.mdx');
  if (canonical) {
    for (const key of ['école', 'e\u0301cole']) {
      for (const allow_approximate of [true, false]) {
        const result = await invoke('dictionary_lookup', { key, dictionary_id: canonical.id, allow_approximate });
        assert.equal(result.match_kind, 'exact'); assert.deepEqual(result.approximate_candidates, []);
        assert.equal(result.entries.length, 2);
        assert.ok(result.entries.every(entry => entry.key === 'e\u0301cole'));
      }
    }
    const strict = await invoke('dictionary_lookup', { key: 'ecole', dictionary_id: canonical.id, allow_approximate: false });
    assert.equal(strict.entries.length, 0);
    evidence.checks.push('NFC queries match decomposed MDX keys exactly without widening strict identity');
  }
  for (const id of ['builtin-core', 'builtin', 'builtin-fra-eng', sources[0].id]) {
    const exact = await invoke('dictionary_lookup', { key: 'être', dictionary_id: id });
    const approximate = await invoke('dictionary_lookup', { key: 'ETRE', dictionary_id: id });
    assert.equal(exact.match_kind, 'exact'); assert.ok(exact.entries.length > 0);
    assert.equal(approximate.match_kind, 'approximate'); assert.ok(approximate.entries.length > 0);
    assert.ok(approximate.approximate_candidates.includes('être'));
    const strict = await invoke('dictionary_lookup', { key: 'ETRE', dictionary_id: id, allow_approximate: false });
    assert.equal(strict.entries.length, 0);
    evidence.checks.push(`Exact-first and strict boundary: ${id}`);
  }
  const words = ['a', 'à', 'été', 'être', 'école'];
  const request = headword => ({ operation: `native253-save-${words.indexOf(headword)}`, headword, notes: `Note conservée: ${headword}`, example_fr: '', example_zh: '', example_sense: null, more_examples: [], category_ids: [], id: null, revision: null });
  await assert.rejects(invoke('vocabulary_save', { request: request('ETRE'), dictionary_id: 'builtin' }), /Headword is not in the verified dictionary/);
  let firstRecord;
  for (const headword of words) {
    const saved = await invoke('vocabulary_save', { request: request(headword), dictionary_id: 'builtin-core' });
    assert.equal(saved.record.headword, headword);
    firstRecord ??= saved.record;
  }
  const cards = await invoke('review_add', { vocabularyId: firstRecord.id });
  const card = cards.find(item => item.kind === 'recognition'); assert.ok(card);
  const rated = await invoke('review_rate', { request: { operation: 'native253-rating', card_id: card.id, expected_revision: 0, rating: 'good', timezone: 'UTC' } });
  assert.equal(rated.status, 'committed');
  assert.equal((await invoke('vocabulary_find', { headword: 'e\u0301te\u0301' })).headword, 'été');
  const original = await invoke('dictionary_settings');
  await invoke('dictionary_settings', { order: ['builtin-core', ...original.filter(item => item.id !== 'builtin-core').map(item => item.id)] });
  await search('ETRE'); await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('.recent-lookups li button').first()).toHaveText('être');
  await page.locator('#dictionary-key').fill('unsubmitted native253 input');
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await page.locator('#dictionary-key').fill('ETRE');
  await page.locator('.sidebar [data-page="7"]').click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
  await page.locator('.sidebar [data-page="0"]').click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
  await search('ETRE');
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await page.getByRole('tab', { name: 'FreeDict fra-eng 0.4.1', exact: true }).click();
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await page.getByRole('tab', { name: original.find(item => item.id === 'builtin-core').title, exact: true }).click();
  await expect(page.locator('#dictionary-key')).toHaveValue('ETRE');
  await search('peche');
  await expect(page.locator('.dictionary-candidates')).toBeVisible();
  await page.locator('.dictionary-candidates').getByRole('button', { name: 'pêche', exact: true }).click();
  await expect(page.locator('#dictionary-key')).toHaveValue('peche');
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('.recent-lookups li button').first()).toHaveText('pêche');
  await search('être'); await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
  await page.getByRole('button', { name: '查看现有记录', exact: true }).click();
  await page.getByLabel('独立笔记', { exact: true }).fill('unsaved native253 note');
  await page.locator('.recent-lookups').getByRole('button', { name: 'pêche', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: '继续编辑', exact: true }).click();
  await expect(page.getByLabel('独立笔记', { exact: true })).toHaveValue('unsaved native253 note');
  await page.locator('.recent-lookups').getByRole('button', { name: 'pêche', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: '放弃修改', exact: true }).click();
  await expect(page.locator('.recent-lookups li button').first()).toHaveText('pêche');
  const historyBeforeConjugation = await invoke('dictionary_recent_lookups');
  await page.locator('.sidebar [data-page="1"]').click();
  await page.locator('#conjugation-key').fill("j'ai aime"); await page.locator('#conjugation-key').press('Enter');
  await expect(page.locator('.command-bar .approximate-result')).toHaveText('近似结果');
  await expect(page.locator('.conjugation-cell[data-matched=true]').first()).toContainText('近似匹配');
  assert.deepEqual(await invoke('dictionary_recent_lookups'), historyBeforeConjugation);
  const apostrophe = await invoke('conjugation_lookup', { key: "j'ai" }); assert.equal(apostrophe.match_kind, 'exact');
  await search('etait'); await page.getByRole('button', { name: '查询原形：être', exact: true }).click();
  await expect(page.locator('#dictionary-key')).toHaveValue('être');
  await page.locator('.dictionary-conjugation button').first().click();
  await expect(page.locator('.conjugation-table h3')).toHaveText('être');
  evidence.checks.push('Candidate/input/history, draft protection, global prompt transitions, conjugation cells and D3 exact lemma link');
  for (const key of ['un', 'deux', 'trois', 'quatre', 'cinq', 'six', 'sept', 'huit', 'neuf', 'dix', 'onze', 'e\u0301cole']) {
    await search(key); await expect(page.locator('.recent-lookups li button').first()).toHaveText(key.normalize('NFC'));
  }
  const history = await invoke('dictionary_recent_lookups'); assert.equal(history.length, 10); assert.equal(new Set(history).size, 10);
  await search('native253-no-match'); await expect(page.locator('.dictionary-entry')).toHaveCount(0);
  await expect(page.locator('.command-bar .approximate-result')).toHaveCount(0);
  assert.deepEqual(await invoke('dictionary_recent_lookups'), history);
  await page.screenshot({ path: join(destination, 'native-history.png') });
  await fixture.stop(true); await start();
  assert.deepEqual(await invoke('dictionary_recent_lookups'), history);
  await expect(page.locator('.recent-lookups li button')).toHaveText(history);
  for (const headword of ['a', 'à', 'été', 'être', 'école']) assert.equal((await invoke('vocabulary_find', { headword })).headword, headword);
  evidence.history = history; evidence.checks.push('Main-window permission, at most ten deduplicated canonical headwords, native restart and strict learning identities');
}
function helper(action, filename, filenameId) {
  const args = ['-NoProfile', '-NonInteractive', '-File', resolve('e2e/native-input-helper.ps1'), '-Action', action,
    '-SourcePid', String(fixture.hostPid()), '-SourceExecutable', join(destination, 'Lexique.exe'), '-WaitMs', '4000'];
  if (filename) args.push('-Text', filename, '-FilenameControlId', String(filenameId));
  const child = spawn('pwsh', args, { windowsHide: true }); fixture.ownHelper(child);
  let stdout = '', stderr = '';
  child.stdout.on('data', bytes => { stdout += bytes.toString(); }); child.stderr.on('data', bytes => { stderr += bytes.toString(); });
  const timer = setTimeout(() => child.kill(), 8000);
  return new Promise((done, reject) => {
    child.once('error', reject); child.once('exit', code => {
      clearTimeout(timer);
      if (code !== 0) reject(new Error(`Owned picker ${action}: ${stderr}`));
      else { try { done(JSON.parse(stdout)); } catch (error) { reject(error); } }
    });
  });
}
async function picker(button, filename, filenameId) {
  const observed = helper('picker-controls'); observed.catch(() => {});
  const clicked = page.getByRole('button', { name: button, exact: true }).click({ noWaitAfter: true }); clicked.catch(() => {});
  const controls = await observed;
  assert.equal(controls.pid, fixture.hostPid()); assert.equal(controls.class, '#32770');
  assert.equal(controls.controls.filter(control => control.class === 'Edit' && control.id === filenameId && control.visible && control.enabled).length, 1);
  const result = await helper('picker-select', filename, filenameId); await clicked;
  assert.equal(result.disappeared, true); assert.equal(result.filename, filename);
}
async function backup() {
  const request = { operation: 'native253-backup-save', headword: 'été', notes: 'Original native backup note', example_fr: '', example_zh: '', example_sense: null, more_examples: [], category_ids: [], id: null, revision: null };
  const saved = await invoke('vocabulary_save', { request, dictionary_id: 'builtin' });
  await invoke('dictionary_recent_lookups', { headword: 'école' });
  await invoke('interface_preferences', { preferences: { locale: 'en', theme: 'neo_ink' } });
  await fixture.stop(true); await start();
  await openSettings(page, 'backup');
  await page.evaluate(async () => {
    window.native253Backup = [];
    for (const event of ['lexique-backup-progress', 'lexique-backup-preview-progress']) await window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event, target: { kind: 'Any' },
      handler: window.__TAURI_INTERNALS__.transformCallback(value => window.native253Backup.push({ event, payload: value.payload }), false) });
  });
  const latest = event => page.evaluate(event => window.native253Backup.filter(item => item.event === event).at(-1)?.payload, event);
  const filename = join(destination, 'native253.lexique-backup');
  await picker('Create backup', filename, 1001);
  await expect.poll(async () => (await latest('lexique-backup-progress'))?.operation).toBeTruthy();
  const operation = (await latest('lexique-backup-progress')).operation;
  await expect.poll(async () => (await invoke('backup_operation_status', { operation })).state, { timeout: 10000 }).toBe('completed');
  const content = inspectPackage(destination, filename);
  assert.equal(content.snapshot.records[0].headword, 'été');
  assert.ok(!JSON.stringify(content.snapshot).includes('dictionary-recent-lookups'));
  await invoke('dictionary_recent_lookups', { headword: 'être' });
  const history = await invoke('dictionary_recent_lookups');
  await invoke('vocabulary_save', { request: { ...request, operation: 'native253-backup-edit', id: saved.record.id, revision: saved.record.revision, notes: 'Changed after backup' }, dictionary_id: 'builtin' });
  await picker('Choose backup', filename, 1148);
  await expect.poll(async () => (await latest('lexique-backup-preview-progress'))?.operation).toBeTruthy();
  const preview = (await latest('lexique-backup-preview-progress')).operation;
  await expect.poll(async () => (await invoke('backup_preview_status', { operation: preview })).state, { timeout: 10000 }).toBe('preview_ready');
  await page.getByRole('button', { name: 'Restore the whole backup', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Confirm whole-backup restore', exact: true });
  await dialog.getByRole('checkbox').check();
  page = await fixture.followRestart(() => dialog.getByRole('button', { name: 'Confirm and restore', exact: true }).click());
  await expect.poll(async () => (await invoke('startup_status')).state, { timeout: 10000 }).toBe('ready');
  const restored = await invoke('vocabulary_find', { headword: 'e\u0301te\u0301' });
  assert.equal(restored.id, saved.record.id); assert.equal(restored.headword, 'été'); assert.equal(restored.notes, request.notes);
  assert.deepEqual(await invoke('dictionary_recent_lookups'), history, 'Whole native backup restore preserves destination history');
  const replayed = await invoke('vocabulary_save', { request, dictionary_id: 'builtin' }); assert.equal(replayed.record.id, saved.record.id);
  evidence.checks.push('Actual native backup picker/export/preview/restore/restart, NFC identity and saved-operation replay');
  evidence.history = history; evidence.backup = filename;
}
try {
  await start();
  if (mode === 'behavior') await behavior();
  else await backup();
  evidence.passed = true; await fixture.stop(true);
} finally {
  await writeFile(join(destination, 'approximate-results.json'), JSON.stringify(evidence, null, 2));
  await fixture.finish();
}
