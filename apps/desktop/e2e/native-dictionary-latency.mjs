/* global process, URL, WebSocket, fetch */
import assert from 'node:assert/strict';
import { cp, stat, writeFile } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { join, resolve, basename } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { native24Fixture } from './native-24-harness.mjs';

assert.ok(process.argv.length >= 8, 'Expected package, binary, conjugation, frequency, new destination and local MDX paths');
const [resources, binary, conjugation, frequency, destination, ...corpora] = process.argv.slice(2).map(path => resolve(path));
const fixture = await native24Fixture(resources, binary, destination);
await cp(conjugation, join(destination, 'conjugation'), { recursive: true });
await cp(frequency, join(destination, 'frequency'), { recursive: true });
let socket, next = 0;
const pending = new Map(), results = [];

function memory() {
  const result = spawnSync('pwsh', ['-NoProfile', '-NonInteractive', '-Command', `$p=Get-Process -Id ${fixture.hostPid()}; if($p.Path -ne '${join(destination, 'Lexique.exe').replaceAll("'", "''")}'){throw 'Owned process mismatch'}; $p | Select-Object WorkingSet64,PeakWorkingSet64,PrivateMemorySize64,PeakPagedMemorySize64 | ConvertTo-Json -Compress`], { windowsHide: true, encoding: 'utf8', timeout: 4000 });
  assert.equal(result.status, 0, result.stderr); return JSON.parse(result.stdout);
}

async function measure(source, phase) {
  const before = memory();
  const measured = await evaluate(`(async () => {
    const timings = []; let value;
    for (let index = 0; index < 21; index++) {
      const started = performance.now();
      value = await window.__TAURI_INTERNALS__.invoke('dictionary_lookup', { key: 'ETRE', dictionary_id: ${JSON.stringify(source.id)} });
      timings.push(performance.now() - started);
    }
    const candidateStarted = performance.now();
    const candidate = await window.__TAURI_INTERNALS__.invoke('dictionary_lookup', { key: 'être', dictionary_id: ${JSON.stringify(source.id)}, allow_approximate: false });
    const candidate_ms = performance.now() - candidateStarted;
    return { timings, sha256: value.sha256, match_kind: value.match_kind, candidates: value.approximate_candidates,
      keys: value.entries.map(entry => entry.key), records: value.entries.length,
      bodyBytes: value.entries.reduce((sum, entry) => sum + new TextEncoder().encode(entry.html ?? '').length, 0),
      canonicalCandidate: { ms: candidate_ms, match_kind: candidate.match_kind, keys: candidate.entries.map(entry => entry.key), records: candidate.entries.length,
        bodyBytes: candidate.entries.reduce((sum, entry) => sum + new TextEncoder().encode(entry.html ?? '').length, 0) } };
  })()`);
  const after = memory();
  results.push({ dictionary: source.title, id: source.id, phase, before, after, ...measured });
  assert.equal(measured.match_kind, 'approximate');
  assert.ok(measured.records > 0 && measured.bodyBytes > 0, 'Measure a matching real body');
  assert.ok(measured.records <= 200 && measured.bodyBytes <= 4 * 1024 * 1024);
  assert.ok(measured.timings[0] <= 1500, `First approximate IPC query: ${measured.timings[0]}ms exceeds 1500ms`);
  assert.ok(Math.max(...measured.timings.slice(1)) <= 250, 'Cached approximate IPC query exceeds 250ms');
  assert.equal(measured.canonicalCandidate.match_kind, 'exact');
  assert.ok(measured.canonicalCandidate.keys.every(key => key === 'être'));
  assert.ok(measured.canonicalCandidate.records > 0 && measured.canonicalCandidate.records <= 200);
  assert.ok(measured.canonicalCandidate.bodyBytes > 0 && measured.canonicalCandidate.bodyBytes <= 4 * 1024 * 1024);
  assert.ok(measured.canonicalCandidate.ms <= 250, 'Cached canonical candidate body IPC exceeds 250ms');
  assert.ok(after.PeakWorkingSet64 - before.WorkingSet64 <= 512 * 1024 * 1024, 'Host growth exceeds two 256MiB reader/index bounds');
  assert.ok(after.PeakPagedMemorySize64 - before.PrivateMemorySize64 <= 512 * 1024 * 1024, 'Host private commit growth exceeds two reader/index bounds');
}

function send(method, params = {}) {
  const id = ++next;
  return new Promise((done, reject) => { pending.set(id, { done, reject }); socket.send(JSON.stringify({ id, method, params })); });
}
async function evaluate(expression) {
  const value = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  assert.equal(value.exceptionDetails, undefined, JSON.stringify(value.exceptionDetails));
  return value.result?.value;
}
async function start() {
  const endpoint = new URL(await fixture.startHost());
  let target;
  for (let attempt = 0; attempt < 100; attempt++) {
    const tabs = await (await fetch(`http://${endpoint.host}/json/list`)).json();
    target = tabs.find(tab => tab.type === 'page' && tab.url.startsWith('http://tauri.localhost'));
    if (target) break;
    await delay(100);
  }
  assert.ok(target, 'Own WebView2 application target must finish its initial navigation');
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, reject) => { socket.onopen = done; socket.onerror = reject; });
  socket.onmessage = event => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      const { done, reject } = pending.get(message.id); pending.delete(message.id);
      if (message.error) reject(new Error(JSON.stringify(message.error))); else done(message.result);
    }
  };
  socket.onclose = () => { for (const { reject } of pending.values()) reject(new Error('CDP disconnected')); pending.clear(); };
  // Network debugger events duplicate large binary uploads; observe only DOM and scalar IPC results.
  await send('Runtime.enable');
  await send('DOM.enable');
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await evaluate("Boolean(window.__TAURI_INTERNALS__) && document.readyState === 'complete' && Boolean(document.querySelector('nav button'))")) return;
    await delay(100);
  }
  throw new Error('Own WebView2 navigation did not finish');
}
async function waitFor(expression, label) {
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await evaluate(expression)) return;
    await delay(100);
  }
  assert.fail(label);
}
async function click(selector) {
  const point = await evaluate(`(() => { const element = document.querySelector(${JSON.stringify(selector)}); element.scrollIntoView(); const rect = element.getBoundingClientRect(); return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 }; })()`);
  for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, ...point, button: 'left', clickCount: 1 });
}
async function stop() {
  await fixture.stop(true, async () => {
    try { await evaluate("window.__TAURI_INTERNALS__.invoke('finish_close')"); }
    catch (error) { assert.match(String(error), /disconnected/); }
  });
  socket?.close();
}

try {
  await start();
  await click('.sidebar [data-page="7"]');
  await waitFor("Boolean(document.querySelector('.settings-menu [data-settings-group=\"dictionaries\"]'))", 'Dictionary settings menu must appear');
  await click('.settings-menu [data-settings-group="dictionaries"]');
  await waitFor("Boolean(document.querySelector('#dictionary-import'))", 'Dictionary import input must appear');
  for (const path of corpora) {
    const { root } = await send('DOM.getDocument');
    const { nodeId } = await send('DOM.querySelector', { nodeId: root.nodeId, selector: '#dictionary-import' });
    assert.ok(nodeId > 0, 'Current import input has a CDP node');
    await send('DOM.setFileInputFiles', { nodeId, files: [path] });
    let imported;
    for (let attempt = 0; attempt < 200; attempt++) {
      imported = await evaluate(`Array.from(document.querySelectorAll('.dictionary-settings li span')).some(span => span.textContent === ${JSON.stringify(basename(path))}) && !document.querySelector('#dictionary-import').disabled`);
      if (imported) break;
      await delay(100);
    }
    assert.ok(imported, 'Native MDX import must finish and enable its controls');
  }
  const sources = await evaluate("window.__TAURI_INTERNALS__.invoke('dictionary_settings')");
  assert.equal(sources.length, corpora.length + 3);
  const mdx = sources.filter(item => item.id !== 'builtin' && item.id !== 'builtin-core');
  for (const source of mdx) {
    await stop(); await start();
    await measure(source, 'new process/parser/folded index');
  }
  assert.equal(mdx.length, 3, 'Use bundled and both real custom dictionaries');
  for (const index of [1, 0, 2]) await measure(mdx[index], 'three-source parser eviction and reload');
  const inputs = await Promise.all(corpora.map(async path => ({ path, bytes: (await stat(path)).size })));
  await writeFile(join(destination, 'result.json'), JSON.stringify({ mode: 'approximate-latency', inputs, results, passed: true }, null, 2));
  process.stdout.write(JSON.stringify({ mode: 'approximate-latency', results }) + '\n');
  await stop();
} finally {
  if (results.length) await writeFile(join(destination, 'measurements.json'), JSON.stringify(results, null, 2));
  socket?.close(); await fixture.finish();
}
