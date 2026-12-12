import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, mkdirSync, copyFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import test from 'node:test';

const root = fileURLToPath(new URL('../', import.meta.url));

function fixture(run) {
  const directory = mkdtempSync(join(tmpdir(), 'lexique-build-'));
  try {
    mkdirSync(join(directory, 'scripts'));
    for (const name of ['desktop-dictionary-sample', 'desktop-core-pilot', 'desktop-conjugation-v6-stats', 'desktop-frequency-v1']) {
      mkdirSync(join(directory, 'target', name), { recursive: true });
      writeFileSync(join(directory, 'target', name, 'resource.txt'), name);
    }
    mkdirSync(join(directory, 'resources/freedict-fra-eng-mdx-0.4.1'), { recursive: true });
    writeFileSync(join(directory, 'resources/freedict-fra-eng-mdx-0.4.1/freedict-fra-eng-0.4.1.mdx'), 'FreeDict MDX fixture');
    copyFileSync(join(root, 'scripts/build-desktop.mjs'), join(directory, 'scripts/build-desktop.mjs'));
    const config = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
    writeFileSync(join(directory, 'package.json'), JSON.stringify(config));
    const cli = join(directory, 'apps/desktop/node_modules/@tauri-apps/cli/tauri.js');
    mkdirSync(dirname(cli), { recursive: true });
    return run(directory, cli);
  } finally {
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
  assert.equal(readFileSync(join(directory, 'target/debug/dictionary/freedict-fra-eng-mdx/freedict-fra-eng-0.4.1.mdx'), 'utf8'), 'FreeDict MDX fixture');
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
