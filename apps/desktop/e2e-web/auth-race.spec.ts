import { expect, test } from '@playwright/test';
import { setup, microsoftSetup, login, callback, publicOrigin } from '../../bff/test/fixture.mjs';
import type { Page } from '@playwright/test';
import type { WebRuntimeAdapter } from '../src/web/runtime';
import type * as CloudAuth from '../src/web/cloud-auth';
import type * as Logout from '../src/web/logout';

async function open(page: Page) {
  await page.goto(`${publicOrigin}/web.html`);
  await page.getByLabel('Language', { exact: true }).selectOption('en');
  await expect(page.getByTestId('web-storage')).toContainText(/persistent|best-effort/);
}

async function signOut(page: Page, provider: 'google_drive' | 'onedrive') {
  await page.evaluate(async (provider) => {
    const logoutPath = '/src/web/logout.ts', logout = await import(logoutPath) as typeof Logout;
    const runtimePath = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(runtimePath) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    logout.beginLogout(provider); const host = new Host(() => {});
    try { await host.clearDevice((await host.replacementCounts()).revision, 'logout'); }
    finally { await host.close(); }
  }, provider);
}

for (const provider of ['google_drive', 'onedrive'] as const) test(`late ${provider} refresh cannot restore browser cookies after another tab signs out`, async ({ page, context }) => {
  const cleanup: (() => Promise<void>)[] = [];
  const fixture = await (provider === 'google_drive' ? setup : microsoftSetup)({ after: (close: () => Promise<void>) => cleanup.push(close) });
  let release = () => {};
  let late: Promise<string> | undefined;
  try {
    const localOrigin = new URL(test.info().project.use.baseURL as string).origin;
    await context.route(`${publicOrigin}/**`, async (route) => {
      const url = new URL(route.request().url());
      await route.fulfill({ response: await route.fetch({ url: `${localOrigin}${url.pathname}${url.search}` }) });
    });
    await context.route(`**/api/auth/${provider}/*`, async (route) => {
      const response = await route.fetch({ url: `${fixture.app.url}${new URL(route.request().url()).pathname}`,
        headers: { ...route.request().headers(), origin: publicOrigin, 'sec-fetch-site': 'same-origin', 'x-lexique-csrf': '1' } });
      await route.fulfill({ response });
    });
    expect((await callback(fixture, await login(fixture))).status).toBe(302);
    await open(page);
    await context.addCookies([...fixture.jar.values].map(([name, value]: [string, string]) => ({
      name, value, url: `${publicOrigin}/`, secure: true, httpOnly: true, sameSite: 'Lax' as const,
    })));
    expect((await context.cookies()).some((cookie) => cookie.name === '__Host-lexique_session')).toBe(true);
    const other = await context.newPage(); await open(other);
    let entered = () => {};
    const issued = new Promise<void>((resolve) => { entered = resolve; });
    const paused = new Promise<void>((resolve) => { release = resolve; });
    fixture.idp.state.afterRefresh = async () => { entered(); await paused; };
    late = page.evaluate(async (provider) => {
      const path = '/src/web/cloud-auth.ts', auth = await import(path) as typeof CloudAuth;
      try { await auth.cloudSession(provider, true); return 'accepted'; }
      catch { return 'blocked'; }
    }, provider);
    await Promise.race([issued, late.then(() => { throw new Error('Refresh did not reach the paused provider'); })]);
    await signOut(other, provider);
    expect((await context.cookies()).some((cookie) => cookie.name === '__Host-lexique_session')).toBe(false);
    release(); expect(await late).toBe('blocked');
    expect((await context.cookies()).some((cookie) => cookie.name === '__Host-lexique_session')).toBe(false);
    await page.reload();
    const status = await page.evaluate(async (provider) => (await fetch(`/api/auth/${provider}/session`)).status, provider);
    expect(status).toBe(401);
  } finally {
    release(); await late?.catch(() => {});
    for (const close of cleanup.reverse()) await close();
  }
});
