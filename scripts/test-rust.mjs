import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';

const TIMEOUT_MS = 60_000;
const IS_WINDOWS = process.platform === 'win32';
const BACKEND_TARGETS = ['-p', 'lexique-core', '-p', 'lexique-storage', '-p', 'lexique-dictionary', '-p', 'lexique-sync'];
const targets = process.argv.includes('--mdict')
  ? ['--manifest-path', 'tools/mdict-probe/Cargo.toml']
  : process.argv.includes('--speech-cache')
    ? ['--release', '-p', 'lexique-desktop', '--test', 'speech_cache', '--', '--nocapture']
    : process.argv.includes('--desktop-lib')
      ? ['--release', '-p', 'lexique-desktop', '--lib', '--', '--nocapture', ...process.argv.slice(3)]
      : BACKEND_TARGETS;

function completion(child) {
  return new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', (code) => resolve(code ?? 1));
  });
}

export async function prepareRustTests(spawnProcess = spawn) {
  const compiler = spawnProcess('cargo', ['test', '--locked', ...BACKEND_TARGETS, '--no-run', '--message-format=json'], {
    stdio: ['ignore', 'pipe', 'inherit'], windowsHide: true,
  });
  const executables = new Set();
  const artifacts = (async () => {
    for await (const line of createInterface({ input: compiler.stdout })) {
      const artifact = JSON.parse(line);
      if (artifact.reason === 'compiler-artifact' && artifact.profile.test && artifact.executable) {
        executables.add(artifact.executable);
      }
    }
  })();
  const [code] = await Promise.all([completion(compiler), artifacts]);
  if (code !== 0) throw new Error(`Cargo Rust test preparation failed (${code}).`);
  if (executables.size === 0) throw new Error('Cargo returned no Rust test executables to prepare.');
  // Prepare measured Windows executable startup separately from the timed assertions.
  for (const executable of executables) {
    const code = await completion(spawnProcess(executable, ['--list'], { stdio: ['ignore', 'ignore', 'inherit'], windowsHide: true }));
    if (code !== 0) throw new Error(`Rust test executable preparation failed: ${executable} (${code})`);
  }
  return executables.size;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv.includes('--warmup')) {
    console.log(`Prepared ${await prepareRustTests()} Rust test executables; no tests executed.`);
  } else {
    const child = spawn('cargo', ['test', '--locked', ...targets], {
      stdio: 'inherit',
      detached: !IS_WINDOWS,
      windowsHide: true,
    });
    const timer = setTimeout(() => {
      console.error(`Rust tests exceeded the hard ${TIMEOUT_MS / 1000}-second limit.`);
      process.exitCode = 1;
      if (IS_WINDOWS) {
        const killer = spawn('taskkill.exe', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'inherit', windowsHide: true });
        killer.on('error', (error) => { console.error(error); child.kill('SIGKILL'); });
        return;
      }
      process.kill(-child.pid, 'SIGKILL');
    }, TIMEOUT_MS);
    child.on('error', (error) => {
      clearTimeout(timer);
      console.error(error);
      process.exitCode = 1;
    });
    child.on('exit', (code) => {
      clearTimeout(timer);
      process.exitCode = process.exitCode || (code ?? 1);
    });
  }
}
