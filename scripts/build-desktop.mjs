import { spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdtempSync, rmSync, rmdirSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = new URL('../', import.meta.url);
const env = { ...process.env };
let privateDirectory;
let result;
let staging = 'configuration-read';
try {
  if (env.LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG) {
    const input = statSync(env.LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG);
    if (!input.isFile()) throw new Error('configuration-not-a-file');
    if (input.size > 16_384) throw new Error('configuration-too-large');
    // Google download filenames contain the Client ID; keep them out of Cargo metadata.
    staging = 'temporary-directory';
    privateDirectory = mkdtempSync(join(tmpdir(), 'lexique-oauth-build-'));
    const alias = join(privateDirectory, 'google-oauth.json');
    staging = 'configuration-copy';
    copyFileSync(env.LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG, alias);
    env.LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG = alias;
  }
  // pnpm consumes forwarded separators; add Cargo's separator at the final process boundary.
  result = spawnSync(process.execPath, [
    fileURLToPath(new URL('apps/desktop/node_modules/@tauri-apps/cli/tauri.js', root)),
    'build', ...process.argv.slice(2), '--', '--locked',
  ], { cwd: fileURLToPath(root), stdio: 'inherit', env });
} catch (error) {
  const categories = new Map([
    ['ENOENT', 'configuration-not-found'],
    ['EACCES', 'permission-denied'],
    ['EPERM', 'permission-denied'],
    ['ENOSPC', 'insufficient-space'],
    ['EIO', 'io-error'],
  ]);
  const category = ['configuration-too-large', 'configuration-not-a-file'].includes(error.message)
    ? error.message : categories.get(error.code) ?? 'filesystem-error';
  console.error(`Could not stage Desktop OAuth build configuration: ${staging}/${category}`);
  result = { status: 1 };
} finally {
  if (privateDirectory) {
    rmSync(join(privateDirectory, 'google-oauth.json'), { force: true });
    rmdirSync(privateDirectory);
  }
}
if (result.error) console.error(result.error);
if (result.status === 0) {
  const args = process.argv.slice(2);
  const targetIndex = args.indexOf('--target');
  const target = targetIndex < 0 ? args.find((arg) => arg.startsWith('--target='))?.slice(9) : args[targetIndex + 1];
  const profile = args.includes('--debug') ? 'debug' : 'release';
  const output = new URL(`target/${target ? `${target}/` : ''}${profile}/`, root);
  for (const [prepared, destination] of [['desktop-dictionary-sample', 'dictionary'], ['desktop-core-pilot', 'dictionary/core-pilot-79'], ['desktop-conjugation-v6-stats', 'conjugation'], ['desktop-frequency-v1', 'frequency']]) {
    cpSync(new URL(`target/${prepared}/`, root), new URL(`${destination}/`, output), { recursive: true });
  }
  cpSync(new URL('resources/freedict-fra-eng-mdx-0.4.1/', root), new URL('dictionary/freedict-fra-eng-mdx/', output), { recursive: true });
}
process.exitCode = result.status ?? 1;
