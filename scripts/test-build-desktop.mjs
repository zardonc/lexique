import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, mkdirSync, copyFileSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import test from 'node:test';

const root = fileURLToPath(new URL('../', import.meta.url));

function fixture(run) {
  const directory = realpathSync.native(mkdtempSync(join(tmpdir(), 'lexique-build-')));
  const inherited = { CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR, CARGO_BUILD_TARGET: process.env.CARGO_BUILD_TARGET };
  delete process.env.CARGO_TARGET_DIR;
  delete process.env.CARGO_BUILD_TARGET;
  try {
    mkdirSync(join(directory, 'scripts'));
    copyFileSync(join(root, 'rust-toolchain.toml'), join(directory, 'rust-toolchain.toml'));
    writeFileSync(join(directory, 'Cargo.toml'), '[package]\nname="desktop-build-fixture"\nversion="0.1.0"\nedition="2021"\n');
    mkdirSync(join(directory, 'src'));
    writeFileSync(join(directory, 'src/main.rs'), 'fn main() {}');
    for (const name of ['desktop-core-pilot', 'desktop-conjugation-v6-stats', 'desktop-frequency-v1']) {
      mkdirSync(join(directory, 'target', name), { recursive: true });
      writeFileSync(join(directory, 'target', name, 'resource.txt'), name);
    }
    copyFileSync(join(root, 'scripts/build-desktop.mjs'), join(directory, 'scripts/build-desktop.mjs'));
    copyFileSync(join(root, 'scripts/cargo-output.mjs'), join(directory, 'scripts/cargo-output.mjs'));
    copyFileSync(join(root, 'scripts/cargo_output.py'), join(directory, 'scripts/cargo_output.py'));
    for (const profile of ['debug', 'release']) {
      mkdirSync(join(directory, 'target', profile), { recursive: true });
      writeFileSync(join(directory, 'target', profile, 'lexique-desktop' + (process.platform === 'win32' ? '.exe' : '')), 'application fixture');
    }
    const config = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
    writeFileSync(join(directory, 'package.json'), JSON.stringify(config));
    const cli = join(directory, 'apps/desktop/node_modules/@tauri-apps/cli/tauri.js');
    mkdirSync(dirname(cli), { recursive: true });
    return run(directory, cli);
  } finally {
    for (const [key, value] of Object.entries(inherited)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
    rmSync(directory, { recursive: true, force: true });
  }
}

test('public pnpm build preserves spaced arguments and sends locked to Cargo', () => fixture((directory, cli) => {
  writeFileSync(cli, `require('node:fs').writeFileSync('received.json', JSON.stringify(process.argv.slice(2)));`);
  const pnpmPath = process.env.npm_execpath;
  assert.ok(pnpmPath, 'Run through pnpm test:tooling');
  const standalone = pnpmPath.endsWith('.exe');
  const result = spawnSync(standalone ? pnpmPath : process.execPath, [...(standalone ? [] : [pnpmPath]), 'desktop:build', '--debug', '--no-bundle',
    '--config', 'config with spaces.json'], { cwd: directory, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.deepEqual(JSON.parse(readFileSync(join(directory, 'received.json'), 'utf8')),
    ['build', '--debug', '--no-bundle', '--config', 'config with spaces.json', '--', '--locked']);
  assert.equal(readFileSync(join(directory, 'target/debug/conjugation/resource.txt'), 'utf8'), 'desktop-conjugation-v6-stats');
  assert.equal(readFileSync(join(directory, 'target/debug/frequency/resource.txt'), 'utf8'), 'desktop-frequency-v1');
  assert.equal(readFileSync(join(directory, 'target/debug/dictionary/core-pilot-79/resource.txt'), 'utf8'), 'desktop-core-pilot');
  assert.deepEqual(readdirSync(join(directory, 'target/debug/dictionary')), ['core-pilot-79']);
}));

test('desktop build copies prepared resources to the external target and selected architecture', () => fixture((directory, cli) => {
  writeFileSync(cli, 'process.exit(0);');
  const external = mkdtempSync(join(tmpdir(), 'lexique-final outputs-'));
  try {
    mkdirSync(join(external, 'x86_64-pc-windows-msvc/debug'), { recursive: true });
    writeFileSync(join(external, 'x86_64-pc-windows-msvc/debug/lexique-desktop.exe'), 'selected application');
    mkdirSync(join(external, 'x86_64-pc-windows-msvc/debug/dictionary/freedict-fra-eng-mdx'), { recursive: true });
    writeFileSync(join(external, 'x86_64-pc-windows-msvc/debug/dictionary/freedict-fra-eng-mdx/old.mdx'), 'retired');
    mkdirSync(join(external, 'x86_64-pc-windows-msvc/debug/conjugation/freedict-fra-eng-0.4.1'), { recursive: true });
    writeFileSync(join(external, 'x86_64-pc-windows-msvc/debug/conjugation/freedict-fra-eng-0.4.1/old.xml'), 'retired');
    const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs', '--debug', '--target=x86_64-pc-windows-msvc'], {
      cwd: directory, encoding: 'utf8', env: { ...process.env, CARGO_TARGET_DIR: external },
    });
    assert.equal(result.status, 0, result.stdout + result.stderr);
    assert.equal(readFileSync(join(external, 'x86_64-pc-windows-msvc/debug/dictionary/core-pilot-79/resource.txt'), 'utf8'), 'desktop-core-pilot');
    assert.deepEqual(readdirSync(join(external, 'x86_64-pc-windows-msvc/debug/dictionary')), ['core-pilot-79']);
    assert.equal(readFileSync(join(external, 'x86_64-pc-windows-msvc/debug/conjugation/resource.txt'), 'utf8'), 'desktop-conjugation-v6-stats');
    assert.deepEqual(readdirSync(join(external, 'x86_64-pc-windows-msvc/debug/conjugation')), ['resource.txt']);
    assert.equal(readFileSync(join(directory, 'target/desktop-frequency-v1/resource.txt'), 'utf8'), 'desktop-frequency-v1');
    assert.ok(!existsSync(join(directory, 'target/x86_64-pc-windows-msvc/debug')));
  } finally {
    rmSync(external, { recursive: true, force: true });
  }
}));

test('Cargo profile and target-dir arguments survive pnpm separators and override configured output', () => fixture((directory, cli) => {
  writeFileSync(cli, `require('node:fs').writeFileSync('received.json', JSON.stringify(process.argv.slice(2)));`);
  mkdirSync(join(directory, '.cargo'));
  writeFileSync(join(directory, '.cargo/config.toml'), '[build]\ntarget-dir="configured-output"\n');
  for (const separator of [[], ['--']]) {
    const output = join(directory, 'final with spaces', 'desktop-ci');
    mkdirSync(output, { recursive: true });
    writeFileSync(join(output, 'lexique-desktop' + (process.platform === 'win32' ? '.exe' : '')), 'profile application');
    const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs', '--no-bundle', ...separator,
      '--profile=desktop-ci', '--target-dir', 'final with spaces'], { cwd: directory, encoding: 'utf8' });
    assert.equal(result.status, 0, result.stdout + result.stderr);
    assert.deepEqual(JSON.parse(readFileSync(join(directory, 'received.json'), 'utf8')),
      ['build', '--no-bundle', '--', '--profile=desktop-ci', '--target-dir', join(directory, 'final with spaces'), '--locked']);
    assert.equal(readFileSync(join(output, 'frequency/resource.txt'), 'utf8'), 'desktop-frequency-v1');
    assert.ok(!existsSync(join(directory, 'configured-output')));
  }
}));

test('Cargo configured output and development profile aliases use the actual final directory', () => fixture((directory, cli) => {
  writeFileSync(cli, 'process.exit(0);');
  mkdirSync(join(directory, '.cargo'));
  writeFileSync(join(directory, '.cargo/config.toml'), '[build]\ntarget-dir="configured-output"\n');
  const output = join(directory, 'configured-output/debug');
  mkdirSync(output, { recursive: true });
  writeFileSync(join(output, 'lexique-desktop' + (process.platform === 'win32' ? '.exe' : '')), 'dev application');
  const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs', '--profile', 'dev'], { cwd: directory, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.equal(readFileSync(join(output, 'dictionary/core-pilot-79/resource.txt'), 'utf8'), 'desktop-core-pilot');
}));

test('Cargo configured target architecture determines the final desktop directory', () => fixture((directory, cli) => {
  writeFileSync(cli, `require('node:fs').writeFileSync('received.json', JSON.stringify(process.argv.slice(2)));`);
  mkdirSync(join(directory, '.cargo'));
  writeFileSync(join(directory, '.cargo/config.toml'), '[build]\ntarget-dir="configured-output"\ntarget="x86_64-pc-windows-msvc"\n');
  const output = join(directory, 'configured-output/x86_64-pc-windows-msvc/release');
  mkdirSync(output, { recursive: true });
  writeFileSync(join(output, 'lexique-desktop.exe'), 'configured target application');
  const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], { cwd: directory, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.deepEqual(JSON.parse(readFileSync(join(directory, 'received.json'), 'utf8')),
    ['build', '--target', 'x86_64-pc-windows-msvc', '--', '--locked']);
  assert.equal(readFileSync(join(output, 'dictionary/core-pilot-79/resource.txt'), 'utf8'), 'desktop-core-pilot');
}));

test('unsupported Tauri test and bench profiles fail before building', () => fixture((directory, cli) => {
  writeFileSync(cli, `require('node:fs').writeFileSync('cli-started', 'unexpected build');`);
  for (const profile of ['test', 'bench']) {
    const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs', '--profile', profile], { cwd: directory, encoding: 'utf8' });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /Tauri.*profile/);
    assert.ok(!existsSync(join(directory, 'cli-started')));
  }
}));

test('a successful CLI without an application or prepared resource remains a failed build', () => fixture((directory, cli) => {
  writeFileSync(cli, 'process.exit(0);');
  rmSync(join(directory, 'target/release/lexique-desktop' + (process.platform === 'win32' ? '.exe' : '')));
  const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], { cwd: directory, encoding: 'utf8' });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /lexique-desktop/);
  assert.ok(!existsSync(join(directory, 'target/release/dictionary')));
  writeFileSync(join(directory, 'target/release/lexique-desktop' + (process.platform === 'win32' ? '.exe' : '')), 'application fixture');
  rmSync(join(directory, 'target/desktop-conjugation-v6-stats'), { recursive: true });
  const missingResource = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], { cwd: directory, encoding: 'utf8' });
  assert.equal(missingResource.status, 1);
  assert.match(missingResource.stderr, /desktop-conjugation-v6-stats/);
}));

test('an invalid Cargo output configuration fails before invoking the desktop CLI', () => fixture((directory, cli) => {
  writeFileSync(cli, `require('node:fs').writeFileSync('cli-started', 'unexpected build');`);
  const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], {
    cwd: directory, encoding: 'utf8', env: { ...process.env, CARGO_TARGET_DIR: '' },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Cargo metadata failed/);
  assert.ok(!existsSync(join(directory, 'cli-started')));
}));

test('CLI failure remains a failed build', () => fixture((directory, cli) => {
  writeFileSync(cli, `console.error('native build failed'); process.exit(19);`);
  const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], { cwd: directory, encoding: 'utf8' });
  assert.equal(result.status, 19);
  assert.match(result.stderr, /native build failed/);
}));

test('OAuth input uses a temporary alias and is cleaned after success or failure', () => fixture((directory, cli) => {
  const original = join(directory, 'client_secret_fixture.apps.googleusercontent.com.json');
  const bytes = '{"installed":{"client_id":"fixture.apps.googleusercontent.com"}}';
  writeFileSync(original, bytes);
  writeFileSync(cli, `const fs = require('node:fs');
    const path = process.env.LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG;
    fs.writeFileSync('received.json', JSON.stringify({ path, bytes: fs.readFileSync(path, 'utf8') }));
    process.exit(Number(process.env.FIXTURE_EXIT));`);
  for (const status of [0, 19]) {
    const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], {
      cwd: directory, encoding: 'utf8',
      env: { ...process.env, LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG: original, FIXTURE_EXIT: String(status) },
    });
    assert.equal(result.status, status, result.stdout + result.stderr);
    const received = JSON.parse(readFileSync(join(directory, 'received.json'), 'utf8'));
    assert.equal(received.bytes, bytes);
    assert.notEqual(received.path, original);
    assert.ok(!received.path.includes('fixture.apps.googleusercontent.com'));
    assert.ok(!existsSync(dirname(received.path)));
    assert.equal(readFileSync(original, 'utf8'), bytes);
  }
  const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], {
    cwd: directory, encoding: 'utf8',
    env: { ...process.env, LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG: `${original}.missing` },
  });
  assert.equal(result.status, 1);
  assert.ok(!result.stderr.includes(original));
}));

test('OAuth staging errors preserve sanitized failure categories', () => fixture((directory, cli) => {
  writeFileSync(cli, 'process.exit(0);');
  const oversized = join(directory, 'private-client-secret.json');
  writeFileSync(oversized, 's'.repeat(16_385));
  const cases = [[oversized, 'configuration-too-large'], [oversized + '.missing', 'configuration-not-found'], [directory, 'configuration-not-a-file']];
  for (const [path, category] of cases) {
    const result = spawnSync(process.execPath, ['scripts/build-desktop.mjs'], {
      cwd: directory, encoding: 'utf8', env: { ...process.env, LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG: path },
    });
    assert.equal(result.status, 1);
    assert.match(result.stderr, new RegExp(category));
    assert.ok(!result.stderr.includes(directory));
    assert.ok(!result.stderr.includes('private-client-secret'));
  }
}));

test('OAuth copy failures preserve categories without exposing their cause', () => fixture((directory, cli) => {
  writeFileSync(cli, 'process.exit(0);');
  const original = join(directory, 'private-client-secret.json');
  writeFileSync(original, '{}');
  const preload = join(directory, 'fail-copy.mjs');
  writeFileSync(preload, `import fs from 'node:fs';
    import { syncBuiltinESMExports } from 'node:module';
    fs.copyFileSync = () => { throw Object.assign(new Error('private-client-secret sensitive cause'), { code: process.env.FIXTURE_CODE }); };
    syncBuiltinESMExports();`);
  for (const [code, category] of [['EACCES', 'permission-denied'], ['EIO', 'io-error'], ['OTHER', 'filesystem-error']]) {
    const result = spawnSync(process.execPath, ['--import', pathToFileURL(preload).href, 'scripts/build-desktop.mjs'], {
      cwd: directory, encoding: 'utf8', env: { ...process.env, LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG: original, FIXTURE_CODE: code },
    });
    assert.equal(result.status, 1);
    assert.match(result.stderr, new RegExp('configuration-copy/' + category));
    assert.ok(!result.stderr.includes(directory));
    assert.ok(!result.stderr.includes('private-client-secret'));
    assert.ok(!result.stderr.includes('sensitive cause'));
  }
}));
