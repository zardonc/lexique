import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import test from 'node:test';
import { prepareRustTests } from './test-rust.mjs';

const artifact = (executable, isTest = true) => ({
  reason: 'compiler-artifact', profile: { test: isTest }, executable,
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
