import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { basename } from 'node:path';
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

async function discoverRustTests() {
  const compiler = spawn('cargo', ['test', '--locked', ...BACKEND_TARGETS, '--no-run', '--message-format=json'], {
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
  return executables;
}

function terminate(child) {
  if (!child.pid) return;
  if (IS_WINDOWS) {
    const killer = spawn('taskkill.exe', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'inherit', windowsHide: true });
    killer.on('error', (error) => { console.error(error); child.kill('SIGKILL'); });
  } else {
    try {
      process.kill(-child.pid, 'SIGKILL');
    } catch (error) {
      // An exited process group can still be awaiting its stdio close event.
      if (error.code !== 'ESRCH') console.error(error);
    }
  }
}

export async function runRustTests(executables, spawnProcess = spawn, timeoutMs = TIMEOUT_MS) {
  const active = new Set();
  let failed = false;
  const timer = setTimeout(() => {
    console.error(`Rust tests exceeded the hard ${timeoutMs / 1000}-second limit.`);
    failed = true;
    for (const child of active) terminate(child);
  }, timeoutMs);
  async function execute(command, args) {
    let child;
    const started = performance.now();
    try {
      console.log(`Running Rust tests: ${command}`);
      child = spawnProcess(command, args, { stdio: 'inherit', detached: !IS_WINDOWS, windowsHide: true });
      active.add(child);
      if (await completion(child) !== 0) failed = true;
    } catch (error) {
      console.error(error);
      failed = true;
    } finally {
      active.delete(child);
      console.log(`Rust test finished: ${basename(command)} in ${((performance.now() - started) / 1000).toFixed(2)}s`);
    }
  }
  try {
    // V03 measures SQLite contention without competing test executable workloads.
    const preflight = [...executables].filter((executable) => /^preflight_24-/.test(basename(executable)));
    const queued = [...executables].filter((executable) => !preflight.includes(executable));
    // Start the longest storage suites before sync to avoid a late execution tail.
    const isLongestSuite = (executable) => /^(review|review_scope_undo|replica_membership|queue_cache|vocabulary)-/.test(basename(executable));
    const isLongSuite = (executable) => /^(review_scope|sync_engine|sync_remote|sync_gc|speech_work|core_pilot|conjugation)-/.test(basename(executable));
    const queue = [...queued.filter(isLongestSuite), ...queued.filter(isLongSuite),
      ...queued.filter((executable) => !isLongestSuite(executable) && !isLongSuite(executable))];
    for (const executable of preflight) {
      if (failed) break;
      await execute(executable, []);
    }
    async function worker() {
      while (!failed && queue.length) await execute(queue.shift(), []);
    }
    await Promise.all([worker(), worker(), worker(), worker()]);
    if (!failed) await execute('cargo', ['test', '--locked', ...BACKEND_TARGETS, '--doc']);
    return failed ? 1 : 0;
  } finally {
    clearTimeout(timer);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (targets === BACKEND_TARGETS) {
    process.exitCode = await runRustTests(await discoverRustTests());
  } else {
    const child = spawn('cargo', ['test', '--locked', ...targets], {
      stdio: 'inherit',
      detached: !IS_WINDOWS,
      windowsHide: true,
    });
    const timer = setTimeout(() => {
      console.error(`Rust tests exceeded the hard ${TIMEOUT_MS / 1000}-second limit.`);
      process.exitCode = 1;
      terminate(child);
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
