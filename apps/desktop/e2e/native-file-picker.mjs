import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';

export function selectNativeFile(hostPid, executable, filename, filenameId) {
  const args = ['-NoProfile', '-NonInteractive', '-File', resolve('e2e/native-input-helper.ps1'), '-SourcePid', String(hostPid), '-SourceExecutable', executable];
  const run = (extra) => {
    const result = spawnSync('pwsh', [...args, ...extra], { windowsHide: true, encoding: 'utf8', timeout: 8000 });
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  };
  const controls = run(['-Action', 'picker-controls']);
  assert.equal(controls.pid, hostPid);
  assert.equal(controls.controls.filter((control) => control.class === 'Edit' && control.id === filenameId && control.visible && control.enabled).length, 1);
  const result = run(['-Action', 'picker-select', '-Text', filename, '-FilenameControlId', String(filenameId)]);
  assert.equal(result.dialog, controls.dialog);
  assert.equal(result.disappeared, true);
}
