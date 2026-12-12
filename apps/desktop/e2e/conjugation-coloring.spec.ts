import { chooseInterface } from './interface-controls';
import { expect, test } from '@playwright/test';
import { dictionary, nativeFixtureSetup } from './native-fixture';
import coloring from './fixtures/conjugation-coloring.json' with { type: 'json' };
import pronominal from './fixtures/conjugation-pronominal.json' with { type: 'json' };
import simple from './fixtures/conjugation.json' with { type: 'json' };
import ordinary from './fixtures/conjugation-ordinary.json' with { type: 'json' };
import defaultOrder from './fixtures/conjugation-order.json' with { type: 'json' };
import etre from './fixtures/conjugation-etre.json' with { type: 'json' };
import avoir from './fixtures/conjugation-avoir.json' with { type: 'json' };

test.beforeEach(async ({ page }) => {
  await nativeFixtureSetup(page, ({ data, order, emptyDictionary }) => {
    function preferences(choice?: { mode: string }) {
      const failure = localStorage.getItem('conjugation-failure');
      if (choice) {
        if (failure === 'write') throw 'Coloring preference storage is read-only';
        if (failure === 'mismatch') return { mode: 'ending' };
        localStorage.setItem('conjugation-mode', choice.mode);
      } else if (failure === 'read') throw 'Saved coloring preference is unreadable';
      return { mode: localStorage.getItem('conjugation-mode') ?? 'ending' };
    }
    const native = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: { key?: string; preferences?: { mode: string } }) => Promise<unknown> };
    native.invoke = async (command: string, args?: { key?: string; preferences?: { mode: string } }) => {
      const systemReplies = { runtime_status: () => ({ version: '0.1.0', schemaVersion: 17, storage: 'sqlite', audioMigration: { pending: 0, failed: 0 } }),
        interface_preferences: () => Reflect.get(args ?? {}, 'preferences') ?? { locale: 'zh', theme: 'neo_ink' } }; if (Object.hasOwn(systemReplies, command)) return Reflect.get(systemReplies, command)();
      if (command === 'conjugation_preferences') return preferences(args?.preferences);
      if (command === 'conjugation_block_order') return order;
      if (command === 'dictionary_lookup') return emptyDictionary;
      const table = data[args?.key as keyof typeof data];
      return command === 'conjugation_lookup' ? { match_kind: 'exact', query: args?.key, tables: table ? [table] : [] } : null;
    };
  }, { data: {
    'nous avions lavé': coloring.laver, lavais: coloring.laver, finir: coloring.finir, 'ai été': etre, avoir,
    'se laver': pronominal['se laver'].tables[0], 'lave-toi': pronominal['se laver'].tables[0],
    'sois-toi lavé': pronominal['se laver'].tables[0], 'nous nous étions lavées': pronominal['se laver'].tables[0],
    'en se lavant': pronominal['se laver'].tables[0], 'que je me lave': pronominal['se laver'].tables[0],
    'va-t’en': pronominal['va-t’en'].tables[0],
    paie: simple.paie.tables[0], 'je suis allée': ordinary['je suis allée'].tables[0],
  }, order: defaultOrder, emptyDictionary: { ...dictionary, entries: [] } });
  await page.goto('/'); await chooseInterface(page, 'locale', 'en');
  await page.getByRole('button', { name: 'Conjugation', exact: true }).click();
});

test('three direct modes color the specified parts and preserve match and priority cues', async ({ page }, testInfo) => {
  const input = page.getByLabel('French verb or simple form');
  const ending = page.getByRole('button', { name: 'Ending', exact: true });
  await expect(ending).toHaveAttribute('aria-pressed', 'true');
  await input.fill('nous avions lavé'); await input.press('Enter');
  const match = page.locator('[data-tense=PQP] .conjugation-expression[data-matched=true]');
  await expect(match).toHaveText(['nous avions lavé']);
  await expect(match.locator('.conjugation-colored')).toHaveText(['é']);
  for (const [label, expected] of [['Off', []], ['Stem+ending', ['avions lav', 'é']], ['Ending', ['é']]] as const) {
    const choice = page.getByRole('button', { name: label, exact: true });
    await choice.focus(); await choice.press('Space');
    await expect(choice).toHaveAttribute('aria-pressed', 'true');
    await expect(match.locator('.conjugation-colored')).toHaveText([...expected]);
    if (label !== 'Off') {
      const suffix = match.locator('[data-mode=ending]');
      await expect(suffix).toHaveCSS('font-style', 'normal');
      await expect(suffix).toHaveCSS('text-decoration-line', 'underline');
      await expect(suffix).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    }
    if (label === 'Stem+ending') await expect(match.locator('[data-mode=verbal]')).not.toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    await expect(page.locator('.conjugation-cell[data-matched=true] .conjugation-match')).toContainText('✓ Exact match');
    await expect(page.locator('.conjugation-block[data-priority=true]')).toHaveCount(7);
    await expect(match).toHaveCSS('text-decoration-line', 'underline');
  }
  await input.fill('lavais'); await input.press('Enter');
  await expect(page.locator('.conjugation-expression[data-matched=true] .conjugation-colored')).toHaveText(['ais', 'ais']);
  await expect(page.locator('.conjugation-expression[data-matched=true] .conjugation-colored').first()).toHaveCSS('color', 'rgb(174, 54, 42)');
  await page.screenshot({ path: testInfo.outputPath('ending-mode.png') });
});

test('prototype coloring separates être stem and ending with compact controls on the right', async ({ page }, testInfo) => {
  await page.getByLabel('French verb or simple form').fill('ai été');
  await page.getByRole('button', { name: 'Look up conjugation', exact: true }).click();
  await page.getByRole('button', { name: 'Stem+ending', exact: true }).click();
  const match = page.locator('[data-tense=PC] .conjugation-expression[data-matched=true]');
  await expect(page.getByRole('button', { name: 'Stem+ending', exact: true })).toBeEnabled();
  await expect(page.getByText('Coloring preference saved.', { exact: true })).toHaveCount(0);
  await expect(page.locator('.conjugation').getByRole('status').filter({ hasText: /\d+ verbs · \d+ matching cells/u })).toHaveCount(0);
  await expect(match).toHaveText('j’ai été');
  await expect(match.locator('.conjugation-colored')).toHaveText(['ai ét', 'é']);
  await expect(match.locator('[data-mode=verbal]')).toHaveCSS('background-color', 'rgb(224, 231, 220)');
  await expect(match.locator('[data-mode=ending]')).toHaveCSS('color', 'rgb(174, 54, 42)');
  const controls = page.getByRole('group', { name: 'Color', exact: true });
  await expect(controls.getByRole('button')).toHaveText(['Off', 'Ending', 'Stem+ending']);
  const left = await page.locator('.conjugation-selectors').boundingBox(), right = await controls.boundingBox();
  expect(left && right && left.x + left.width < right.x).toBeTruthy();
  expect(await controls.getByRole('button').first().evaluate((button) => button.clientHeight)).toBeLessThanOrEqual(32);
  await page.getByLabel('Verb mood').selectOption('indicatif');
  await page.screenshot({ path: testInfo.outputPath('prototype-desktop.png') });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(controls.getByRole('button', { name: 'Stem+ending' })).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('prototype-narrow.png') });
});

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) test(`avoir prototype keeps red endings outside green stems in ${theme}`, async ({ page }, testInfo) => {
  await chooseInterface(page, 'theme', theme);
  await page.getByLabel('French verb or simple form').fill('avoir');
  await page.getByRole('button', { name: 'Look up conjugation', exact: true }).click();
  const cases = [
    ['P', 'j’ai', [], 'ai'], ['P', 'tu as', ['a'], 's'],
    ['PC', 'j’ai eu', ['ai e'], 'u'], ['PC', 'tu as eu', ['as e'], 'u'],
  ] as const;
  for (const mode of ['Ending', 'Stem+ending', 'Off']) {
    await page.getByRole('button', { name: mode, exact: true }).click();
    for (const [tense, expression, stem, ending] of cases) {
      const row = page.locator(`[data-tense=${tense}] .conjugation-expression`).filter({ hasText: new RegExp(`^${expression}$`, 'u') });
      await expect(row).toHaveText(expression);
      await expect(row.locator('[data-mode=verbal]')).toHaveText(mode === 'Stem+ending' ? [...stem] : []);
      await expect(row.locator('[data-mode=ending]')).toHaveText(mode === 'Off' ? [] : [ending]);
      if (mode !== 'Off') {
        await expect(row.locator('[data-mode=ending]')).toHaveCSS('text-decoration-line', 'underline');
        await expect(row.locator('[data-mode=ending]')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
      }
      if (mode === 'Stem+ending' && stem.length) await expect(row.locator('[data-mode=verbal]')).not.toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    }
    if (mode === 'Stem+ending') await page.screenshot({ path: testInfo.outputPath('avoir-prototype.png') });
  }
});

test('third-group participle agreement uses the prototype split in compound expressions', async ({ page }) => {
  await page.getByLabel('French verb or simple form').fill('je suis allée');
  await page.getByRole('button', { name: 'Look up conjugation', exact: true }).click();
  const match = page.locator('[data-tense=PC] .conjugation-expression[data-matched=true]');
  await expect(match).toHaveText('je suis allée');
  await expect(match.locator('[data-mode=ending]')).toHaveText('ée');
  await page.getByRole('button', { name: 'Stem+ending', exact: true }).click();
  await expect(match.locator('.conjugation-colored')).toHaveText(['suis all', 'ée']);
  await expect(match.locator('[data-mode=ending]')).toHaveCSS('text-decoration-line', 'underline');
  await expect(match).toHaveText('je suis allée');
});

test('pronouns stay plain in compounds, imperatives and nonfinite expressions', async ({ page }) => {
  const input = page.getByLabel('French verb or simple form');
  for (const [query, combined, ending] of [
    ['lave-toi', ['lav', 'e'], ['e']],
    ['sois-toi lavé', ['sois', 'lav', 'é'], ['é']],
    ['nous nous étions lavées', ['étions lav', 'ées'], ['ées']],
    ['en se lavant', ['lav', 'ant'], ['ant']],
    ['que je me lave', ['lav', 'e'], ['e']],
  ] as const) {
    await input.fill(query); await input.press('Enter');
    const match = page.locator('.conjugation-expression[data-matched=true]');
    await expect(match.first()).toHaveText(query);
    for (const [label, expected] of [
      ['Off', []], ['Ending', ending], ['Stem+ending', combined],
    ] as const) {
      await page.getByRole('button', { name: label, exact: true }).click();
      await expect(match.first().locator('.conjugation-colored')).toHaveText([...expected]);
      await expect(match.first()).toHaveText(query);
    }
  }
});

test('spelling and gender alternatives retain separate spans and unconfirmed endings stay plain', async ({ page }) => {
  const input = page.getByLabel('French verb or simple form');
  await input.fill('paie'); await input.press('Enter');
  const alternatives = page.locator('[data-tense=P] [data-person="1s"] .conjugation-expression');
  await expect(alternatives).toHaveText(['je paie', 'je paye']);
  await expect(alternatives.locator('.conjugation-colored')).toHaveText(['e', 'e']);
  for (const [label, expected] of [['Stem+ending', ['pai', 'e', 'pay', 'e']], ['Off', []]] as const) {
    await page.getByRole('button', { name: label, exact: true }).click();
    await expect(alternatives.locator('.conjugation-colored')).toHaveText([...expected]);
    await expect(alternatives.first()).toHaveAttribute('data-matched', 'true');
  }
  await page.getByRole('button', { name: 'Ending', exact: true }).click();
  await input.fill('se laver'); await input.press('Enter');
  const gender = page.locator('[data-tense=PC] [data-person="1s"] .conjugation-expression');
  await expect(gender).toHaveText(['je me suis lavée', 'je me suis lavées', 'je me suis lavé', 'je me suis lavés']);
  await expect(gender.locator('.conjugation-colored')).toHaveText(['ée', 'ées', 'é', 'és']);
  await input.fill('va-t’en'); await input.press('Enter');
  await expect(page.locator('[data-tense=Y] .conjugation-expression[data-matched=true] .conjugation-colored')).toHaveCount(0);
  await expect(page.locator('.conjugation-table')).toContainText('Forms without a validated ending');
  const match = page.locator('[data-tense=Y] .conjugation-expression[data-matched=true]');
  await expect(match).toHaveText('va-t’en');
  await expect(match).toHaveCSS('text-decoration-line', 'underline');
  for (const label of ['Stem+ending', 'Off']) {
    await page.getByRole('button', { name: label, exact: true }).click();
    await expect(match.locator('.conjugation-colored')).toHaveText(label === 'Off' ? [] : ['va']);
    await expect(match).toHaveText('va-t’en');
  }
});

test('the chosen mode follows different verbs and fixture reloads with three languages and themes', async ({ page }) => {
  test.slow();
  await page.getByRole('button', { name: 'Stem+ending', exact: true }).click();
  for (const [query, expected] of [['nous avions lavé', ['avions lav', 'é']], ['finir', ['fin', 'ir']]] as const) {
    const input = page.getByLabel('French verb or simple form');
    await input.fill(query); await input.press('Enter');
    await expect(page.locator('.conjugation-expression[data-matched=true] .conjugation-colored')).toHaveText([...expected]);
    await expect(page.getByRole('button', { name: 'Stem+ending', exact: true })).toHaveAttribute('aria-pressed', 'true');
  }
  await page.reload(); await chooseInterface(page, 'locale', 'en');
  await page.getByRole('button', { name: 'Conjugation', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Stem+ending', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await page.getByLabel('French verb or simple form').fill('nous avions lavé');
  await page.getByRole('button', { name: 'Look up conjugation', exact: true }).click();
  for (const [locale, , , group, modes] of [
    ['en', 'Interface language', 'Display theme', 'Color', ['Off', 'Ending', 'Stem+ending']],
    ['fr', 'Interface language', 'Thème d’affichage', 'Couleur', ['Sans', 'Terminaison', 'Radical+term.']],
    ['zh', 'Langue de l’interface', '显示主题', '着色', ['关', '词尾', '词根+词尾']],
  ] as const) {
    await chooseInterface(page, 'locale', locale);
    await expect(page.getByRole('group', { name: group, exact: true }).getByRole('button')).toHaveText([...modes]);
    for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
      await chooseInterface(page, 'theme', theme);
      const colored = page.locator('[data-tense=PQP] .conjugation-expression[data-matched=true] [data-mode=verbal]');
      await expect(colored).toHaveText(['avions lav']);
      await expect(colored).toHaveCSS('font-style', 'normal');
      await expect(colored).toHaveCSS('color', theme === 'gray_eink' ? 'rgb(32, 36, 33)' : theme === 'e_ink' ? 'rgb(10, 10, 10)' : 'rgb(40, 58, 42)');
      await expect(page.locator('.conjugation-block[data-priority=true]')).toHaveCount(7);
    }
  }
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.getByRole('button', { name: '关', exact: true })).toBeVisible();
  await expect(page.locator('.conjugation')).toHaveJSProperty('scrollWidth', await page.locator('.conjugation').evaluate((element) => element.clientWidth));
});

test('preference write failures and mismatched responses keep the prior rendering and can be retried', async ({ page }) => {
  await page.getByLabel('French verb or simple form').fill('nous avions lavé');
  await page.getByRole('button', { name: 'Look up conjugation', exact: true }).click();
  for (const [failure, message] of [['write', 'read-only'], ['mismatch', 'differs from the request']]) {
    await page.evaluate((value) => localStorage.setItem('conjugation-failure', value), failure);
    await page.getByRole('button', { name: 'Stem+ending', exact: true }).click();
    await expect(page.locator('.conjugation-coloring').getByRole('alert')).toContainText(message);
    await expect(page.getByRole('button', { name: 'Ending', exact: true })).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('[data-tense=PQP] .conjugation-expression[data-matched=true] .conjugation-colored')).toHaveText(['é']);
  }
  await page.evaluate(() => localStorage.removeItem('conjugation-failure'));
  await page.getByRole('button', { name: 'Stem+ending', exact: true }).click();
  await expect(page.locator('.conjugation-coloring').getByRole('alert')).toHaveCount(0);
  await expect(page.locator('[data-tense=PQP] .conjugation-expression[data-matched=true] .conjugation-colored')).toHaveText(['avions lav', 'é']);
});

test('unreadable and corrupt preferences stay visible until the learner reloads repaired settings', async ({ page }) => {
  for (const fault of ['read', 'corrupt']) {
    await page.evaluate((value) => {
      localStorage.removeItem('conjugation-failure'); localStorage.removeItem('conjugation-mode');
      localStorage.setItem(value === 'read' ? 'conjugation-failure' : 'conjugation-mode', value === 'read' ? 'read' : 'broken');
    }, fault);
    await page.reload(); await chooseInterface(page, 'locale', 'en');
    await page.getByRole('button', { name: 'Conjugation', exact: true }).click();
    const controls = page.locator('.conjugation-coloring');
    await expect(controls.getByRole('alert')).toContainText('Coloring preference failed');
    for (const label of ['Stem+ending', 'Off', 'Ending']) await expect(page.getByRole('button', { name: label, exact: true })).toBeDisabled();
    await page.evaluate(() => {
      localStorage.removeItem('conjugation-failure'); localStorage.setItem('conjugation-mode', 'main');
    });
    await controls.getByRole('button', { name: 'Reload coloring preference', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Off', exact: true })).toHaveAttribute('aria-pressed', 'true');
    await expect(controls.getByRole('alert')).toHaveCount(0);
  }
});

test('invalid resource spans and unconfirmed group endings fail visibly at the desktop boundary', async ({ page }) => {
  const tables = [
    { ...coloring.laver, cells: coloring.laver.cells.map((cell, index) => index === 0 ? { ...cell, coloring: {} } : cell) },
    { ...coloring.laver, cells: coloring.laver.cells.map((cell, index) => index === 0 ? { ...cell, coloring: Object.fromEntries(
      Object.keys(cell.coloring).map((text) => [text, { verbal: [[0, 999]], main: [0, 999], ending: null }]),
    ) } : cell) },
    { ...coloring.laver, verb: { ...coloring.laver.verb, group_status: 'unconfirmed' } },
  ];
  for (const table of tables) {
    await page.evaluate((table) => {
      const internals = Reflect.get(window, '__TAURI_INTERNALS__') as { invoke: (command: string, args?: { key?: string }) => Promise<unknown> };
      const invoke = internals.invoke;
      internals.invoke = async (command: string, args?: { key?: string }) => command === 'conjugation_lookup'
        ? { match_kind: 'exact', query: args?.key, tables: [table] } : invoke(command, args);
    }, table);
    await page.getByLabel('French verb or simple form').fill('nous avions lavé');
    await page.getByRole('button', { name: 'Look up conjugation', exact: true }).click();
    await expect(page.locator('.conjugation').getByRole('alert')).toContainText('Conjugation lookup failed.');
    await expect(page.locator('.conjugation-table')).toHaveCount(0);
    await expect(page.getByLabel('French verb or simple form')).toHaveValue('nous avions lavé');
  }
});
