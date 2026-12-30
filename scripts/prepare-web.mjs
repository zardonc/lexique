import { copyFile, mkdir } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cargoOutput, option } from './cargo-output.mjs';
const root = new URL('../', import.meta.url);
const output = new URL('apps/desktop/src/web/lexique_core.wasm', root);
const staged = option(process.argv.slice(2), '--wasm');
const source = staged === undefined
  ? join(cargoOutput(['--target', 'wasm32-unknown-unknown', '--profile', 'wasm'], { cwd: fileURLToPath(root) }).directory, 'lexique_core.wasm')
  : resolve(fileURLToPath(root), staged);
await mkdir(new URL('.', output), { recursive: true });
await copyFile(source, output);
