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
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense, frozen_row: 8_609 }).success, true);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense, frozen_row: 8_610 }).success, false);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense, pos: 'UNKNOWN' }).success, false);
  const certain = source.entries.find((entry) => entry.headword === 'certain');
  const pronoun = certain.planned_bindings.find((item) => item.pos === 'PRO');
  assert.deepEqual([pronoun.pos, pronoun.frozen_row], ['PRO', 4_790]);
  assert.equal(coreSenseSchema.safeParse({ ...actualFrozenSense,
    sense_id: `core-304-${pronoun.frozen_row}-sense-1`, frozen_row: pronoun.frozen_row,
    headword: certain.headword, source_headword: certain.headword, pos: pronoun.pos,
  }).success, true);
});

test('core sense schema accepts the frozen generic article binding', () => {
  const de = source.entries.find((entry) => entry.headword === 'de');
  const article = de.planned_bindings.find((item) => item.pos === 'DET:ART');
  assert.deepEqual(article, { pos: 'DET:ART', frozen_row: 5_243 });
  assert.equal(coreSenseSchema.safeParse({
    ...actualFrozenSense, sense_id: 'core-304-5243-sense-1', frozen_row: article.frozen_row,
    headword: de.headword, source_headword: de.headword, pos: article.pos,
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
  assert.equal(coreSenseSchema.safeParse({ ...sense, frozen_row: 8_609 }).success, true);
  assert.equal(coreSenseSchema.safeParse({ ...sense, frozen_row: 8_610 }).success, false);
});

test('core sense schema accepts continue NOM at row 8606 and rejects row 8610', () => {
  const entry = source.entries.find((item) => item.headword === 'continue');
  const noun = entry.planned_bindings.find((item) => item.pos === 'NOM');
  assert.deepEqual(noun, { pos: 'NOM', frozen_row: 8_606 });
  assert.equal(entry.pending_pos.includes('NOM'), false);
  const sense = entry.senses.find((item) => item.core.sense_id === 'core-304-8606-sense-1').core;
  assert.equal(coreSenseSchema.safeParse(sense).success, true);
  assert.equal(coreSenseSchema.safeParse({ ...sense, frozen_row: 8_610 }).success, false);
});

test('core sense schema accepts all three approved batch 0030 bindings through row 8609', () => {
  for (const [headword, pos, row] of [
    ['contre', 'ADV', 8_607], ['contradictoire', 'NOM', 8_608], ['cool', 'NOM', 8_609],
  ]) {
    const entry = source.entries.find((item) => item.headword === headword);
    const binding = entry.planned_bindings.at(-1);
    assert.deepEqual(binding, { pos, frozen_row: row });
    assert.equal(entry.pending_pos.includes(pos), false);
    const senses = entry.senses.filter((item) => item.frozen_row === row);
    assert.ok(senses.length > 0);
    for (const sense of senses) {
      assert.equal(sense.core.pos, pos);
      assert.equal(coreSenseSchema.safeParse(sense.core).success, true);
    }
  }
  const overflow = { ...actualFrozenSense, frozen_row: 8_610 };
  assert.equal(coreSenseSchema.safeParse(overflow).success, false);
});
