/* global process, window, document, URL, Blob, Buffer, console */
import assert from 'node:assert/strict';
import { cp, mkdir, stat, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { chooseInterface, openSettings } from './interface-controls.mjs';

const [resources, binary, destination, screenshots] = process.argv.slice(2).map(path => resolve(path));
assert.ok(resources && binary && destination && screenshots, 'Expected package, binary, isolated destination and screenshots directory');
const full = await stat(join(resources, 'speech')).then(() => true, error => {
  if (error.code === 'ENOENT') return false;
  throw error;
});
const fixture = await native24Fixture(resources, binary, destination);
for (const name of ['conjugation', 'frequency']) await cp(join(resources, name), join(destination, name), { recursive: true });
await mkdir(screenshots, { recursive: true });
const report = { passed: false, variant: full ? 'full' : 'lite', checks: [] };
let page;
async function invoke(command, args = {}) {
  return page.evaluate(async ({ command, args }) => {
    try { return await window.__TAURI_INTERNALS__.invoke(command, args); }
    catch (error) { throw new Error(typeof error === 'string' ? error : JSON.stringify(error)); }
  }, { command, args });
}
async function capture(name) {
  if (!full) return;
  const toast = page.locator('.success-toast');
  if (await toast.isVisible()) await toast.getByRole('button').click();
  await expect(page.getByText(/^Checking verb lemmas/)).toHaveCount(0);
  await page.screenshot({ path: join(screenshots, name + '.png'), animations: 'disabled' });
}
try {
  page = await fixture.start(); page.setDefaultTimeout(6000);
  const status = await invoke('runtime_status');
  assert.equal(status.version, '0.1.0-beta.1');
  const pack = await invoke('speech_pack_status');
  assert.equal(pack.installed, full); assert.equal(pack.source, full ? 'bundled' : null); assert.equal(pack.download_available, true);
  for (const index of [4, 6]) await expect(page.locator(`.sidebar [data-page="${index}"]`)).toHaveCount(0);
  await chooseInterface(page, 'locale', 'en');
  await page.locator('#dictionary-key').fill('école');
  await page.locator('.command-lookup').click();
  await expect(page.locator('.dictionary-entry').first()).toBeVisible();
  await capture('dictionary-neo-ink');
  for (const dictionary_id of ['builtin-core', 'builtin', 'builtin-fra-eng']) {
    for (const key of ['avoir', 'être', 'école']) {
      const lookup = await invoke('dictionary_lookup', { key, dictionary_id });
      assert.equal(lookup.dictionary_id, dictionary_id);
      assert.ok(lookup.entries.length > 0, `${dictionary_id}: ${key}`);
    }
  }
  await page.locator('.sidebar [data-page="1"]').click();
  await page.locator('#conjugation-key').fill('avoir');
  await page.locator('.command-conjugation').click();
  await expect(page.locator('.conjugation-table')).toBeVisible();
  await capture('conjugation');
  report.checks.push('Native version, nine lookups across all three bundled dictionaries, conjugation and hidden pending navigation');
  if (full) {
    const audio = await invoke('speech_preview', { text: 'école', voice: 'female' });
    assert.equal(Buffer.from(audio.bytes).subarray(0, 4).toString(), 'OggS');
    assert.ok(Buffer.from(audio.bytes).includes(Buffer.from('OpusHead')));
    await page.evaluate(async bytes => {
      const player = document.createElement('audio'); player.id = 'release-audio';
      player.src = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'audio/ogg' }));
      document.body.append(player); await player.play();
    }, audio.bytes);
    await expect.poll(() => page.locator('#release-audio').evaluate(player => player.currentTime)).toBeGreaterThan(0);
    await page.locator('#release-audio').evaluate(player => { player.pause(); URL.revokeObjectURL(player.src); player.remove(); });
    report.checks.push('Real CPU French Ogg Opus synthesis and native playback');
  } else {
    await assert.rejects(() => invoke('speech_preview', { text: 'école', voice: 'female' }), /Offline speech pack is not installed/);
    report.checks.push('Missing speech pack status and explicit native speech error');
  }
  const saved = await invoke('vocabulary_save', { dictionaryId: 'builtin', request: { operation: 'release-demo-school', headword: 'école', notes: 'Une école : un lieu pour apprendre.', example_fr: '', example_zh: '', example_sense: null, more_examples: [], id: null, revision: null } });
  assert.ok(saved.record.id > 0);
  await page.locator('.sidebar [data-page="2"]').click();
  await expect(page.locator('.vocabulary-list')).toBeVisible();
  await page.locator('.vocabulary-list button').filter({ hasText: 'école' }).click();
  await expect(page.locator('.vocabulary-editor')).toBeVisible();
  await capture('notebook');
  await invoke('review_add', { vocabularyId: saved.record.id });
  await page.locator('.sidebar [data-page="3"]').click();
  await expect(page.locator('.queue-review-card')).toBeVisible();
  await capture('flashcards');
  report.checks.push('Vocabulary save and review enrollment');
  await page.locator('.sidebar [data-page="5"]').click();
  await page.locator('#lookup-input-raw').fill('Bonjour, nous apprenons le français ensemble.');
  await capture('translation-ocr');
  await page.locator('.sidebar [data-page="0"]').click();
  await page.locator('#dictionary-key').fill('école');
  await page.locator('.command-lookup').click();
  await expect(page.locator('.dictionary-entry').first()).toBeVisible();
  await chooseInterface(page, 'theme', 'e_ink');
  await capture('themes-eink');
  await chooseInterface(page, 'theme', 'gray_eink');
  await capture('themes-gray-eink');
  report.checks.push('Translation input, three paper themes and English interface; screenshots contain only isolated demonstration data');
  await openSettings(page, 'shortcuts');
  const shortcuts = [
    ['Selection shortcut', 'Save selection shortcut', 'selection_shortcut', 'Alt+s', 'Alt+S'],
    ['Screenshot shortcut', 'Save screenshot shortcut', 'ocr_shortcut', 'Control+Alt+Shift+F8', 'Ctrl+Alt+Shift+F8'],
  ];
  for (const [label, save, command, keys, value] of shortcuts) {
    const field = page.getByLabel(label, { exact: true });
    await expect(field).toHaveAttribute('readonly', '');
    await field.press(keys); await expect(field).toHaveValue(value);
    await page.getByRole('button', { name: save, exact: true }).click();
    await expect.poll(async () => (await invoke(command)).shortcut).toBe(value);
    assert.equal((await invoke(command)).registered, true);
  }
  await fixture.stop(); page = await fixture.start();
  for (const [, , command, , value] of shortcuts) {
    const saved = await invoke(command);
    assert.equal(saved.shortcut, value); assert.equal(saved.registered, true);
  }
  report.checks.push('Keyboard-recorded selection and OCR shortcuts registered natively and persisted across restart');
  report.passed = true;
} finally {
  if (!report.passed && page && !page.isClosed()) await page.screenshot({ path: join(destination, 'failure.png') }).catch(() => {});
  await fixture.finish();
  await writeFile(join(destination, 'report.json'), JSON.stringify(report, null, 2));
}
console.log(JSON.stringify(report));
