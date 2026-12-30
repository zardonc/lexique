import { test, expect } from '@playwright/test';
import { prepareScenario, retireAndRejoin, acknowledgedCheckpoints, collectAndRecover } from './final-acceptance-fixture';
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';

for (const provider of ['google_drive', 'onedrive'] as const) for (const choice of ['merge', 'replace'] as const) {
  test(`final ${provider} A/B/C protected ${choice}, GC and native SQLite recovery`, async ({ page, browser }) => {
    test.setTimeout(180_000);
    expect(process.env.LEXIQUE_SNAPSHOT_NATIVE_EXECUTABLE, 'Final native SQLite executable is required').toBeTruthy();
    expect(process.env.LEXIQUE_COMPILED_WASM, 'Current compiled WASM is required for byte identity').toBeTruthy();
    const wasmResponse = page.waitForResponse((response) => response.url().endsWith('.wasm'));
    const scenario = await prepareScenario(page, { browser, provider, choice });
    try {
      const response = await wasmResponse, bytes = await response.body(), compiled = readFileSync(process.env.LEXIQUE_COMPILED_WASM!);
      const digest = (value: Buffer) => createHash('sha256').update(value).digest('hex');
      writeFileSync(test.info().outputPath('wasm-browser.json'), JSON.stringify({ url: response.url(), bytes: bytes.length,
        compiled_path: process.env.LEXIQUE_COMPILED_WASM, compiled_sha256: digest(compiled), served_sha256: digest(bytes) }));
      expect(digest(bytes)).toBe(digest(compiled));
      await retireAndRejoin(scenario); await acknowledgedCheckpoints(scenario); await collectAndRecover(scenario, browser);
    }
    finally { for (const context of scenario.contexts) await context.close(); }
  });
}
