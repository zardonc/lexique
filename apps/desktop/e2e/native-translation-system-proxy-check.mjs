/* global process */
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';

assert.equal(process.argv.length, 4, 'Expected native test binary and evidence directory');
const [binary, evidence] = process.argv.slice(2).map((path) => resolve(path));
const requests = [];
const server = createServer();
server.on('connect', (request, socket) => {
  requests.push(request.url);
  socket.end('HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n');
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const registry = `Software\\LexiqueIssue259-${randomUUID()}`;
const script = join(evidence, 'process-proxy.ps1');
await writeFile(script, `param([string]$Binary,[string]$Registry,[int]$Port)
$ErrorActionPreference='Stop'
if($Registry -notmatch '^Software\\\\LexiqueIssue259-[a-f0-9-]+$'){throw 'Task registry root rejected'}
$taskCurrent='HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings'
$taskBefore=Get-ItemProperty -LiteralPath $taskCurrent | Select-Object ProxyEnable,ProxyServer,ProxyOverride,AutoConfigURL
$taskOwned='HKCU:\\'+$Registry
if(Test-Path -LiteralPath $taskOwned){throw 'Task registry root already exists'}
try {
  $taskSettings=$taskOwned+'\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings'
  New-Item -Path $taskSettings -Force | Out-Null
  New-ItemProperty -LiteralPath $taskSettings -Name ProxyEnable -PropertyType DWord -Value 1 | Out-Null
  New-ItemProperty -LiteralPath $taskSettings -Name ProxyServer -PropertyType String -Value ('127.0.0.1:'+$Port) | Out-Null
  New-ItemProperty -LiteralPath $taskSettings -Name ProxyOverride -PropertyType String -Value '' | Out-Null
  $env:LEXIQUE_TEST_OS_PROXY_ROOT=$Registry
  & $Binary 'translation_google::tests::system_proxy::configured_os_proxy_route' --exact --ignored --nocapture
  $taskExit=$LASTEXITCODE
} finally {
  Remove-Item -LiteralPath $taskOwned -Recurse -Force
  $taskAfter=Get-ItemProperty -LiteralPath $taskCurrent | Select-Object ProxyEnable,ProxyServer,ProxyOverride,AutoConfigURL
  if(($taskBefore | ConvertTo-Json -Compress) -ne ($taskAfter | ConvertTo-Json -Compress)){throw 'Machine proxy settings changed'}
  if(Test-Path -LiteralPath $taskOwned){throw 'Task registry subtree remains'}
}
exit $taskExit
`);
let stdout = '', stderr = '';
const env = { ...process.env };
for (const name of ['HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY', 'NO_PROXY', 'http_proxy', 'https_proxy', 'all_proxy', 'no_proxy']) delete env[name];
try {
  const child = spawn('pwsh', ['-NoProfile', '-NonInteractive', '-File', script, '-Binary', binary, '-Registry', registry, '-Port', String(server.address().port)], { windowsHide: true, env });
  child.stdout.on('data', (bytes) => { stdout += bytes; }); child.stderr.on('data', (bytes) => { stderr += bytes; });
  const code = await new Promise((done, reject) => { child.once('error', reject); child.once('exit', done); });
  await writeFile(join(evidence, 'process-proxy-native.log'), stdout + stderr);
  assert.equal(code, 0, stderr || stdout);
  assert.ok(requests.includes('translate.googleapis.com:443'));
  assert.ok(requests.includes('edge.microsoft.com:443'));
  await writeFile(join(evidence, 'configured-os-proxy.json'), JSON.stringify({ nativeOsProxyDetection: true, scope: 'test process registry mapping', connectTargets: requests, rejectedConnectsVisible: true, tlsInterception: false, machineSettingsPreserved: true, taskRegistryRemoved: true, privateValuesRecorded: false }, null, 2));
} finally {
  server.closeAllConnections(); await new Promise((done) => server.close(done));
}
