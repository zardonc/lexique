import assert from 'node:assert/strict';
import { cpSync, existsSync, mkdtempSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { prepareOcr } from './prepare-ocr.mjs';

const repositoryRoot = fileURLToPath(new URL('../', import.meta.url));
const engineFiles = [
  'tesseract-core-lstm.wasm.js',
  'tesseract-core-simd-lstm.wasm.js',
  'tesseract-core-relaxedsimd-lstm.wasm.js',
];
const legacyEngineFiles = [
  'tesseract-core.wasm.js',
  'tesseract-core-simd.wasm.js',
  'tesseract-core-relaxedsimd.wasm.js',
];

function withFixture(run) {
  const root = mkdtempSync(join(tmpdir(), 'lexique-ocr-prepare-'));
  try {
    const modules = join(root, 'apps/desktop/node_modules');
    const tesseract = join(modules, 'tesseract.js');
    const core = join(modules, 'tesseract.js-core');
    const output = join(root, 'apps/desktop/public/ocr');
    mkdirSync(join(tesseract, 'dist'), { recursive: true });
    mkdirSync(core, { recursive: true });
    writeFileSync(join(tesseract, 'package.json'), JSON.stringify({ version: '7.0.0' }));
    writeFileSync(join(core, 'package.json'), JSON.stringify({ version: '7.0.0' }));
    writeFileSync(join(tesseract, 'dist/worker.min.js'), 'fixture worker bytes');
    writeFileSync(join(tesseract, 'dist/worker.min.js.LICENSE.txt'), 'fixture worker license');
    for (const name of engineFiles) writeFileSync(join(core, name), `fixture ${name}`);
    const models = join(root, 'resources/tesseract-fra');
    mkdirSync(models, { recursive: true });
    cpSync(join(repositoryRoot, 'resources/tesseract-fra/fra.traineddata'), join(models, 'fra.traineddata'));
    cpSync(join(repositoryRoot, 'resources/tesseract-fra/eng.traineddata'), join(models, 'eng.traineddata'));
    cpSync(join(repositoryRoot, 'resources/tesseract-fra/licenses'), join(models, 'licenses'), { recursive: true });
    cpSync(join(repositoryRoot, 'resources/tesseract-fra/README.md'), join(models, 'README.md'));
    run({ root, output, modules });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test('copies only the three LSTM engines and required OCR materials', () => withFixture(({ root, output, modules }) => {
  prepareOcr(root);
  for (const name of engineFiles) {
    assert.deepEqual(readFileSync(join(output, name)), readFileSync(join(modules, 'tesseract.js-core', name)));
  }
  for (const name of legacyEngineFiles) assert.equal(existsSync(join(output, name)), false);
  for (const name of ['fra.traineddata', 'eng.traineddata', 'worker.min.js', 'worker.min.js.LICENSE.txt', 'README.md']) {
    assert.equal(existsSync(join(output, name)), true, `${name} is present`);
  }
  assert.equal(existsSync(join(output, 'notices')), true);
  assert.ok(readdirSync(join(output, 'notices')).length > 0);
}));

test('removes the three legacy engines and preserves unrelated output files', () => withFixture(({ root, output }) => {
  mkdirSync(output, { recursive: true });
  for (const name of legacyEngineFiles) writeFileSync(join(output, name), 'obsolete engine');
  writeFileSync(join(output, 'custom.keep'), 'preserve me');
  prepareOcr(root);
  for (const name of legacyEngineFiles) assert.equal(existsSync(join(output, name)), false);
  assert.equal(readFileSync(join(output, 'custom.keep'), 'utf8'), 'preserve me');
}));

test('repeated preparation preserves the same materials without restoring legacy engines', () => withFixture(({ root, output }) => {
  prepareOcr(root);
  const first = new Map([...engineFiles, 'fra.traineddata', 'eng.traineddata', 'worker.min.js', 'worker.min.js.LICENSE.txt']
    .map(name => [name, readFileSync(join(output, name))]));
  prepareOcr(root);
  for (const [name, bytes] of first) assert.deepEqual(readFileSync(join(output, name)), bytes);
  for (const name of legacyEngineFiles) assert.equal(existsSync(join(output, name)), false);
}));

test('rejects incorrect package versions and corrupted language models', () => withFixture(({ root, modules }) => {
  writeFileSync(join(modules, 'tesseract.js/package.json'), JSON.stringify({ version: '6.0.0' }));
  assert.throws(() => prepareOcr(root), /Wrong tesseract\.js version/);
  writeFileSync(join(modules, 'tesseract.js/package.json'), JSON.stringify({ version: '7.0.0' }));
  writeFileSync(join(root, 'resources/tesseract-fra/fra.traineddata'), 'corrupted language model');
  assert.throws(() => prepareOcr(root), /French OCR model is invalid/);
}));
