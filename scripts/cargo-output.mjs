import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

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
  const target = option(args, '--target', '-t');
  const targetDirectory = option(args, '--target-dir');
  const profile = option(args, '--profile') ?? (args.includes('--debug') || args.includes('-d') ? 'dev' : 'release');
  const command = ['-B', '-X', 'utf8', fileURLToPath(new URL('cargo_output.py', import.meta.url)), '--profile', profile];
  if (target !== undefined) command.push('--target', target);
  if (targetDirectory !== undefined) command.push('--target-dir', targetDirectory);
  const result = spawnSync('python', command, { cwd, env, encoding: 'utf8' });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(result.stderr.trim());
  return JSON.parse(result.stdout);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    console.log(JSON.stringify(cargoOutput(process.argv.slice(2))));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
