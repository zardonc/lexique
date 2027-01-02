import { expect, test } from '@playwright/test';
import { dictionarySchema } from '../src/platform/dictionary';
import { snapshotFromLookup } from '../src/platform/vocabulary';
import { coreCatalog, coreLookup, coreSenses } from './core-fixture';
import { nativeFixture } from './native-fixture';

const article = { ...coreSenses[0], sense_id: 'core-304-5243-sense-1', frozen_row: 5243,
  headword: 'de', source_headword: 'de', pos: 'DET:ART' as const, ipa: 'də',
  definition_fr: 'Indique une absence devant un complément d’objet direct dans certaines phrases négatives.',
  meaning_en: 'Indicates absence before a direct object in certain negative sentences.',
  meaning_zh: '在某些否定句的直接宾语前表示没有。' };
const lookup = { ...coreLookup, entries: [{ ordinal: article.frozen_row, key: 'de',
  pronunciations: [article.ipa], grammar: [article.pos], senses: [], core_senses: [article] }] };

for (const labels of [
  { locale: 'en', query: 'French word or phrase', collect: 'Add to notebook', label: 'Article (DET:ART)' },
  { locale: 'fr', query: 'Mot ou expression en français', collect: 'Ajouter au carnet', label: 'Article (DET:ART)' },
  { locale: 'zh', query: '法语词或词组', collect: '加入生词本', label: '冠词 (DET:ART)' },
]) {
  test(`the frozen article POS remains readable in lookup and notebook draft in ${labels.locale}`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: labels.locale, theme: 'neo_ink' } }],
      dictionary_settings: [{ value: coreCatalog }], dictionary_lookup: [{ value: lookup }] });
    await page.goto('/');
    await page.getByLabel(labels.query, { exact: true }).fill('de');
    await page.getByLabel(labels.query, { exact: true }).press('Enter');
    await expect(page.locator('.dictionary-entry [data-sense-id="core-304-5243-sense-1"] h4')).toHaveText(labels.label);
    await page.getByRole('button', { name: labels.collect, exact: true }).click();
    await expect(page.locator('[data-sense-id="core-304-5243-sense-1"] h4')).toHaveText([labels.label, labels.label]);
    expect(snapshotFromLookup(dictionarySchema.parse(lookup)).digest[0].core).toEqual(article);
  });
}
