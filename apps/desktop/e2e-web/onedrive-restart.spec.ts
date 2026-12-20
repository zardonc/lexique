import { test, expect, chromium } from '@playwright/test';
import { runtimeCall, stored } from './helpers';
import { GraphFixture } from './onedrive-fixture';
import { syncCall } from './google-fixture';
import type { Page } from '@playwright/test';
import type { WebRuntimeAdapter } from '../src/web/runtime';

async function largeLibrary(page: Page) {
  await runtimeCall(page, 'syncAction', { action: 'provider', provider: 'onedrive' });
  return page.evaluate(async () => {
    const path = '/src/web/runtime.ts', { WebRuntimeAdapter: Host } = await import(path) as { WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new Host(() => {});
    try {
      for (let index = 0; index < 80; index++) await host.adapter.saveGrammar({ operation: `large-${index}`, id: null, revision: null,
        title: `Rule ${index}`, body: '語'.repeat(19_900), category_ids: [] });
    } finally { await host.close(); }
  });
}
test('large checkpoint resumes durable 320 KiB aligned progress after an actual browser process crash', async ({ baseURL }, info) => {
  test.setTimeout(240_000);
  const graph = new GraphFixture(), profile = info.outputPath('onedrive-profile');
  const options = { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH, headless: true };
  const first = await chromium.launchPersistentContext(profile, options); await graph.attach(first);
  let url = '', checkpointPath = '';
  try {
    const page = await first.newPage(); await page.goto(baseURL!); await expect(page.getByTestId('web-storage')).toBeVisible();
    await largeLibrary(page); graph.failAfterBytes = 10 * 327_680;
    const failed = await syncCall(page, 'create'); expect(failed.ok).toBe(false); expect(failed.error).toContain('503');
    const handles = (await stored(page)).sync_upload_sessions as { uploadUrl: string; nextExpectedRanges: string[] }[];
    expect(handles).toHaveLength(1); expect(handles[0].nextExpectedRanges).toEqual(['3276800-']); url = handles[0].uploadUrl;
    const frozen = (await stored(page)).metadata.find((row) => (row as { key: string }).key === 'sync_checkpoint_batch') as { value: { objects: { path: string }[] } };
    checkpointPath = frozen.value.objects[0].path;
    const browser = first.browser()!, session = await browser.newBrowserCDPSession();
    const disconnected = new Promise<void>((resolve) => browser.once('disconnected', resolve));
    void session.send('Browser.crash').catch(() => {}); await disconnected;
  } finally { await first.close().catch(() => {}); }
  graph.failAfterBytes = Infinity;
  const reopened = await chromium.launchPersistentContext(profile, options); await graph.attach(reopened);
  try {
    const page = await reopened.newPage(); await page.goto(baseURL!); await expect(page.getByTestId('web-storage')).toBeVisible();
    const completed = await syncCall(page, 'manual'); expect(completed.ok, completed.error).toBe(true);
    expect(completed.snapshot!.grammar_records).toHaveLength(80);
    expect((await stored(page)).sync_upload_sessions).toHaveLength(0); expect(graph.published).toContain(checkpointPath);
    expect(graph.requests.some((row) => row.url === url && row.method === 'GET')).toBe(true);
    expect(graph.requests.filter((row) => row.url === url && row.method === 'PUT').at(-1)?.range).toMatch(/^bytes 3276800-/u);
    expect(graph.requests.filter((row) => row.url === url).every((row) => row.authorization === undefined)).toBe(true);
  } finally { await reopened.close(); }
});
