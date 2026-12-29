import { spawnSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export function option(args, name, short) {
  let value;
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    if (arg === name || (short && arg === short)) {
      value = args[++index];
      if (!value || value.startsWith('-')) throw new Error(`Missing value for ${name}`);
    } else if (arg.startsWith(`${name}=`)) {
      value = arg.slice(name.length + 1);
      if (!value) throw new Error(`Missing value for ${name}`);
    }
  }
  return value;
}

export function cargoOutput(args, { cwd = process.cwd(), env = process.env } = {}) {
  const targetDir = option(args, '--target-dir');
  const metadataEnv = { ...env };
  if (targetDir !== undefined) metadataEnv.CARGO_TARGET_DIR = resolve(cwd, targetDir);
  const metadata = spawnSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked', '--offline'], {
    cwd, env: metadataEnv, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  });
  if (metadata.error) throw metadata.error;
  if (metadata.status !== 0) throw new Error(`Cargo metadata failed: ${metadata.stderr.trim()}`);
  const targetDirectory = JSON.parse(metadata.stdout).target_directory;
  if (typeof targetDirectory !== 'string' || !targetDirectory) throw new Error('Cargo metadata omitted target_directory');
  const target = option(args, '--target', '-t') ?? env.CARGO_BUILD_TARGET;
  const profile = option(args, '--profile') ?? (args.includes('--debug') || args.includes('-d') ? 'dev' : 'release');
  const profileDirectory = { dev: 'debug', test: 'debug', bench: 'release' }[profile] ?? profile;
  return { targetDirectory, target, profile, directory: join(targetDirectory, target || '', profileDirectory) };
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    console.log(JSON.stringify(cargoOutput(process.argv.slice(2))));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
