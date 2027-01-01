import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { coreSenseSchema } from '../apps/desktop/src/platform/dictionary.ts';

const source = JSON.parse(await readFile(new URL('../resources/core-source-304/source.json', import.meta.url), 'utf8'));
const bonsoir = source.entries.find((entry) => entry.headword === 'bonsoir');
const binding = bonsoir.planned_bindings.find((item) => item.pos === 'INT');
assert.deepEqual([binding.pos, binding.frozen_row], ['INT', 4_590]);
const template = source.entries.find((entry) => entry.senses.length > 0).senses[0].core;
const actualFrozenSense = structuredClone(template);
delete actualFrozenSense.gender;
delete actualFrozenSense.field_sources.gender;
Object.assign(actualFrozenSense, {
  sense_id: `core-304-${binding.frozen_row}-sense-1`, frozen_row: binding.frozen_row,
  headword: bonsoir.headword, source_headword: bonsoir.headword, pos: binding.pos,
});

test('core sense schema accepts the frozen INT, PRO and maximum row, rejects overflow and unknown POS', () => {
  assert.equal(coreSenseSchema.safeParse(actualFrozenSense).success, true);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense, frozen_row: 4_088 }).success, true);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense, frozen_row: 8_604 }).success, true);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense, frozen_row: 8_606 }).success, false);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense, pos: 'UNKNOWN' }).success, false);
  const certain = source.entries.find((entry) => entry.headword === 'certain');
  const pronoun = certain.planned_bindings.find((item) => item.pos === 'PRO');
  assert.deepEqual([pronoun.pos, pronoun.frozen_row], ['PRO', 4_790]);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense,
    sense_id: `core-304-${pronoun.frozen_row}-sense-1`, frozen_row: pronoun.frozen_row,
    headword: certain.headword, source_headword: certain.headword, pos: pronoun.pos,
  }).success, true);
});

test('core sense schema accepts the approved concernant adjective binding and rejects the next row', () => {
  const concernant = source.entries.find((entry) => entry.headword === 'concernant');
  const adjective = concernant.planned_bindings.find((item) => item.pos === 'ADJ');
  assert.equal(adjective.frozen_row, 8_605);
  const sense = {
    ...actualFrozenSense,
    sense_id: 'core-304-8605-sense-1',
    frozen_row: adjective.frozen_row,
    headword: concernant.headword,
    source_headword: concernant.headword,
    pos: adjective.pos,
  };
  assert.equal(coreSenseSchema.safeParse(sense).success, true);
  assert.equal(coreSenseSchema.safeParse({ ...sense, frozen_row: 8_606 }).success, false);
});
