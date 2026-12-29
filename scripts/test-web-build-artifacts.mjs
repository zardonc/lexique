import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

const root = fileURLToPath(new URL('../', import.meta.url));

function fixture(run) {
  const directory = mkdtempSync(join(tmpdir(), 'lexique-web-build-'));
  const external = mkdtempSync(join(tmpdir(), 'lexique-wasm-final outputs-'));
  const env = { ...process.env };
  delete env.CARGO_TARGET_DIR;
  delete env.CARGO_BUILD_TARGET;
  try {
    mkdirSync(join(directory, 'scripts'));
    for (const name of ['prepare-web.mjs', 'check-wasm.mjs', 'check-scheduling.mjs', 'check-learning.mjs', 'check-learning-backups.mjs', 'wasm-json.mjs', 'cargo-output.mjs', 'cargo_output.py']) {
      copyFileSync(join(root, 'scripts', name), join(directory, 'scripts', name));
    }
    copyFileSync(join(root, 'rust-toolchain.toml'), join(directory, 'rust-toolchain.toml'));
    writeFileSync(join(directory, 'package.json'), '{"type":"module"}');
    writeFileSync(join(directory, 'Cargo.toml'), '[package]\nname="web-build-fixture"\nversion="0.1.0"\nedition="2021"\n');
    mkdirSync(join(directory, 'src'));
    writeFileSync(join(directory, 'src/main.rs'), 'fn main() {}');
    cpSync(join(root, 'crates/core/tests/fixtures'), join(directory, 'crates/core/tests/fixtures'), { recursive: true });
    const localWasm = join(directory, 'target/wasm32-unknown-unknown/wasm/lexique_core.wasm');
    const externalWasm = join(external, 'wasm32-unknown-unknown/wasm/lexique_core.wasm');
    mkdirSync(dirname(localWasm), { recursive: true });
    mkdirSync(dirname(externalWasm), { recursive: true });
    writeFileSync(localWasm, 'preserved local WASM');
    return run({ directory, external, localWasm, externalWasm, env });
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(external, { recursive: true, force: true });
  }
}

test('Web assembly copies the external WASM and preserves the local artifact', () => fixture(({ directory, external, localWasm, externalWasm, env }) => {
  writeFileSync(externalWasm, 'selected external WASM');
  const result = spawnSync(process.execPath, ['scripts/prepare-web.mjs'], {
    cwd: directory, encoding: 'utf8', env: { ...env, CARGO_TARGET_DIR: external },
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(readFileSync(join(directory, 'apps/desktop/src/web/lexique_core.wasm'), 'utf8'), 'selected external WASM');
  assert.equal(readFileSync(localWasm, 'utf8'), 'preserved local WASM');
}));

test('Web assembly uses configured final artifacts with the dedicated WASM target', () => fixture(({ directory, external, externalWasm, env }) => {
  mkdirSync(join(directory, '.cargo'));
  writeFileSync(join(directory, '.cargo/config.toml'), `[build]\ntarget-dir=${JSON.stringify(external.replaceAll('\\', '/'))}\ntarget="x86_64-pc-windows-msvc"\n`);
  writeFileSync(externalWasm, 'configured WASM artifact');
  const result = spawnSync(process.execPath, ['scripts/prepare-web.mjs'], { cwd: directory, encoding: 'utf8', env });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(readFileSync(join(directory, 'apps/desktop/src/web/lexique_core.wasm'), 'utf8'), 'configured WASM artifact');
}));

test('missing external WASM fails without replacing the prepared Web artifact', () => fixture(({ directory, external, externalWasm, env }) => {
  const output = join(directory, 'apps/desktop/src/web/lexique_core.wasm');
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, 'preserved Web WASM');
  const result = spawnSync(process.execPath, ['scripts/prepare-web.mjs'], {
    cwd: directory, encoding: 'utf8', env: { ...env, CARGO_TARGET_DIR: external },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /ENOENT/);
  assert.ok(result.stderr.includes(externalWasm), result.stderr);
  assert.equal(readFileSync(output, 'utf8'), 'preserved Web WASM');
}));

test('WASM ABI validation reads the selected final artifact and fails when it is missing', () => fixture(({ directory, external, externalWasm, env }) => {
  const result = spawnSync(process.execPath, ['scripts/check-wasm.mjs'], {
    cwd: directory, encoding: 'utf8', env: { ...env, CARGO_TARGET_DIR: external },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /ENOENT/);
  assert.ok(result.stderr.includes(externalWasm), result.stderr);
}));

test('learning parity fails with the selected native example path when it is missing', () => fixture(({ directory, external, env }) => {
  const executable = join(external, 'debug/examples', `learning${process.platform === 'win32' ? '.exe' : ''}`);
  const result = spawnSync(process.execPath, ['scripts/check-learning.mjs'], {
    cwd: directory, encoding: 'utf8', env: { ...env, CARGO_TARGET_DIR: external },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /ENOENT/);
  assert.ok(result.stderr.includes(executable), result.stderr);
}));

test('backup parity fails with the selected native example path when it is missing', () => fixture(({ directory, external, env }) => {
  const executable = join(external, 'debug/examples', `learning${process.platform === 'win32' ? '.exe' : ''}`);
  const result = spawnSync(process.execPath, ['scripts/check-learning-backups.mjs'], {
    cwd: directory, encoding: 'utf8', env: { ...env, CARGO_TARGET_DIR: external },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /ENOENT/);
  assert.ok(result.stderr.includes(executable), result.stderr);
}));

test('scheduling parity reads the selected WASM artifact before running the native example', () => fixture(({ directory, external, externalWasm, env }) => {
  const result = spawnSync(process.execPath, ['scripts/check-scheduling.mjs'], {
    cwd: directory, encoding: 'utf8', env: { ...env, CARGO_TARGET_DIR: external },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /ENOENT/);
  assert.ok(result.stderr.includes(externalWasm), result.stderr);
}));

test('Web assembly accepts a staged WASM artifact without Cargo or Python in the assembly stage', () => fixture(({ directory, externalWasm, env }) => {
  writeFileSync(externalWasm, 'staged compiler WASM');
  const result = spawnSync(process.execPath, ['scripts/prepare-web.mjs', '--wasm', externalWasm], {
    cwd: directory, encoding: 'utf8', env: { ...env, PATH: join(directory, 'no-toolchain') },
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(readFileSync(join(directory, 'apps/desktop/src/web/lexique_core.wasm'), 'utf8'), 'staged compiler WASM');
}));
