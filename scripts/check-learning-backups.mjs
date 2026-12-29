import assert from 'node:assert/strict';
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { cargoOutput } from './cargo-output.mjs';
import { invokeJson, JsonEntry } from './wasm-json.mjs';

const root = new URL('../', import.meta.url), fixtures = new URL('crates/core/tests/fixtures/', root);
const empty = JSON.parse(await readFile(new URL('empty-learning-v6.json', fixtures), 'utf8'));
const header = Buffer.alloc(8); header.writeBigInt64LE(1_797_800_000n);
const cases = [];
for (let version = 1; version <= 6; version++) {
  const snapshot = structuredClone(empty); snapshot.snapshot_version = version;
  if (version < 6) delete snapshot.sync_learning;
  cases.push({ name: `legacy-json-v${version}`, bytes: Buffer.from(JSON.stringify(snapshot)), version });
}
for (const name of ['desktop-stored-backup.lexique-backup', 'documented-stored-backup.lexique-backup', 'included-stored-backup.lexique-backup', 'included-learning-v6.json', 'ambiguous-stored-backup.lexique-backup']) {
  cases.push({ name, bytes: await readFile(new URL(name, fixtures)), error: name.startsWith('ambiguous'), audio: name.startsWith('included') });
}
cases.push({ name: 'unknown-version', bytes: Buffer.from(JSON.stringify({ ...empty, snapshot_version: 7 })), error: true });
cases.push({ name: 'corrupt-json', bytes: Buffer.from('{broken'), error: true });
for (const json of ['null', '[]', '"text"']) cases.push({ name: `non-object-${json}`, bytes: Buffer.from(json), error: true });
const valid = cases.find(row => row.name === 'documented-stored-backup.lexique-backup').bytes;
const central = valid.indexOf(Buffer.from('PK\x01\x02'));
for (const offset of [14, 30, central + 10, central + 8, central + 42]) {
  const bytes = Buffer.from(valid); bytes[offset] ^= 1; cases.push({ name: `corrupt-zip-${offset}`, bytes, error: true });
}
cases.push({ name: 'truncated-zip', bytes: valid.subarray(0, -1), error: true });
const requests = cases.map(row => ({ entry: JsonEntry.readBackup, input: [...header, ...row.bytes] }));
const nativeOutput = cargoOutput(['--profile', 'dev'], { cwd: fileURLToPath(root) });
const executable = join(nativeOutput.directory, 'examples', `learning${process.platform === 'win32' ? '.exe' : ''}`);
const native = spawnSync(executable, [], { input: requests.map(row => JSON.stringify(row)).join('\n') + '\n', encoding: 'utf8', timeout: 60_000, maxBuffer: 32 * 1024 * 1024, windowsHide: true });
assert.ifError(native.error);
assert.equal(native.status, 0, native.stderr);
const results = native.stdout.trim().split(/\r?\n/).map(JSON.parse);
assert.equal(results.length, cases.length);
const wasmOutput = cargoOutput(['--target', 'wasm32-unknown-unknown', '--profile', 'wasm'], { cwd: fileURLToPath(root) });
const module = await WebAssembly.compile(await readFile(join(wasmOutput.directory, 'lexique_core.wasm')));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const instance = await WebAssembly.instantiate(module, {});
for (const [index, row] of cases.entries()) {
  const result = invokeJson(instance, JsonEntry.readBackup, Uint8Array.from(requests[index].input));
  assert.deepEqual(result, results[index], row.name);
  if (row.error) assert.ok(result.Err, row.name);
  else {
    assert.equal(result.Ok.snapshot_version, row.version ?? 6, row.name);
    if (row.audio) { assert.equal(result.Ok.audio_versions[0].payload_status, 'source_missing'); assert.equal(result.Ok.audio_versions[0].verification, 'missing'); }
    else if (!row.version) { assert.equal(result.Ok.records[0].headword, 'école'); assert.equal(result.Ok.ratings[0].operation, 'exchange-rating'); }
  }
  assert.equal(instance.exports.abi_buffer_bytes(), 0);
}
const report = { platform: process.platform, arch: process.arch, parityCases: cases.length, exactNativeWasmFields: true, imports: [] };
await mkdir(new URL('target/issue-282/', root), { recursive: true });
await writeFile(new URL('target/issue-282/backup-parity.json', root), JSON.stringify(report, null, 2) + '\n');
console.log(JSON.stringify(report, null, 2));
