import { spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdtempSync, rmSync, rmdirSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cargoOutput, option } from './cargo-output.mjs';

const root = new URL('../', import.meta.url);
const env = { ...process.env };
const args = process.argv.slice(2);
const separator = args.indexOf('--');
const tauriArgs = separator < 0 ? [...args] : args.slice(0, separator);
const cargoArgs = separator < 0 ? [] : args.slice(separator + 1);
// pnpm may consume the separator; these options belong to Cargo in either form.
for (let index = 0; index < tauriArgs.length; index += 1) {
  if (['--profile', '--target-dir'].includes(tauriArgs[index])) {
    cargoArgs.push(...tauriArgs.splice(index, 2));
    index -= 1;
  } else if (/^--(?:profile|target-dir)=/.test(tauriArgs[index])) {
    cargoArgs.push(...tauriArgs.splice(index, 1));
    index -= 1;
  }
}
let output;
let target;
try {
  const layout = cargoOutput(args, { cwd: fileURLToPath(root), env });
  output = layout.directory;
  target = layout.target;
  if (target && option(tauriArgs, '--target', '-t') === undefined) tauriArgs.push('--target', target);
  env.CARGO_TARGET_DIR = layout.targetDirectory;
  for (let index = 0; index < cargoArgs.length; index += 1) {
    if (cargoArgs[index] === '--target-dir') cargoArgs[++index] = layout.targetDirectory;
    else if (cargoArgs[index].startsWith('--target-dir=')) cargoArgs[index] = `--target-dir=${layout.targetDirectory}`;
  }
} catch (error) {
  console.error(`Could not resolve Desktop build output: ${error.message}`);
  process.exit(1);
}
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
    'build', ...tauriArgs, '--', ...cargoArgs, '--locked',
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
  const windows = target ? target.includes('windows') : process.platform === 'win32';
  const executable = join(output, `lexique-desktop${windows ? '.exe' : ''}`);
  if (!statSync(executable).isFile()) throw new Error(`Desktop application is not a file: ${executable}`);
  for (const [prepared, destination] of [['desktop-dictionary-sample', 'dictionary'], ['desktop-core-pilot', 'dictionary/core-pilot-79'], ['desktop-conjugation-v6-stats', 'conjugation'], ['desktop-frequency-v1', 'frequency']]) {
    cpSync(new URL(`target/${prepared}/`, root), join(output, destination), { recursive: true });
  }
  cpSync(new URL('resources/freedict-fra-eng-mdx-0.4.1/', root), join(output, 'dictionary/freedict-fra-eng-mdx'), { recursive: true });
}
process.exitCode = result.status ?? 1;
