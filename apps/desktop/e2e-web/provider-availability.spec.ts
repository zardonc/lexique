import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { start, runtimeCall } from './helpers';
import { GraphFixture } from './onedrive-fixture';

async function providers(page: Page, rows: readonly { provider: string; client_id_hint: string; login_enabled: boolean }[]) {
  await page.route('**/api/auth/providers', (route) => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ providers: rows }) }));
}
const google = { provider: 'google_drive', client_id_hint: 'goog…test.com', login_enabled: true };
const onedrive = { provider: 'onedrive', client_id_hint: '1111…55555555', login_enabled: true };

test('OneDrive-only BFF initializes the provider and offers only configured choices', async ({ page }) => {
  await providers(page, [onedrive]); await start(page);
  expect(await runtimeCall(page, 'syncStatus')).toMatchObject({ ok: true, result: {
    provider: 'onedrive', available_providers: ['onedrive'], default_client_available: true,
  } });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const select = page.getByLabel('Cloud provider', { exact: true });
  await expect(select).toHaveValue('onedrive');
  await expect(select.locator('option')).toHaveText(['OneDrive']);
  await expect(page.getByText('Application ID: 1111…55555555', { exact: true })).toBeVisible();
  await page.route('**/api/auth/onedrive/login', (route) => route.fulfill({ status: 200, body: 'OneDrive login' }));
  await page.getByRole('button', { name: 'Sign in with OneDrive', exact: true }).click();
  await expect(page).toHaveURL(/\/api\/auth\/onedrive\/login$/);
});

test('disabled login is not selected when another configured provider can log in', async ({ page }) => {
  await providers(page, [{ ...google, login_enabled: false }, onedrive]); await start(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByLabel('Cloud provider', { exact: true })).toHaveValue('onedrive');
  await expect(page.locator('option[value="google_drive"]')).toHaveJSProperty('disabled', true);
  expect(await runtimeCall(page, 'syncStatus')).toMatchObject({ ok: true, result: { available_providers: ['onedrive'] } });
});

test('an empty BFF provider list disables login and rejects selecting an absent provider', async ({ page }) => {
  await providers(page, []); await start(page);
  expect(await runtimeCall(page, 'syncStatus')).toMatchObject({ ok: true, result: { available_providers: [], default_client_available: false } });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByLabel('Cloud provider', { exact: true })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Sign in with Google Drive', exact: true })).toBeDisabled();
  expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' })).ok).toBe(false);
  expect((await runtimeCall(page, 'syncAction', { action: 'oauth_start' })).ok).toBe(false);
});

test('a disabled configured provider keeps its masked ID but cannot start login', async ({ page }) => {
  await providers(page, [{ ...onedrive, login_enabled: false }]); await start(page);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.locator('option[value="onedrive"]')).toHaveJSProperty('disabled', true);
  await expect(page.getByText('Application ID: 1111…55555555', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sign in with OneDrive', exact: true })).toBeDisabled();
  expect(await runtimeCall(page, 'syncStatus')).toMatchObject({ ok: true, result: { default_client_available: false } });
  expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' })).ok).toBe(false);
});

test('discovery failure stays visible and a retry can load the configured provider', async ({ page }) => {
  await page.route('**/api/auth/providers', (route) => route.fulfill({ status: 503 }));
  await start(page); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: '503' }).first()).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sign in with Google Drive', exact: true })).toBeDisabled();
  await providers(page, [onedrive]);
  expect(await runtimeCall(page, 'syncStatus')).toMatchObject({ ok: true, result: { provider: 'onedrive', available_providers: ['onedrive'] } });
});

for (const trigger of ['online', 'commit'] as const) {
  test(`mounted settings recover after provider discovery fails: ${trigger}`, async ({ page }) => {
    await page.route('**/api/auth/providers', (route) => route.fulfill({ status: 503 }));
    await start(page); await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await expect(page.getByRole('alert').filter({ hasText: '503' }).first()).toBeVisible();
    await expect(page.getByRole('button', { name: 'Sign in with Google Drive', exact: true })).toBeDisabled();
    await providers(page, [onedrive]);
    if (trigger === 'online') await page.evaluate(() => window.dispatchEvent(new Event('online')));
    else expect((await runtimeCall(page, 'createCategory', 'service recovery')).ok).toBe(true);
    await expect(page.getByTestId('web-sync-status')).not.toContainText('Loading');
    await expect(page.getByLabel('Cloud provider', { exact: true })).toHaveValue('onedrive');
    await expect(page.getByRole('button', { name: 'Sign in with OneDrive', exact: true })).toBeEnabled();
    await expect(page.getByRole('button', { name: 'Load cloud datasets', exact: true })).toBeEnabled();
    await expect(page.getByRole('alert').filter({ hasText: '503' })).toHaveCount(0);
  });
}

test('malformed discovery data does not enable login', async ({ page }) => {
  await page.route('**/api/auth/providers', (route) => route.fulfill({ status: 200, contentType: 'application/json',
    body: JSON.stringify({ providers: [{ ...google, login_enabled: 'true' }] }) }));
  await start(page); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'login_enabled' }).first()).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sign in with Google Drive', exact: true })).toBeDisabled();
  expect((await runtimeCall(page, 'syncAction', { action: 'oauth_start' })).ok).toBe(false);
});

test('provider discovery does not rebind a connected OneDrive library', async ({ page }) => {
  const drive = new GraphFixture(); await drive.attach(page); await start(page);
  expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' })).ok).toBe(true);
  expect((await runtimeCall(page, 'syncAction', { action: 'create_dataset' })).ok).toBe(true);
  await providers(page, [google]); await page.reload();
  expect(await runtimeCall(page, 'syncStatus')).toMatchObject({ ok: true, result: { provider: 'onedrive', available_providers: ['google_drive'], default_client_available: false } });
});
