import { test, expect } from '@playwright/test';
import { create, save } from './helpers';
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { gzipSync } from 'node:zlib';

test('static production artifact rates and persists undo with its emitted WASM', async ({ page, baseURL }) => {
  test.skip(process.env.WEB_PRODUCTION !== '1', 'Run against the built Web artifact');
  const errors: string[] = [], wasm: number[] = [];
  page.on('pageerror', (error) => errors.push(error.message)); page.on('response', (response) => { if (response.url().endsWith('.wasm')) wasm.push(response.status()); });
  await page.goto(baseURL!); await page.getByLabel('Language', { exact: true }).selectOption('en');
  await create(page, 'école'); await save(page); await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('recognition'); await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click(); await page.getByRole('button', { name: 'Easy', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled(); await page.reload();
  await page.getByRole('button', { name: 'Review', exact: true }).click(); await page.getByRole('button', { name: 'Undo last rating', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'école', exact: true })).toBeVisible();
  expect(errors).toEqual([]); expect(wasm).toEqual([200, 200]);
});

test('production browser executes the exact compiled WASM bytes', async ({ page, baseURL }) => {
  test.skip(process.env.WEB_PRODUCTION !== '1', 'Run against the built Web artifact');
  const compiledPath = process.env.LEXIQUE_COMPILED_WASM;
  expect(compiledPath, 'Supply the current separately compiled WASM artifact').toBeTruthy();
  const compiled = readFileSync(compiledPath!), expected = createHash('sha256').update(compiled).digest('hex');
  const wasmResponse = page.waitForResponse((response) => response.url().endsWith('.wasm'));
  await page.goto(baseURL!);
  const response = await wasmResponse;
  expect(response.status()).toBe(200);
  const fetched = await page.evaluate(async (url) => {
    const bytes = await (await fetch(url)).arrayBuffer();
    const { instance } = await WebAssembly.instantiate(bytes);
    return { bytes: bytes.byteLength, sha256: [...new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))]
      .map((value) => value.toString(16).padStart(2, '0')).join(''), schema: (instance.exports.schema_version as () => number)() };
  }, response.url());
  const served = await response.body();
  const evidence = { compiledPath, compiledBytes: compiled.length, compiledSha256: expected, gzipBytes: gzipSync(compiled).length,
    servedUrl: response.url(), servedSha256: createHash('sha256').update(served).digest('hex'), browser: fetched };
  writeFileSync(test.info().outputPath('wasm-identity.json'), JSON.stringify(evidence, null, 2));
  expect(evidence.servedSha256).toBe(expected); expect(fetched.sha256).toBe(expected);
  expect(fetched.bytes).toBe(compiled.length); expect(fetched.schema).toBe(25);
});
