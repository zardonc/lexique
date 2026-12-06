import { expect, test } from '@playwright/test';
import { nativeFixture } from './native-fixture';
import { openSettings } from './interface-controls';

test('unimplemented navigation remains disabled in the sidebar', async ({ page }) => {
  await page.goto('/');
  for (const name of ['主题词汇', '练习']) {
    await expect(page.getByRole('button', { name, exact: true })).toBeDisabled();
    await expect(page.getByRole('button', { name, exact: true })).toHaveAttribute('aria-disabled', 'true');
  }
  await expect(page.getByRole('heading', { name: '词典', exact: true })).toBeVisible();
});

test('speech import preserves an error and then installs without restarting', async ({ page }) => {
  await nativeFixture(page, {
    speech_pack_status: [{ value: { installed: false, source: null, download_available: true } }],
    speech_pack_install: [{ error: 'Speech pack checksum mismatch' }, { value: { installed: true, source: 'installed', download_available: true } }],
  });
  await page.goto('/');
  await openSettings(page, 'speech');
  await page.getByRole('button', { name: '导入本地 ZIP', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('checksum mismatch');
  await page.getByRole('button', { name: '导入本地 ZIP', exact: true }).click();
  await expect(page.getByText('已安装，可使用离线语音。')).toBeVisible();
  await expect(page.getByRole('button', { name: '导入本地 ZIP', exact: true })).toHaveCount(0);
  expect(await page.evaluate(() => window.testNative.calls.filter(call => call.command === 'speech_pack_install').map(call => call.args))).toEqual([{ online: false }, { online: false }]);
});

test('online speech installation forwards the explicit download action', async ({ page }) => {
  await nativeFixture(page, {
    speech_pack_status: [{ value: { installed: false, source: null, download_available: true } }],
    speech_pack_install: [{ error: 'Speech download unavailable: 404 Not Found' }],
  });
  await page.goto('/');
  await openSettings(page, 'speech');
  await page.getByRole('button', { name: '下载并安装', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('404');
  await expect(page.getByRole('button', { name: '导入本地 ZIP', exact: true })).toBeEnabled();
});
