import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import test from 'node:test';
import { prepareRustTests, runRustTests } from './test-rust.mjs';

const artifact = (executable, isTest = true) => ({
  reason: 'compiler-artifact', profile: { test: isTest }, executable,
});

test('backend execution runs V03 exclusively, each artifact once, three at a time, then doctests', async () => {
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
    assert.ok(active >= 0 && active <= 3);
  }
  assert.equal(maximum, 3);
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
  assert.equal(await runRustTests(['first', 'second', 'third', 'queued'], launch, 500), 1);
  assert.deepEqual(calls, ['first', 'second', 'third']);
  assert.ok(children.every((child) => child.exitCode !== null || child.signalCode !== null));
});

function processes(records, cargoExit = 0, listExit = 0) {
  const calls = [];
  const launch = (command, args, options) => {
    calls.push({ command, args });
    const script = command === 'cargo'
      ? `process.stdout.write(${JSON.stringify(records.map((r) => JSON.stringify(r)).join('\n'))}); process.exitCode=${cargoExit};`
      : `process.exitCode=${listExit};`;
    return spawn(process.execPath, ['-e', script], options);
  };
  return { calls, launch };
}

test('preparation lists only exact test artifacts and propagates process failures', async () => {
  const selected = processes([
    { reason: 'build-finished', success: true }, artifact('library', false),
    artifact(null), artifact('first'), artifact('first'), artifact('second'),
  ]);
  assert.equal(await prepareRustTests(selected.launch), 2);
  assert.deepEqual(selected.calls[0].args, [
    'test', '--locked', '-p', 'lexique-core', '-p', 'lexique-storage',
    '-p', 'lexique-dictionary', '-p', 'lexique-sync', '--no-run', '--message-format=json',
  ]);
  assert.deepEqual(selected.calls.slice(1), [
    { command: 'first', args: ['--list'] }, { command: 'second', args: ['--list'] },
  ]);
  const failedCargo = processes([artifact('first')], 7);
  await assert.rejects(prepareRustTests(failedCargo.launch), /Cargo.*failed \(7\)/);
  assert.equal(failedCargo.calls.length, 1);
  await assert.rejects(prepareRustTests(processes([artifact('first')], 0, 9).launch), /first \(9\)/);
  await assert.rejects(prepareRustTests(processes([]).launch), /no Rust test executables/);
  await assert.rejects(prepareRustTests(() => spawn(process.execPath + '.missing', [], { stdio: ['ignore', 'pipe', 'pipe'] })), /ENOENT/);
});
