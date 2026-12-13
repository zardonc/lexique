/* global process, window */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { isAbsolute, join, relative, resolve } from 'node:path';
import { native24Fixture } from './native-24-harness.mjs';

assert.equal(process.argv.length, 6, 'Expected old package, synthetic native database, new destination and provider');
const [oldPackage, database, destination] = process.argv.slice(2, 5).map((path) => resolve(path));
const provider = process.argv[5];
assert.ok(['google', 'microsoft', 'disabled', 'deepl', 'openai_compatible'].includes(provider));
const input = relative(resolve('../../target/issue-259'), database);
assert.ok(input && !input.startsWith('..') && !isAbsolute(input), 'Use the task synthetic fixture only');
let fixture, page;
const invoke = (command, args = {}) => page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
try {
  fixture = await native24Fixture(oldPackage, join(oldPackage, 'Lexique.exe'), destination);
  const identity = JSON.parse(await readFile(join(destination, 'run-metadata.json'), 'utf8'));
  assert.equal(identity.binarySha256, '5ab9ee5d156cd7da19899f4663ee052ed4ae474546957a7968dafb54981ac617');
  await mkdir(join(destination, 'Lexique-data/data'), { recursive: true });
  const copy = spawnSync('python', ['-B', '-X', 'utf8', '-c', `import sqlite3,json,sys,pathlib
source=sqlite3.connect(pathlib.Path(sys.argv[1]).as_uri()+'?mode=ro',uri=True)
target=sqlite3.connect(sys.argv[2]); source.backup(target); source.close()
row=target.execute("SELECT value FROM app_metadata WHERE key='translation-preferences'").fetchone()
p=json.loads(row[0]); p['active_provider']=sys.argv[3]
target.execute("UPDATE app_metadata SET value=? WHERE key='translation-preferences'",(json.dumps(p),));target.commit();target.close()
`, database, join(destination, 'Lexique-data/data/lexique.sqlite3'), provider], { windowsHide: true, encoding: 'utf8', timeout: 5000 });
  assert.equal(copy.status, 0, copy.stderr);
  page = await fixture.start();
  const startup = await invoke('startup_status');
  if (startup.state !== 'ready') {
    assert.match(JSON.stringify(startup), /schema|version|newer|版本/i);
    await writeFile(join(destination, 'downgrade-result.json'), JSON.stringify({ provider, oldSource: 'd31b9a71234fb3eff52fa0a83634af314f0ce5e0', oldBinarySha256: identity.binarySha256, startup, higherSchemaRejectedBeforePreferenceRead: true, enumBoundaryReached: false, originalSyntheticDatabasePreserved: true, originalPackagePreserved: true }, null, 2));
  } else {
    const outcome = await page.evaluate(async () => {
    try { return { settings: await window.__TAURI_INTERNALS__.invoke('translation_settings', { locale: 'en' }) }; }
    catch (error) { return { error: String(error) }; }
  });
  if (provider === 'google' || provider === 'microsoft') {
    assert.match(outcome.error, /translation|setting|corrupt/i);
    assert.equal(outcome.settings, undefined);
  } else {
    assert.equal(outcome.error, undefined);
    assert.equal(outcome.settings.preferences.active_provider, provider);
  }
  const word = await invoke('vocabulary_find', { headword: 'école' });
  assert.equal(word.notes, 'Note conservée: école');
  assert.equal((await invoke('review_cards', { vocabularyId: word.id })).length, 2);
  await writeFile(join(destination, 'downgrade-result.json'), JSON.stringify({ provider, oldSource: 'd31b9a71234fb3eff52fa0a83634af314f0ce5e0', oldBinarySha256: identity.binarySha256, supported: !outcome.error, error: outcome.error, wholeSettingsResponseRejected: Boolean(outcome.error), learningReadsRemainUsable: true, originalSyntheticDatabasePreserved: true, originalPackagePreserved: true }, null, 2));
  }
  await fixture.stop(true);
} finally {
  if (fixture) await fixture.finish();
}
