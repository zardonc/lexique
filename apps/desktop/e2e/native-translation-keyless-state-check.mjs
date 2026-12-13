/* global process, window */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { compareLearning, inspectPackage, readState } from './native-backup-state.mjs';

assert.equal(process.argv.length, 6, 'Expected resources, native test host, new destination and provider');
const [resources, binary, destination] = process.argv.slice(2, 5).map((path) => resolve(path));
const provider = process.argv[5];
assert.ok(['google', 'microsoft'].includes(provider));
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
  page = await fixture.start(); page.setDefaultTimeout(8000);
  const initial = await invoke('translation_settings', { locale: 'zh' });
  await invoke('review_settings', { settings: { retention_percent: 90, new_limit: 20, review_limit: 200, new_cards_ignore_review_limit: false } });
  await invoke('review_auto_enroll', { enabled: false });
  await invoke('speech_preferences', { preferences: { voice: 'female', wpm: 180 } });
  await invoke('interface_preferences', { preferences: { locale: 'zh', theme: 'neo_ink' } });
  await invoke('conjugation_preferences', { preferences: { mode: 'ending' } });
  await invoke('conjugation_block_order', { order: await invoke('conjugation_block_order') });
  await invoke('vocabulary_sort', { sort: 'updated-desc' });
  const dictionaries = await invoke('dictionary_settings');
  await invoke('dictionary_settings', { order: dictionaries.map((dictionary) => dictionary.id) });
  const saves = [];
  for (const [index, headword] of ['école', 'apprendre'].entries()) {
    const request = { operation: `native259-save-${index}`, headword, notes: `Note conservée: ${headword}`, example_fr: 'Je vais à l’école.', example_zh: '我去学校。', example_sense: 0, more_examples: [], id: null, revision: null };
    const result = await invoke('vocabulary_save', { request });
    assert.equal(result.outcome, 'created'); saves.push({ request, result });
  }
  const id = saves[0].result.record.id;
  await invoke('review_add_batch', { request: { operation: 'native259-cards', vocabulary_ids: [id] } });
  const card = (await invoke('review_cards', { vocabularyId: id })).find((card) => card.kind === 'recognition');
  assert.ok(card);
  await invoke('review_queue', { timezone: 'UTC', skipped: [] });
  const progress = await invoke('review_progress', { cardId: card.id });
  const rated = await invoke('review_rate', { request: { operation: 'native259-rating', card_id: card.id, expected_revision: progress.revision, rating: 'good', timezone: 'UTC' } });
  assert.equal(rated.status, 'committed');
  const expected = readState(destination);
  assert.equal(expected.records.length, 2); assert.equal(expected.cards.length, 2); assert.equal(expected.ratings.length, 1);
  const restoreExpected = { ...expected, preferences: [...expected.preferences.filter((entry) => entry.key !== 'review-auto-enroll'), { key: 'review-auto-enroll', value: false }].sort((left, right) => left.key.localeCompare(right.key)) };
  const backup = join(destination, `${provider}.lexique-backup`);
  const exported = await invoke('backup_export_start'); picker(backup, 1001);
  await expect.poll(async () => (await invoke('backup_operation_status', { operation: exported.operation })).state, { timeout: 10000 }).toBe('completed');
  const archive = inspectPackage(destination, backup);
  assert.ok(!JSON.stringify(archive).includes('translation-preferences'));
  assert.ok(!JSON.stringify(archive).includes('service-credentials'));
  const preferences = { ...initial.preferences, active_provider: provider, source_language: 'fr', target_language: 'zh-CN', deepl: { tier: 'pro' }, openai_compatible: { base_url: 'https://example.com/v1', model: 'native259-preserved' } };
  await invoke('translation_settings', { locale: 'zh', preferences });
  compareLearning(readState(destination), expected);
  await invoke('review_auto_enroll', { enabled: true });
  const first = await invoke('vocabulary_find', { headword: 'école' });
  await invoke('vocabulary_save', { request: { ...saves[0].request, operation: 'native259-after-backup', id: first.id, revision: first.revision, notes: 'Newer synthetic note to be replaced by full restore' } });
  const preview = await invoke('backup_preview_start'); picker(backup, 1148);
  await expect.poll(async () => (await invoke('backup_preview_status', { operation: preview.operation })).state, { timeout: 10000 }).toBe('preview_ready');
  page = await fixture.followRestart(() => invoke('backup_restore_start', { operation: preview.operation }));
  await expect.poll(async () => (await invoke('startup_status')).state, { timeout: 10000 }).toBe('ready');
  compareLearning(readState(destination), restoreExpected);
  assert.equal(await invoke('review_auto_enroll'), false);
  const restored = await invoke('translation_settings', { locale: 'en' });
  assert.deepEqual(restored.preferences, preferences);
  assert.deepEqual(restored.keys, { deepl: 'missing', openai_compatible: 'missing' });
  await assert.rejects(readFile(join(destination, 'Lexique-data/config/service-credentials.json')), { code: 'ENOENT' });
  assert.equal((await invoke('vocabulary_find', { headword: 'école' })).notes, 'Note conservée: école');
  const replay = await invoke('vocabulary_save', { request: saves[0].request });
  assert.equal(replay.record.id, id);
  await writeFile(join(destination, 'keyless-state-result.json'), JSON.stringify({ provider, backupIsolation: true, fullRestorePreservesPreferences: true, nativeRestart: true, learningIntegrity: true, records: 2, cards: 2, ratings: 1, publicReadAndSavedOperationReplay: true, zeroCredentialSlots: true, restored }, null, 2));
  await fixture.stop(true);
} finally {
  if (fixture) await fixture.finish();
  if (previous === undefined) delete process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT; else process.env.LEXIQUE_TEST_GOOGLE_ENDPOINT = previous;
}
