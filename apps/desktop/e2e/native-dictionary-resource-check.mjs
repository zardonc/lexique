/* global process, window, console */
import assert from 'node:assert/strict';
import { cp, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { chooseInterface } from './interface-controls.mjs';

assert.equal(process.argv.length, 5, 'Expected resource package, fresh binary and new destination');
const [resources, binary, destination] = process.argv.slice(2).map((path) => resolve(path));
const fixture = await native24Fixture(resources, binary, destination);
const evidence = { passed: false, lookups: [] };
let page;
async function invoke(command, args = {}) {
  return page.evaluate(async ({ command, args }) => {
    try { return await window.__TAURI_INTERNALS__.invoke(command, args); }
    catch (error) { return { error }; }
  }, { command, args });
}
try {
  for (const name of ['conjugation', 'frequency']) {
    await cp(join(resources, name), join(destination, name), { recursive: true });
  }
  page = await fixture.start(); page.setDefaultTimeout(8000);
  await chooseInterface(page, 'theme', 'neo_ink');
  for (const key of ['avoir', 'être', 'école']) {
    for (const dictionary_id of ['builtin-core', 'builtin', 'builtin-fra-eng']) {
      try {
        const result = await invoke('dictionary_lookup', { key, dictionary_id });
        if (result.error) { evidence.lookups.push({ key, dictionary_id, error: result.error }); continue; }
        assert.ok(result.entries.length > 0, `${dictionary_id}: ${key} must have entries`);
        evidence.lookups.push({ key, dictionary_id, entries: result.entries.length });
      } catch (error) {
        evidence.lookups.push({ key, dictionary_id, error: String(error) });
      }
    }
  }
  await page.locator('.command-bar input').fill('avoir');
  await page.getByRole('button', { name: '查词', exact: true }).click();
  await page.locator('#dictionary-tab-builtin-core').click();
  await expect(page.locator('.core-sense').first()).toBeVisible();
  await page.screenshot({ path: join(destination, 'native-dictionary.png'), animations: 'disabled' });
  assert.deepEqual(evidence.lookups.filter((result) => result.error), [], 'Every bundled dictionary must be readable');
  await expect(page.getByText('词典资源已损坏。', { exact: true })).toHaveCount(0);
  await expect(page.locator('.dictionary-entry h3').first()).not.toHaveCSS('font-family', /Ma Shan Zheng|Quintessential/);
  await page.locator('.command-conjugation').click();
  await expect(page.locator('.conjugation-table').first()).toBeVisible();
  await expect(page.locator('.conjugation-block')).toHaveCount(23);
  await expect(page.locator('.conjugation-block').first()).toHaveCSS('background-color', 'rgb(255, 255, 255)');
  await page.screenshot({ path: join(destination, 'native-conjugation.png'), animations: 'disabled' });
  await fixture.stop(true);
  evidence.passed = true;
} catch (error) {
  evidence.error = String(error);
  throw error;
} finally {
  await writeFile(join(destination, 'results.json'), JSON.stringify(evidence, null, 2));
  await fixture.finish();
}
console.log(JSON.stringify(evidence));
