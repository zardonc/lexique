import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import test from 'node:test';
import { runRustTests } from './test-rust.mjs';

test('backend execution prioritizes long review and storage suites after exclusive V03', async () => {
  const calls = [];
  const executables = ['first', 'second', 'third', 'preflight_24-abcd.exe', 'review_scope_undo-abcd.exe',
    'queue_cache-abcd.exe', 'vocabulary-abcd.exe', 'review_scope-abcd.exe', 'review-abcd.exe', 'replica_membership-abcd.exe'];
  const launch = (command, args, options) => {
    calls.push(command);
    return spawn(process.execPath, ['-e', ''], options);
  };
  assert.equal(await runRustTests(executables, launch), 0);
  assert.deepEqual(calls.slice(0, 7), ['preflight_24-abcd.exe', 'review_scope_undo-abcd.exe',
    'queue_cache-abcd.exe', 'vocabulary-abcd.exe', 'review-abcd.exe', 'replica_membership-abcd.exe', 'review_scope-abcd.exe']);
});

test('backend execution starts long sync suites before shorter queued artifacts', async () => {
  const calls = [];
  const executables = ['first', 'second', 'sync_engine-abcd.exe', 'sync_remote-abcd.exe', 'sync_gc-abcd.exe', 'preflight_24-abcd.exe'];
  const launch = (command, args, options) => {
    calls.push(command);
    return spawn(process.execPath, ['-e', ''], options);
  };
  assert.equal(await runRustTests(executables, launch), 0);
  assert.deepEqual(calls.slice(0, 4), ['preflight_24-abcd.exe', 'sync_engine-abcd.exe', 'sync_remote-abcd.exe', 'sync_gc-abcd.exe']);
});

test('backend execution runs V03 exclusively, each artifact once, four at a time, then doctests', async () => {
  const events = [];
  const calls = [];
  const executables = ['first', 'preflight_24-abcd.exe', 'second', 'third', 'fourth'];
  const launch = (command, args, options) => {
    calls.push({ command, args });
    const child = spawn(process.execPath, ['-e', `
      console.log('start');
      setTimeout(() => { console.log('end'); }, 150);
    `], { ...options, stdio: ['ignore', 'pipe', 'inherit'] });
    child.stdout.on('data', (data) => {
      for (const event of String(data).trim().split(/\r?\n/)) events.push({ command, event });
    });
    return child;
  };
  assert.equal(await runRustTests(executables, launch), 0);
  assert.deepEqual(calls.map(({ command }) => command).sort(), [...executables, 'cargo'].sort());
  assert.deepEqual(events.slice(0, 2), [
    { command: 'preflight_24-abcd.exe', event: 'start' },
    { command: 'preflight_24-abcd.exe', event: 'end' },
  ]);
  let active = 0;
  let maximum = 0;
  for (const { event } of events) {
    active += event === 'start' ? 1 : -1;
    maximum = Math.max(maximum, active);
    assert.ok(active >= 0 && active <= 4);
  }
  assert.equal(maximum, 4);
  assert.deepEqual(events.slice(-2), [{ command: 'cargo', event: 'start' }, { command: 'cargo', event: 'end' }]);
  assert.deepEqual(calls.at(-1).args, [
    'test', '--locked', '-p', 'lexique-core', '-p', 'lexique-storage',
    '-p', 'lexique-dictionary', '-p', 'lexique-sync', '--doc',
  ]);
  assert.ok(calls.slice(0, -1).every(({ args }) => args.length === 0));
});

test('backend failures, signals and launch errors fail the gate and stop queued work', async () => {
  for (const script of ['process.exit(7)', 'process.kill(process.pid, "SIGKILL")', null]) {
    const calls = [];
    const launch = (command, args, options) => {
      calls.push(command);
      return spawn(script === null ? process.execPath + '.missing' : process.execPath,
        script === null ? [] : ['-e', script], options);
    };
    assert.equal(await runRustTests(['later', 'preflight_24-abcd.exe'], launch), 1);
    assert.deepEqual(calls, ['preflight_24-abcd.exe']);
  }
  assert.equal(await runRustTests(['first'], (command, args, options) =>
    spawn(process.execPath, ['-e', `process.exit(${command === 'cargo' ? 9 : 0})`], options)), 1);
});

test('one deadline includes preflight, parallel executables and doctests', async () => {
  const calls = [];
  const children = [];
  const launch = (command, args, options) => {
    calls.push(command);
    const child = spawn(process.execPath, ['-e', `setTimeout(() => {}, ${command === 'cargo' ? 800 : 200})`], options);
    children.push(child);
    return child;
  };
  assert.equal(await runRustTests(['first', 'preflight_24-abcd.exe', 'second'], launch, 1000), 1);
  assert.deepEqual(calls, ['preflight_24-abcd.exe', 'first', 'second', 'cargo']);
  assert.ok(children.every((child) => child.exitCode !== null || child.signalCode !== null));
});

test('timeout terminates every active process tree and leaves queued work unstarted', async () => {
  const calls = [];
  const children = [];
  const launch = (command, args, options) => {
    calls.push(command);
    const child = spawn(process.execPath, ['-e', `
      const { spawn } = require('node:child_process');
      spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'inherit', windowsHide: true });
      setInterval(() => {}, 1000);
    `], { ...options, stdio: ['ignore', 'pipe', 'pipe'] });
    children.push(child);
    return child;
  };
  assert.equal(await runRustTests(['first', 'second', 'third', 'fourth', 'queued'], launch, 500), 1);
  assert.deepEqual(calls, ['first', 'second', 'third', 'fourth']);
  assert.ok(children.every((child) => child.exitCode !== null || child.signalCode !== null));
});

test('POSIX timeout continues cleanup when an exited group is awaiting close', async () => {
  for (const errorCode of ['ESRCH', 'EPERM']) {
    const child = spawn(process.execPath, ['--input-type=module', '-e', `
      import assert from 'node:assert/strict';
      import { EventEmitter } from 'node:events';
      Object.defineProperty(process, 'platform', { value: 'linux' });
      const { runRustTests } = await import(${JSON.stringify(new URL('./test-rust.mjs', import.meta.url).href)});
      const children = [];
      const killed = [];
      process.kill = (pid) => {
        killed.push(pid);
        if (pid === -1001) throw Object.assign(new Error('fixture ${errorCode}'), { code: '${errorCode}' });
        setImmediate(() => children[1].emit('close', null));
      };
      const launch = () => {
        const child = new EventEmitter();
        child.pid = 1001 + children.length;
        children.push(child);
        if (children.length === 1) setTimeout(() => {
          child.emit('exit', 0);
          setTimeout(() => child.emit('close', 0), 100);
        }, 5);
        return child;
      };
      const watchdog = setTimeout(() => process.exit(99), 2000);
      assert.equal(await runRustTests(['exited', 'running'], launch, 40), 1);
      clearTimeout(watchdog);
      assert.deepEqual(killed, [-1001, -1002]);
    `], { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    let errors = '';
    child.stderr.on('data', (data) => { errors += data; });
    const code = await new Promise((resolve) => child.once('close', resolve));
    assert.equal(code, 0, errors);
    assert.equal(errors.includes(`fixture ${errorCode}`), errorCode !== 'ESRCH');
  }
});
