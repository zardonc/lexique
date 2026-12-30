import { test, expect } from '@playwright/test';
import { start, runtimeCall } from './helpers';
import { GoogleFixture, syncCall } from './google-fixture';
import { GraphFixture } from './onedrive-fixture';

for (const provider of ['google_drive', 'onedrive'] as const) for (const localIsNewer of [true, false]) {
  test(`${provider} first Merge chooses settings by HLC with ${localIsNewer ? 'newer local' : 'newer cloud'} values`, async ({ page, browser }) => {
    const cloud = provider === 'google_drive' ? new GoogleFixture() : new GraphFixture();
    await cloud.attach(page);
    await page.clock.install({ time: new Date(`2026-12-${localIsNewer ? '28' : '29'}T12:00:00Z`) });
    await start(page);
    expect((await runtimeCall(page, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
    const remote = { retention_percent: 85, new_limit: 10, review_limit: 150, new_cards_ignore_review_limit: false };
    expect((await runtimeCall(page, 'reviewSettings', remote)).ok).toBe(true);
    const created = await syncCall(page, 'create');
    expect(created.ok, created.error).toBe(true);
    await page.close();
    const localContext = await browser.newContext();
    try {
      await cloud.attach(localContext);
      const local = await localContext.newPage();
      await local.clock.install({ time: new Date(`2026-12-${localIsNewer ? '29' : '28'}T12:00:00Z`) });
      await start(local);
      expect((await runtimeCall(local, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
      const settings = { retention_percent: 80, new_limit: 30, review_limit: 200, new_cards_ignore_review_limit: false };
      expect((await runtimeCall(local, 'reviewSettings', settings)).ok).toBe(true);
      const merged = await syncCall(local, 'merge');
      expect(merged.ok, merged.error).toBe(true);
      const expected = { ...remote, new_limit: localIsNewer ? 30 : 10 };
      expect((await runtimeCall(local, 'reviewSettings')).result).toEqual(expected);
      expect(merged.snapshot!.preferences.review).toEqual(expected);
      await localContext.close();
      const readerContext = await browser.newContext();
      try {
        await cloud.attach(readerContext);
        const reader = await readerContext.newPage(); await start(reader);
        expect((await runtimeCall(reader, 'syncAction', { action: 'provider', provider })).ok).toBe(true);
        const reopened = await syncCall(reader, 'merge');
        expect(reopened.ok, reopened.error).toBe(true);
        expect((await runtimeCall(reader, 'reviewSettings')).result).toEqual(expected);
      } finally { await readerContext.close(); }
    } finally { await localContext.close(); }
  });
}
