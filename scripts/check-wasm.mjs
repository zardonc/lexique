import { strict as assert } from 'node:assert';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cargoOutput } from './cargo-output.mjs';

const root = new URL('../', import.meta.url);
const wasm = cargoOutput(['--target', 'wasm32-unknown-unknown', '--profile', 'wasm'], { cwd: fileURLToPath(root) });
const artifact = join(wasm.directory, 'lexique_core.wasm');
const { instance } = await WebAssembly.instantiate(await readFile(artifact));
assert.equal(instance.exports.schema_version(), 25, 'WASM must expose the current shared schema version');
console.log('Compiled WASM loaded and executed successfully. This checks the scaffold ABI, not FSRS.');
