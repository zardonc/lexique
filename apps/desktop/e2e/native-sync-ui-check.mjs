/* global process, window */
import assert from 'node:assert/strict';
import { cp, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { expect } from '@playwright/test';
import { native24Fixture } from './native-24-harness.mjs';
import { chooseInterface, openSettings } from './interface-controls.mjs';

assert.equal(process.argv.length, 5, 'Expected resource package, fresh binary and new destination');
const [resources, binary, destination] = process.argv.slice(2).map((path) => resolve(path));
const fixture = await native24Fixture(resources, binary, destination);
const evidence = { passed: false, checks: [] };
try {
  for (const name of ['dictionary', 'conjugation', 'frequency']) {
    await cp(join(dirname(binary), name), join(destination, name), { recursive: true });
  }
  let page = await fixture.start(); page.setDefaultTimeout(8000);
  await openSettings(page, 'sync');
  const status = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_status'));
  assert.ok(['configuration_needed', 'disconnected'].includes(status.state));
  const panel = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await expect(panel).toBeVisible();
  await panel.getByLabel('自动同步', { exact: true }).selectOption('15');
  await expect(panel.getByLabel('自动同步', { exact: true })).toHaveValue('15');
  evidence.checks.push('Native sync status and settings group; interval persisted through native IPC');
  for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
    await chooseInterface(page, 'theme', theme);
    await expect(panel).toBeVisible();
    await page.screenshot({ path: join(destination, `${theme}-sync-settings.png`), animations: 'disabled' });
  }
  await page.getByRole('button', { name: '词典', exact: true }).click();
  await page.locator('.sync-sidebar button').click();
  await expect(page.locator('[data-settings-group="sync"]')).toHaveAttribute('aria-selected', 'true');
  evidence.checks.push('Three themes and sidebar navigation to the sync settings group');
  await fixture.stop(true); page = await fixture.start();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'gray_eink');
  await openSettings(page, 'sync');
  await expect(page.getByRole('region', { name: '云端同步（Google Drive）' }).getByLabel('自动同步', { exact: true })).toHaveValue('15');
  evidence.checks.push('Normal native restart retained theme and sync interval');
  await fixture.stop(true);
  evidence.passed = true;
} finally {
  await writeFile(join(destination, 'sync-ui-results.json'), JSON.stringify(evidence, null, 2));
  await fixture.finish();
}
