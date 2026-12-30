import assert from 'node:assert/strict';
import { test, after } from 'node:test';
import { createRequire } from 'node:module';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, basename } from 'node:path';

const require = createRequire(new URL('../apps/desktop/package.json', import.meta.url));
const { build } = await import(pathToFileURL(require.resolve('vite')).href);
const directory = await mkdtemp(join(tmpdir(), 'lexique-web-sync-'));
after(() => rm(directory, { recursive: true, force: true }));
async function source(path) {
  const result = await build({ configFile: false, logLevel: 'silent',
    build: { write: false, minify: false, target: 'es2022',
      lib: { entry: fileURLToPath(new URL(path, import.meta.url)), formats: ['es'], fileName: 'test.mjs' },
      rollupOptions: { output: { inlineDynamicImports: true } } } });
  const compiled = join(directory, basename(path).replace(/\.ts$/u, '.mjs'));
  const chunks = (Array.isArray(result) ? result : [result]).flatMap((output) => output.output).filter((output) => output.type === 'chunk');
  assert.equal(chunks.length, 1);
  await writeFile(compiled, chunks[0].code);
  return import(pathToFileURL(compiled).href);
}
const { AutomaticSync } = await source('../apps/desktop/src/web/automatic-sync.ts');
const { resequenceOperations } = await source('../apps/desktop/src/web/sync-pull.ts');
const { readState } = await source('../apps/desktop/src/web/state.ts');

function automatic(t, overrides = {}) {
  const priorWindow = globalThis.window, priorDocument = globalThis.document;
  const priorNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  globalThis.window = { addEventListener() {}, removeEventListener() {}, clearTimeout() {}, setTimeout: () => 1 };
  globalThis.document = { addEventListener() {}, removeEventListener() {} };
  Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { onLine: true } });
  t.after(() => { sync.close(); globalThis.window = priorWindow; globalThis.document = priorDocument;
    if (priorNavigator) Object.defineProperty(globalThis, 'navigator', priorNavigator); else delete globalThis.navigator; });
  const errors = [], recovered = [];
  const host = { pendingWork: async () => ({ pending: 0, ratings: 0, signature: '' }), checkAccount: async () => true,
    sync: { subscribe: async () => () => {}, refresh: async () => ({}), status: async () => ({ state: 'synced' }) }, ...overrides };
  const sync = new AutomaticSync(host, (message) => errors.push(message), () => recovered.push(true));
  return { sync, errors, host, recovered };
}

test('automatic sync reports a failed pending-work read', async (t) => {
  const { sync, errors } = automatic(t, { pendingWork: async () => { throw new Error('pending read failed'); } });
  await sync.committed();
  assert.equal(errors.length, 1);
  assert.match(errors[0], /pending read failed/);
});
test('automatic sync reports failed refresh and retry status reads', async (t) => {
  const { sync, errors, host } = automatic(t);
  host.sync.refresh = async () => { throw new Error('refresh failed'); };
  host.sync.status = async () => { throw new Error('status failed'); };
  await sync.start();
  assert.equal(errors.length, 2);
  assert.match(errors[0], /refresh failed/);
  assert.match(errors[1], /status failed/);
});

test('automatic sync clears its alert only after a successful cloud operation', async (t) => {
  const { sync, errors, host, recovered } = automatic(t);
  host.sync.refresh = async () => ({ folder_id: 'remote', state: 'synced' });
  host.sync.manual = async () => { throw new Error('cloud unavailable'); };
  await sync.start();
  assert.equal(errors.length, 1);
  assert.equal(recovered.length, 0);
  host.sync.manual = async () => {};
  await sync.run('pull');
  assert.equal(recovered.length, 1);
});

test('an upload with no pending work preserves a previous pull failure', async (t) => {
  const { sync, errors, host, recovered } = automatic(t);
  host.sync.refresh = async () => ({ folder_id: 'remote', state: 'synced', pending: 0 });
  host.sync.manual = async () => { throw new Error('cloud unavailable'); };
  host.sync.upload = async () => assert.fail('No upload is needed');
  await sync.start();
  assert.match(errors[0], /cloud unavailable/);
  await sync.run('upload');
  assert.equal(recovered.length, 0);
  let uploaded = 0;
  host.sync.refresh = async () => ({ folder_id: 'remote', state: 'synced', pending: 1 });
  host.sync.upload = async () => { uploaded++; };
  await sync.run('upload');
  assert.equal(uploaded, 1);
  assert.equal(recovered.length, 1);
});

for (const mode of ['pull', 'upload']) test(`an unavailable account prevents automatic ${mode} and recovery`, async (t) => {
  const { sync, host, recovered } = automatic(t, { checkAccount: async () => false });
  const requests = [];
  host.sync.refresh = async () => ({ folder_id: 'remote', state: 'synced', pending: 1 });
  host.sync.manual = async () => requests.push('pull');
  host.sync.upload = async () => requests.push('upload');
  await sync.run(mode);
  assert.deepEqual(requests, []);
  assert.equal(recovered.length, 0);
});

test('resequence comparator treats colliding sequence numbers as equal', () => {
  class Records extends Array {
    sort(compare) {
      assert.equal(compare(this[0], this[1]), 0, 'Equal protocol sequences must compare equally');
      assert.equal(compare(this[1], this[0]), 0);
      return super.sort(compare);
    }
  }
  const records = Records.from([{ op_id: 'a', seq: '9007199254740993' }, { op_id: 'b', seq: '9007199254740993' },
    { op_id: 'c', seq: '9007199254740992' }]);
  const result = resequenceOperations(records, { dataset_id: 'target', epoch: 2 }, 'new-replica');
  assert.deepEqual(Array.from(result, (row) => [row.op_id, row.seq]), [['c', '1'], ['a', '2'], ['b', '3']]);
  assert.deepEqual(Array.from(records, (row) => row.seq), ['9007199254740993', '9007199254740993', '9007199254740992']);
});

for (const row of [
  { key: 'state', revision: 'invalid', records: 0, cards: 0, categories: 0 },
  { key: 'review_settings', value: { retention_percent: 0, new_limit: 20, review_limit: 200, new_cards_ignore_review_limit: false } },
  { key: 'review_scope', value: { kind: 'vocabulary', category_ids: [], include_uncategorized: false } },
  { key: 'save:broken', request: {}, result: {} },
  { key: 'grammar-save:broken', request: {}, result: {} },
  { key: 'pause:', value: true },
  { key: 'pause:NaN', value: true },
  { key: 'pause:0', value: false },
  { key: 'pause:9007199254740992', value: true },
  { key: 'pause:1 ', value: true },
  { key: 'pause:01', value: false },
  { key: 'pause:+1', value: true },
  { key: 'pause:1e0', value: true },
]) test(`persisted ${row.key} is rejected before learning uses invalid data`, async () => {
  const stores = new Map(['metadata', 'sync_state', 'vocabulary', 'grammar', 'categories', 'cards', 'ratings', 'retained_usage',
    'sync_settings_clock', 'sync_conflicts', 'sync_identities', 'memberships'].map((name) => [name, []]));
  stores.set('metadata', [row]);
  await assert.rejects(readState(undefined, stores), /metadata/);
});

test('canonical pause identities preserve enabled pauses and accept safe integer boundaries', async () => {
  const stores = new Map(['metadata', 'sync_state', 'vocabulary', 'grammar', 'categories', 'cards', 'ratings', 'retained_usage',
    'sync_settings_clock', 'sync_conflicts', 'sync_identities', 'memberships'].map((name) => [name, []]));
  stores.set('metadata', [{ key: 'pause:1', value: true }, { key: 'pause:2', value: false },
    { key: 'pause:9007199254740991', value: true }]);
  assert.deepEqual((await readState(undefined, stores)).paused, [1, Number.MAX_SAFE_INTEGER]);
});

function restoredVocabulary() {
  const reference = { dictionary_id: null, dictionary: 'legacy dictionary', version: '1', lookup_key: 'e\u0301cole',
    attribution: null, license: null, source_url: null, license_url: null, sha256: 'a'.repeat(64) };
  const record = { id: 1, headword: 'e\u0301cole', reference, digest: [{ pronunciations: [], grammar: [], translation: '学校', core: null }],
    import_source: null, notes: '', example_fr: '', example_zh: '', example_source: reference, example_sense: null,
    more_examples: [{ fr: 'une école', zh: '学校', source: reference, sense: null }], revision: 1, created_at: 1, updated_at: 1, category_ids: [] };
  const request = { operation: 'portable-save', headword: record.headword, notes: '', example_fr: '', example_zh: '',
    example_source: reference, example_sense: null, more_examples: record.more_examples, id: null, revision: null, category_ids: [] };
  const stores = new Map(['metadata', 'sync_state', 'vocabulary', 'grammar', 'categories', 'cards', 'ratings', 'retained_usage',
    'sync_settings_clock', 'sync_conflicts', 'sync_identities', 'memberships'].map((name) => [name, []]));
  stores.set('vocabulary', [record]);
  stores.set('metadata', [{ key: 'save:portable-save', request, result: { outcome: 'created', record } }]);
  return { stores, record, request };
}

test('previously restored portable vocabulary and save metadata remain readable without rewriting stored requests', async () => {
  const { stores, record, request } = restoredVocabulary();
  const state = await readState(undefined, stores);
  assert.equal(state.records[0].headword, 'école');
  assert.equal(state.records[0].reference.dictionary_id, undefined);
  assert.equal(state.records[0].reference.lookup_key, 'e\u0301cole');
  assert.equal(state.records[0].import_source, undefined);
  assert.equal(state.records[0].digest[0].core, undefined);
  assert.equal(state.saves[0].request.headword, request.headword);
  assert.equal(state.saves[0].request.example_source.dictionary_id, undefined);
  assert.equal(state.saves[0].result.record.more_examples[0].source.dictionary_id, undefined);
  assert.equal(state.saves[0].result.record.more_examples[0].sense, undefined);
  assert.equal(record.reference.dictionary_id, null);
  assert.equal(record.headword, 'e\u0301cole');
});

for (const field of ['dictionary_id', 'sha256']) test(`portable adaptation still rejects an invalid saved source ${field}`, async () => {
  const { stores, request } = restoredVocabulary();
  request.example_source[field] = 'invalid';
  await assert.rejects(readState(undefined, stores), /Invalid local metadata: save:portable-save/);
});
