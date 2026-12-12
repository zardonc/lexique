/* global process, window */
import assert from 'node:assert/strict';
import { cp, readFile, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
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
  await expect(panel.getByLabel('自动同步', { exact: true })).not.toBeVisible();
  await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_action', { action: { action: 'interval', minutes: 15 } }));
  assert.equal((await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_status'))).interval_minutes, 15);
  evidence.checks.push('Native sync status and settings group; interval persisted through native IPC');
  if (!await panel.getByLabel('Client ID', { exact: true }).isVisible()) await panel.getByRole('button', { name: /高级设置/ }).click();
  await panel.getByLabel('Client ID', { exact: true }).fill('fixture.apps.googleusercontent.com');
  await panel.getByLabel('OAuth Secret', { exact: true }).fill('native-fixture-client-secret');
  await panel.getByRole('button', { name: '仅保存凭据', exact: true }).click();
  await expect(panel.getByLabel('OAuth Secret', { exact: true })).toHaveValue('');
  await expect(panel.getByRole('status')).toContainText('自定义凭据已加密保存在本机');
  const saved = await readFile(join(destination, 'Lexique-data/config/service-credentials.json'), 'utf8');
  assert.ok(!saved.includes('native-fixture-client-secret') && !saved.includes('fixture.apps.googleusercontent.com'));
  evidence.checks.push('Settings saved both client values through native IPC into encrypted storage and cleared the fields');
  for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
    await chooseInterface(page, 'theme', theme);
    await expect(panel).toBeVisible();
    await page.screenshot({ path: join(destination, `${theme}-sync-settings.png`), animations: 'disabled' });
  }
  await page.getByRole('button', { name: '词典', exact: true }).click();
  await page.locator('.sync-sidebar button').click();
  await expect(page.locator('[data-settings-group="sync"]')).toHaveAttribute('aria-selected', 'true');
  evidence.checks.push('Three themes and sidebar navigation to the sync settings group');
  await fixture.stop(true);
  const database = new DatabaseSync(join(destination, 'Lexique-data/data/lexique.sqlite3'));
  database.prepare("UPDATE sync_state SET drive_folder_id=?,status='reauthorization_needed' WHERE id=1").run('fixture-bound-folder');
  database.close();
  page = await fixture.start();
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'gray_eink');
  await openSettings(page, 'sync');
  await expect(page.getByRole('region', { name: '云端同步（Google Drive）' }).getByLabel('自动同步', { exact: true })).toBeVisible();
  assert.equal((await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_status'))).interval_minutes, 15);
  const restarted = page.getByRole('region', { name: '云端同步（Google Drive）' });
  await restarted.getByRole('button', { name: /高级设置/ }).click();
  await expect(restarted.getByRole('status')).toContainText('自定义凭据已加密保存在本机');
  assert.equal((await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_status'))).client_mode, 'byo');
  await restarted.getByRole('button', { name: '恢复默认凭据', exact: true }).first().click();
  const confirmation = page.getByRole('dialog', { name: '切换 OAuth 凭据？' });
  await expect(confirmation).toBeVisible();
  assert.equal((await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_status'))).folder_id, 'fixture-bound-folder');
  await confirmation.getByRole('button', { name: '取消', exact: true }).click();
  await expect(confirmation).not.toBeVisible();
  assert.equal((await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_status'))).folder_id, 'fixture-bound-folder');
  await restarted.getByRole('button', { name: '恢复默认凭据', exact: true }).first().click();
  await confirmation.getByRole('button', { name: '确认切换并退出会话', exact: true }).click();
  await expect(restarted.getByRole('status')).not.toBeVisible();
  assert.equal((await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('sync_status'))).folder_id, null);
  evidence.checks.push('Expired authorization retained its native binding until credential reset was explicitly confirmed; cancel preserved the folder');
  evidence.checks.push('Normal restart retained native client configuration; restoring defaults cleared it');
  evidence.checks.push('Normal native restart retained theme and sync interval');
  await fixture.stop(true);
  evidence.passed = true;
} finally {
  await writeFile(join(destination, 'sync-ui-results.json'), JSON.stringify(evidence, null, 2));
  await fixture.finish();
}
