import { expect, test } from '@playwright/test';
import { dictionary, nativeFixture } from './native-fixture';

const settings = { preferences: { active_provider: 'openai_compatible', source_language: 'fr', target_language: 'zh-CN',
  deepl: { tier: 'free' }, openai_compatible: { base_url: 'https://example.com/v1', model: 'layout-test' } },
  keys: { deepl: 'missing', openai_compatible: 'configured' } };

test('translation controls retain standard interactive areas', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: settings }],
    translation_execute: [{ value: { text: '你好', source: 'fr', target: 'zh-CN' } }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.locator('.translation-output pre')).toHaveText('你好');
  for (const control of await page.locator('.translation-toolbar .lx-button, .translation-toolbar select, .translation-source-tools .lx-button, .translation-micro-actions .lx-button').all()) {
    const box = await control.boundingBox();
    expect(box?.height).toBeGreaterThanOrEqual(40);
    expect(box?.width).toBeGreaterThanOrEqual(40);
  }
});

for (const theme of ['neo_ink', 'e_ink', 'gray_eink']) {
  for (const side of ['source', 'output']) {
    test(`${theme} Chinese ${side} speech explains the limitation without synthesis`, async ({ page }) => {
      const chineseSource = side === 'source';
      await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }],
        translation_settings: [{ value: { ...settings, preferences: { ...settings.preferences,
          source_language: chineseSource ? 'zh-CN' : 'fr', target_language: chineseSource ? 'fr' : 'zh-CN' } } }],
        translation_execute: [{ value: { text: chineseSource ? 'Bonjour' : '你好', source: chineseSource ? 'zh-CN' : 'fr', target: chineseSource ? 'fr' : 'zh-CN' } }],
      });
      await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
      await page.getByLabel('原文', { exact: true }).fill(chineseSource ? '你好' : 'Bonjour');
      await page.locator('.translation-toolbar').getByRole('button', { name: '翻译', exact: true }).click();
      await expect(page.locator('.translation-output pre')).toBeVisible();
      await page.locator(`.translation-${side}`).getByRole('button', { name: '朗读文本', exact: true }).click();
      await expect(page.getByRole('status').filter({ hasText: '暂不支持中文语音。' })).toBeVisible();
      expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preview'))).toHaveLength(0);
    });
  }
  test(`${theme} translation canvas, toolbar and lookup card adapt together`, async ({ page }, testInfo) => {
    await nativeFixture(page, {
      interface_preferences: [{ value: { locale: 'zh', theme } }], translation_settings: [{ value: settings }],
      translation_execute: [{ value: { text: '我想预订一张两人桌。', source: 'fr', target: 'zh-CN' } }],
      dictionary_lookup: [{ value: { ...dictionary, entries: [{ ...dictionary.entries[0], key: 'réserver', grammar: ['v'],
        senses: [{ translations: ['预订；保留'], definitions: ['Je réserve une table.'], senses: [] }] }] } }],
    });
    await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
    const toolbar = page.locator('.translation-toolbar');
    await expect(toolbar).toBeVisible();
    const source = page.getByLabel('原文', { exact: true });
    await source.fill('Je voudrais réserver une table pour deux personnes.');
    await toolbar.getByRole('button', { name: '翻译', exact: true }).click();
    await expect(page.locator('.translation-output pre')).toHaveText('我想预订一张两人桌。');
    const sourceBox = (await page.locator('.translation-source').boundingBox())!;
    const outputBox = (await page.locator('.translation-output').boundingBox())!;
    expect(outputBox.y).toBeGreaterThanOrEqual(sourceBox.y + sourceBox.height);
    expect(Math.abs(sourceBox.width - outputBox.width)).toBeLessThan(2);
    await page.screenshot({ path: testInfo.outputPath('canvas.png'), fullPage: true });
    await source.evaluate((node) => { if (!(node instanceof HTMLTextAreaElement)) throw new Error('Expected source textarea'); node.setSelectionRange(12, 20); node.dispatchEvent(new Event('select', { bubbles: true })); });
    await toolbar.getByRole('button', { name: '查询输入', exact: true }).click();
    const card = page.locator('.translation-lookup-card');
    await expect(card).toContainText('预订；保留');
    await expect(card.getByRole('button', { name: '变位↗', exact: true })).toBeVisible();
    await expect(card.getByRole('button', { name: /播放单词: réserver/ })).toBeVisible();
    const cardBox = (await card.boundingBox())!, toolbarBox = (await toolbar.boundingBox())!;
    expect(Math.abs(cardBox.y - toolbarBox.y)).toBeLessThan(2);
    expect(cardBox.width).toBeCloseTo(340, 0);
    await expect(page.locator('.translation-output pre')).toHaveText('我想预订一张两人桌。');
    await page.screenshot({ path: testInfo.outputPath('lookup-card.png'), fullPage: true });
    for (const width of [1024, 720, 360]) {
      await page.setViewportSize({ width, height: 900 });
      expect(await toolbar.evaluate((node) => getComputedStyle(node).flexWrap)).toBe('nowrap');
      const editorWidth = (await page.locator('.translation-editor').boundingBox())!.width;
      if (editorWidth <= 560) await expect(toolbar.locator('.translation-capture-label')).toBeHidden(); else await expect(toolbar.locator('.translation-capture-label')).toBeVisible();
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    }
    await page.screenshot({ path: testInfo.outputPath('compact.png'), fullPage: true });
    await card.getByRole('button', { name: '关闭查词卡', exact: true }).click();
    await expect(card).toHaveCount(0);
    await source.fill('a'.repeat(5000));
    await expect(page.locator('.translation-count')).toHaveText('5,000 / 5,000');
    await source.evaluate((node) => { node.style.height = '1000px'; });
    expect((await source.boundingBox())!.height).toBeLessThan(450);
    await page.locator('.workspace').evaluate((node) => { node.scrollTop = node.scrollHeight; });
    await expect(toolbar.getByRole('button', { name: '翻译', exact: true })).toBeInViewport();
    await page.getByRole('button', { name: '清空原文', exact: true }).click();
    await expect(source).toHaveValue('');
    await expect(page.locator('.translation-output pre')).toHaveCount(0);
  });

  test(`${theme} keeps global actions visible while long translations scroll`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: 'zh', theme } }],
      translation_settings: [{ value: settings }],
      translation_execute: [{ value: { text: '我想预订一张两人桌。\n'.repeat(160), source: 'fr', target: 'zh-CN' } }],
    });
    await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
    await page.getByLabel('原文', { exact: true }).fill('Je voudrais réserver une table.\n'.repeat(80));
    const toolbar = page.locator('.translation-toolbar'), workspace = page.locator('.workspace');
    await toolbar.getByRole('button', { name: '翻译', exact: true }).click();
    await expect(page.locator('.translation-output pre')).toContainText('我想预订一张两人桌。');
    expect(await workspace.evaluate((node) => node.scrollHeight - node.clientHeight)).toBeGreaterThan(1000);
    await workspace.evaluate((node) => { node.scrollTop = node.scrollHeight; });
    await expect(toolbar.getByRole('button', { name: '翻译', exact: true })).toBeInViewport();
    await expect(toolbar.getByRole('button', { name: '截图查询', exact: true })).toBeInViewport();
    await expect(page.getByRole('button', { name: '复制译文', exact: true })).toBeInViewport();
  });
}

test('noun lookup card retains full dictionary navigation without a conjugation button', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: settings }] });
  await page.goto('/'); await page.locator('.sidebar [data-page="5"]').click();
  await page.getByLabel('原文', { exact: true }).fill('école');
  await page.getByRole('button', { name: '查询输入', exact: true }).click();
  const card = page.locator('.translation-lookup-card');
  await expect(card).toContainText('学校');
  await expect(card.getByRole('button', { name: '变位↗', exact: true })).toHaveCount(0);
  await card.getByRole('link', { name: '完整词条 ↗', exact: true }).click();
  await expect(page.locator('.dictionary-entry').first()).toContainText('école');
});
