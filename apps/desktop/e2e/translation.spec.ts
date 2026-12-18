import { openSettings } from './interface-controls';
import { expect, test } from '@playwright/test';
import { nativeFixture, record } from './native-fixture';

const configured = { preferences: { active_provider: 'deepl', source_language: 'auto', target_language: 'zh-CN', deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' } }, keys: { deepl: 'configured', openai_compatible: 'missing' } };
declare global { interface Window { translationPlays: number } }

for (const item of [
  { locale: 'en', source: 'Source text', language: 'Source language', option: 'French', settings: 'Settings', title: 'AI & services', service: 'AI model translation' },
  { locale: 'fr', source: 'Texte source', language: 'Langue source', option: 'Français', settings: 'Réglages', title: 'IA et services', service: 'Traduction par modèle IA' },
] as const) {
  test(`${item.locale} translation controls and settings are localized`, async ({ page }) => {
    await nativeFixture(page, { interface_preferences: [{ value: { locale: item.locale, theme: 'neo_ink' } }], translation_settings: [{ value: configured }, { value: configured }] });
    await page.goto('/');
    await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }));
    await expect(page.getByLabel(item.source, { exact: true })).toBeVisible();
    await expect(page.getByLabel(item.language).getByRole('option', { name: item.option })).toHaveCount(1);
    await openSettings(page, 'services');
    await expect(page.getByRole('heading', { name: item.title })).toBeVisible();
    await page.locator('.settings-tab-strip [data-state="inactive"]').filter({ hasText: item.locale === 'en' ? 'AI translation' : 'Traduction IA' }).click();
    await expect(page.getByRole('group', { name: item.service, exact: true })).toBeVisible();
  });
}

test('saved settings failure reports its safe diagnostic', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ error: 'Invalid saved translation preferences: invalid JSON' }] });
  await page.goto('/');
  await openSettings(page, 'services');
  await expect(page.getByText(/保存的翻译设置已损坏/)).toBeVisible();
});

for (const diagnostic of ['Could not open database: unable to open database file', 'Invalid credentials file', 'Corrupt credentials file: expected value', 'Invalid credential', 'Could not access translation settings: task panicked']) {
  test(`settings failure retains ${diagnostic}`, async ({ page }) => {
    await nativeFixture(page, { translation_settings: [{ error: diagnostic }] });
    await page.goto('/');
    await openSettings(page, 'services');
    await expect(page.getByText(diagnostic, { exact: false })).toBeVisible();
  });
}

test('control characters in source text and replacement keys report invalid requests before IPC', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }, { value: configured }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'hello\x07world' }));
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.getByText(/请求无效，请检查文本和服务设置/)).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(0);
  await openSettings(page, 'services');
  await page.getByLabel('替换 API 密钥').first().fill('fixture\x07key');
  await page.getByRole('button', { name: '保存服务设置' }).first().click();
  await expect(page.getByText(/服务设置操作失败: 请求无效，请检查文本和服务设置/)).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && call.args?.replacement))).toHaveLength(0);
});

test('invalid translation response is distinguished from invalid input', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }], translation_execute: [{ value: { text: 'Bonjour', source: 'IT', target: 'fr' } }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Hello' }));
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.getByText(/服务返回了无效响应/)).toBeVisible();
  await expect(page.locator('.lookup-input pre')).toHaveCount(0);
});

test('browser preview reports translation as native-only', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await expect(page.getByText('在线翻译仅在桌面应用中可用')).toBeVisible();
  await openSettings(page, 'services');
  await expect(page.getByText('AI 与在线翻译设置仅在桌面应用中可用。')).toBeVisible();
});

test('completed translation copies plain text and language changes cancel streaming', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const french = { ...configured, preferences: { ...configured.preferences, source_language: 'fr', target_language: 'en' } };
  await nativeFixture(page, { translation_settings: [{ value: french }], translation_execute: [{ value: { text: 'Hello\nworld', source: 'fr', target: 'en' } }, { gate: 'swap', value: { text: 'late', source: 'fr', target: 'en' } }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }));
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await page.getByRole('button', { name: '复制译文' }).click();
  await expect.poll(() => page.evaluate(async () => (await navigator.clipboard.readText()).replaceAll('\r\n', '\n'))).toBe('Hello\nworld');
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(2);
  await page.getByRole('button', { name: '互换语言' }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_cancel').length)).toBe(1);
  const saved = await page.evaluate(() => window.testNative.calls.find((call) => call.command === 'translation_settings' && call.args?.preferences)?.args?.preferences);
  expect(saved).toMatchObject({ source_language: 'en', target_language: 'fr' });
  await page.evaluate(() => window.testNative.release('swap'));
  await expect(page.locator('.lookup-input pre')).toHaveCount(0);
});

test('translation navigation honors unsaved notes and Lite reports unavailable speech', async ({ page }) => {
  await nativeFixture(page, { vocabulary_list: [{ value: [record] }], translation_settings: [{ value: { ...configured, preferences: { ...configured.preferences, source_language: 'fr' } } }], speech_preview: [{ error: 'Local speech resources are unavailable' }] });
  await page.goto('/');
  await page.getByRole('button', { name: '笔记', exact: true }).click();
  await page.locator('.vocabulary-list button').click();
  await page.getByLabel('独立笔记', { exact: true }).fill('unsaved');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '有尚未保存的修改' });
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: '继续编辑' }).click();
  await expect(page.getByLabel('独立笔记', { exact: true })).toHaveValue('unsaved');
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await dialog.getByRole('button', { name: '放弃修改', exact: true }).click();
  await page.getByLabel('原文', { exact: true }).fill('Bonjour');
  await page.getByRole('button', { name: /播放例句: Bonjour/ }).click();
  await expect(page.locator('.lookup-input [role="alert"]')).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(0);
});

test('disabled provider has a direct save and incomplete configuration is identified', async ({ page }) => {
  const openai = { ...configured, preferences: { ...configured.preferences, active_provider: 'openai_compatible' } };
  await nativeFixture(page, { translation_settings: [{ value: openai }, { value: openai }, { value: { ...openai, preferences: { ...openai.preferences, active_provider: 'disabled' } } }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }));
  await expect(page.getByText('服务未配置')).toBeVisible();
  await openSettings(page, 'services');
  const services = page.locator('.settings-pane').filter({ has: page.getByRole('heading', { name: 'AI 与服务' }) });
  await services.getByLabel('当前翻译服务').selectOption('disabled');
  await services.getByRole('button', { name: '保存当前翻译服务' }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_settings' && (call.args?.preferences as { active_provider?: string } | undefined)?.active_provider === 'disabled').length)).toBe(1);
});

test('both services and shared AI profiles can be configured and tested while translation is disabled', async ({ page }) => {
  const disabled = { ...configured, preferences: { ...configured.preferences, active_provider: 'disabled' } };
  await nativeFixture(page, {
    translation_settings: [{ value: disabled }],
    translation_test_connection: [{ value: { host: 'api-free.deepl.com', elapsed_ms: 42 } }, { value: { host: 'localhost', elapsed_ms: 24 } }],
    ai_provider_test_text: [{ value: { host: 'localhost', elapsed_ms: 19 } }],
  });
  await page.goto('/');
  await openSettings(page, 'services');
  const services = page.locator('section').filter({ has: page.getByRole('heading', { name: 'AI 与服务' }) });
  await services.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await expect(services.getByLabel('DeepL 套餐')).toBeVisible();
  await services.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await services.getByRole('button', { name: '新增 AI 配置' }).click();
  const profileCard = services.locator('[data-testid="ai-provider-profiles"] fieldset').first();
  await profileCard.getByLabel('配置名称').fill('Local Ollama');
  await profileCard.getByLabel('服务地址 (Base URL)').fill('http://localhost:1234/v1');
  await profileCard.getByLabel('默认模型').fill('test-model');
  await profileCard.getByRole('button', { name: '保存配置' }).click();
  await profileCard.getByRole('button', { name: '测试连接（文本）' }).click();
  await expect(services.getByText(/localhost.*19/)).toBeVisible();
  await services.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await services.getByRole('group', { name: 'DeepL', exact: true }).getByRole('button', { name: '测试连接' }).click();
  await expect(services.getByText(/api-free\.deepl\.com.*42/)).toBeVisible();
  await services.getByRole('tab', { name: 'AI 翻译', exact: true }).click();
  const aiGroup = services.getByRole('group', { name: 'AI 模型翻译', exact: true });
  await aiGroup.getByLabel('绑定 AI 配置').selectOption({ label: 'Local Ollama' });
  await aiGroup.getByLabel('翻译模型覆写（可选）').fill('fast-model');
  await aiGroup.getByRole('button', { name: '测试连接' }).click();
  await expect(services.getByText(/localhost.*24/)).toBeVisible();
  const calls = await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_test_connection').map((call) => call.args));
  expect(calls.map((call) => (call?.preferences as { active_provider: string }).active_provider)).toEqual(['deepl', 'openai_compatible']);
  await services.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await services.getByLabel('DeepL 套餐').selectOption('pro');
  await services.getByRole('group', { name: 'DeepL', exact: true }).getByLabel('替换 API 密钥').fill('fixture:fx');
  await expect(services.getByLabel('DeepL 套餐')).toHaveValue('free');
});

test('dictionary lookup waits for an explicit valid query', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }] });
  await page.goto('/');
  await page.evaluate(() => { window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }); });
  const source = page.getByLabel('原文', { exact: true });
  const lookup = page.getByRole('button', { name: '查询输入' });
  await source.fill('a'.repeat(513));
  await expect(lookup).toBeDisabled();
  await source.focus();
  await page.keyboard.press('Home');
  for (let i = 0; i < 3; i++) await page.keyboard.press('Shift+ArrowRight');
  await expect(lookup).toBeEnabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup'))).toHaveLength(0);
  await lookup.click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length)).toBe(1);
});

test('deselected translation does not leave a stale dictionary query', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }], translation_execute: [{ value: { text: 'école', source: 'en', target: 'fr' } }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'a'.repeat(513) }));
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  const target = page.locator('.lookup-input pre');
  await expect(target).toHaveText('école');
  await target.evaluate((node) => { const range = document.createRange(); range.selectNodeContents(node); window.getSelection()!.removeAllRanges(); window.getSelection()!.addRange(range); });
  const lookup = page.getByRole('button', { name: '查询输入' });
  await expect(lookup).toBeEnabled();
  await page.evaluate(() => window.getSelection()!.removeAllRanges());
  await expect(lookup).toBeDisabled();
});

test('auto source remains undetermined while streaming and after a headerless result', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }], translation_execute: [{ gate: 'language', value: { text: 'Bonjour', source: 'auto', target: 'fr' } }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Hello' }));
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
  await page.evaluate(() => { const call = window.testNative.calls.find((item) => item.command === 'translation_execute'); window.testNative.emit('translation-progress', { id: call?.args?.id, kind: 'delta', text: 'Bon', source: 'fr', target: 'fr' }); });
  await expect(page.getByLabel('原文', { exact: true })).not.toHaveAttribute('lang', 'fr');
  await expect(page.getByLabel(/播放例句: Hello/)).toHaveCount(0);
  await page.evaluate(() => window.testNative.release('language'));
  await expect(page.locator('.lookup-input pre')).toHaveText('Bonjour');
  await expect(page.getByLabel('原文', { exact: true })).not.toHaveAttribute('lang', 'fr');
  await expect(page.getByLabel(/播放例句: Hello/)).toHaveCount(0);
});

test('remote OpenAI requires a configured key', async ({ page }) => {
  const openai = { ...configured, preferences: { ...configured.preferences, active_provider: 'openai_compatible', openai_compatible: { base_url: 'https://example.com/v1', model: 'model' } } };
  await nativeFixture(page, { translation_settings: [{ value: openai }] });
  await page.goto('/');
  await page.evaluate(() => { window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }); });
  await expect(page.getByText('密钥未配置')).toBeVisible();
  await expect(page.getByRole('button', { name: '前往设置' })).toBeVisible();
  await expect(page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true })).toBeDisabled();
});

test('explicit French source speech is hidden during streaming and incomplete translation', async ({ page }) => {
  const french = { ...configured, preferences: { ...configured.preferences, source_language: 'fr' } };
  await nativeFixture(page, { translation_settings: [{ value: french }], translation_execute: [{ gate: 'incomplete-source', error: 'network_or_timeout' }] });
  await page.goto('/');
  await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }));
  await expect(page.getByRole('button', { name: /播放例句: Bonjour/ })).toBeVisible();
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
  await page.evaluate(() => { const call = window.testNative.calls.find((item) => item.command === 'translation_execute'); window.testNative.emit('translation-progress', { id: call?.args?.id, kind: 'delta', text: 'Hello', source: 'fr', target: 'en' }); });
  await expect(page.getByRole('button', { name: /播放例句: Bonjour/ })).toHaveCount(0);
  await expect(page.getByLabel('原文', { exact: true })).toHaveAttribute('lang', 'fr');
  await page.evaluate(() => window.testNative.release('incomplete-source'));
  await expect(page.getByText('译文不完整，请重试。')).toBeVisible();
  await expect(page.getByRole('button', { name: /播放例句: Bonjour/ })).toHaveCount(0);
  await expect(page.getByLabel('原文', { exact: true })).toHaveAttribute('lang', 'fr');
});

test('captured text is sent only after Translate and editing cancels the request', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }], translation_execute: [{ gate: 'translation', value: { text: '迟到译文', source: 'fr', target: 'zh-CN' } }] });
  await page.goto('/');
  await page.evaluate(() => {
    window.testNative.emit('selection-input', { kind: 'pending', request: 1 });
    window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour\nmonde' });
  });
  await expect(page.getByLabel('原文', { exact: true })).toHaveValue('Bonjour\nmonde');
  await expect(page.getByText('DeepL (Free · api-free.deepl.com)')).toBeVisible();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute'))).toHaveLength(0);
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
  await page.getByLabel('原文', { exact: true }).fill('nouveau');
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_cancel').length)).toBe(1);
  await page.evaluate(() => window.testNative.release('translation'));
  await expect(page.getByText('迟到译文')).toHaveCount(0);
});

for (const action of ['cancel', 'edit', 'language'] as const) {
  test(`translation cancellation failure stays visible after ${action}`, async ({ page }) => {
    await nativeFixture(page, {
      translation_settings: [{ value: configured }],
      translation_execute: [{ gate: 'cancelled-translation', value: { text: '迟到译文', source: 'fr', target: 'zh-CN' } }],
      translation_cancel: [{ error: 'Could not cancel translation' }],
    });
    await page.goto('/');
    await page.evaluate(() => window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' }));
    await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
    await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
    if (action === 'cancel') await page.getByRole('button', { name: '取消', exact: true }).click();
    else if (action === 'edit') await page.getByLabel('原文', { exact: true }).fill('nouveau');
    else await page.getByLabel('原文语言').selectOption('fr');
    await expect(page.getByRole('status').filter({ hasText: 'Could not cancel translation' })).toBeVisible();
    await page.evaluate(() => window.testNative.release('cancelled-translation'));
    await expect(page.getByText('迟到译文')).toHaveCount(0);
    await expect(page.getByRole('button', { name: '取消', exact: true })).toHaveCount(0);
  });
}

test('streamed text remains incomplete after a disconnect and cannot be copied', async ({ page }) => {
  const openai = { ...configured, preferences: { ...configured.preferences, active_provider: 'openai_compatible', openai_compatible: { base_url: 'http://localhost:11434/v1', model: 'test' } } };
  await nativeFixture(page, { translation_settings: [{ value: openai }], translation_execute: [{ gate: 'stream', error: 'network_or_timeout' }] });
  await page.goto('/');
  await page.evaluate(() => {
    window.testNative.emit('selection-input', { kind: 'pending', request: 1 });
    window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' });
  });
  await expect(page.getByText('OpenAI 兼容服务 · localhost:11434 · test')).toBeVisible();
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'translation_execute').length)).toBe(1);
  await page.evaluate(() => {
    const call = window.testNative.calls.find((item) => item.command === 'translation_execute');
    window.testNative.emit('translation-progress', { id: call?.args?.id, kind: 'delta', text: 'Hello', source: 'fr', target: 'en' });
  });
  await expect(page.getByText('Hello', { exact: true })).toBeVisible();
  await page.locator('.lookup-input pre').evaluate((node) => { const range = document.createRange(); range.selectNodeContents(node); const selection = window.getSelection()!; selection.removeAllRanges(); selection.addRange(range); node.dispatchEvent(new MouseEvent('mouseup', { bubbles: true })); });
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup'))).toHaveLength(0);
  await expect(page.getByRole('button', { name: '复制译文' })).toBeDisabled();
  await page.evaluate(() => window.testNative.release('stream'));
  await expect(page.getByText('译文不完整，请重试。')).toBeVisible();
  await expect(page.getByRole('button', { name: '重试' })).toBeVisible();
  await expect(page.getByRole('button', { name: '复制译文' })).toBeDisabled();
});

test('looks up selections in both panes and preserves a completed translation', async ({ page }) => {
  await nativeFixture(page, { translation_settings: [{ value: configured }], translation_execute: [{ value: { text: 'école française', source: 'en', target: 'fr' } }] });
  await page.goto('/');
  await page.evaluate(() => {
    window.testNative.emit('selection-input', { kind: 'pending', request: 1 });
    window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'school house' });
  });
  const source = page.getByLabel('原文', { exact: true });
  await expect(source).toHaveValue('school house');
  await source.focus();
  await page.keyboard.press('Home');
  for (let i = 0; i < 6; i++) await page.keyboard.press('Shift+ArrowRight');
  await page.getByRole('button', { name: '查询输入' }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length)).toBeGreaterThan(0);
  await page.locator('.lookup-input').getByRole('button', { name: '翻译', exact: true }).click();
  const target = page.locator('.lookup-input pre');
  await expect(target).toHaveText('école française');
  await expect(target).toHaveAttribute('lang', 'fr');
  await target.evaluate((node) => { const range = document.createRange(); range.setStart(node.firstChild!, 0); range.setEnd(node.firstChild!, 5); const selection = window.getSelection()!; selection.removeAllRanges(); selection.addRange(range); node.dispatchEvent(new MouseEvent('mouseup', { bubbles: true })); });
  await page.getByRole('button', { name: '查询输入' }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'dictionary_lookup').length)).toBeGreaterThan(1);
  await expect(page.getByText('学校', { exact: true }).first()).toBeVisible();
  await expect(page.getByLabel('播放例句: école française (机器合成语音)')).toBeVisible();
  await page.getByRole('link', { name: '完整词条 ↗' }).click();
  await page.getByRole('button', { name: '翻译', exact: true }).click();
  await expect(source).toHaveValue('school house');
  await expect(target).toHaveText('école française');
});

test('French speech respects the length limit and ignores a preview after editing', async ({ page }) => {
  await page.addInitScript(() => { window.translationPlays = 0; HTMLMediaElement.prototype.play = function () { window.translationPlays++; return Promise.resolve(); }; });
  const french = { ...configured, preferences: { ...configured.preferences, source_language: 'fr' } };
  await nativeFixture(page, { translation_settings: [{ value: french }], speech_preview: [{ gate: 'speech', value: { bytes: [79, 103, 103, 83], voice: 'female' } }] });
  await page.goto('/');
  await page.evaluate(() => {
    window.testNative.emit('selection-input', { kind: 'pending', request: 1 });
    window.testNative.emit('selection-input', { kind: 'captured', request: 1, text: 'Bonjour' });
  });
  const source = page.getByLabel('原文', { exact: true });
  await expect(source).toHaveValue('Bonjour');
  await page.getByRole('button', { name: /播放例句: Bonjour/ }).click();
  await expect.poll(() => page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preview').length)).toBe(1);
  await source.fill('é'.repeat(201));
  await expect(page.getByText(/朗读仅支持规范化后最多 200/)).toBeVisible();
  await expect(page.getByRole('button', { name: /播放例句:/ })).toBeDisabled();
  await page.evaluate(() => window.testNative.release('speech'));
  await page.waitForTimeout(100);
  expect(await page.evaluate(() => window.translationPlays)).toBe(0);
  await expect(page.getByRole('button', { name: /播放例句:/ })).toBeDisabled();
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'speech_preview').map((call) => call.args))).toEqual([{ text: 'Bonjour' }]);
});

test('AI profile deletion surfaces credential clear failure and synchronizes translation binding on successful delete', async ({ page }) => {
  await nativeFixture(page, {
    ai_provider_delete_profile: [
      { error: 'Keychain locked' },
      { value: { profiles: [] } },
    ],
  });
  await page.goto('/');
  await openSettings(page, 'services');

  const services = page.locator('.settings-pane[data-state="active"]');
  await services.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await services.getByRole('button', { name: '新增 AI 配置', exact: true }).click();
  const profileCard = services.locator('[data-testid="ai-provider-profiles"] fieldset').first();
  await profileCard.getByLabel('配置名称').fill('Bound AI');
  await profileCard.getByLabel('服务地址 (Base URL)').fill('https://api.example.com/v1');
  await profileCard.getByLabel('默认模型').fill('gpt-4o-mini');
  await profileCard.getByRole('button', { name: '保存配置', exact: true }).click();

  const aiGroup = services.getByRole('group', { name: 'AI 模型翻译', exact: true });
  await services.getByRole('tab', { name: 'AI 翻译', exact: true }).click();
  await aiGroup.getByLabel('绑定 AI 配置').selectOption({ label: 'Bound AI' });
  await aiGroup.getByRole('button', { name: '保存服务设置', exact: true }).click();
  await expect(aiGroup.getByLabel('绑定 AI 配置')).not.toHaveValue('');

  const writesBeforeFailedDelete = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ai_provider_settings' && call.args?.config).length);

  // 1. Failed atomic delete must abort deletion, keep profile visible, and surface error (not success toast).
  await services.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await profileCard.getByRole('button', { name: '删除', exact: true }).click();
  await expect(services.locator('[data-testid="ai-provider-profiles"] [role="status"]')).toContainText('Keychain locked');
  await expect(profileCard).toBeVisible();
  const writesAfterFailedDelete = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ai_provider_settings' && call.args?.config).length);
  expect(writesAfterFailedDelete).toBe(writesBeforeFailedDelete);

  // 2. Subsequent successful atomic delete must remove profile and clear dangling translation binding.
  await profileCard.getByRole('button', { name: '删除', exact: true }).click();
  await expect(services.locator('[data-testid="ai-provider-profiles"] fieldset')).toHaveCount(0);
  await services.getByRole('tab', { name: 'AI 翻译', exact: true }).click();
  await expect(aiGroup.getByLabel('绑定 AI 配置')).toHaveValue('');
});

test('deleting a saved AI profile ignores another profile\'s invalid unsaved draft and preserves it', async ({ page }) => {
  await nativeFixture(page);
  await page.goto('/');
  await openSettings(page, 'services');

  const services = page.locator('.settings-pane[data-state="active"]');
  await services.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await services.getByRole('button', { name: '新增 AI 配置', exact: true }).click();
  const cardA = services.locator('[data-testid="ai-provider-profiles"] fieldset').nth(0);
  await cardA.getByLabel('配置名称').fill('Profile A');
  await cardA.getByLabel('服务地址 (Base URL)').fill('https://a.example.com/v1');
  await cardA.getByLabel('默认模型').fill('model-a');
  await cardA.getByLabel('替换 API 密钥').fill('sk-a');
  await cardA.getByRole('button', { name: '保存配置', exact: true }).click();
  await expect(cardA).toContainText('已配置');

  await services.getByRole('button', { name: '新增 AI 配置', exact: true }).click();
  const cardB = services.locator('[data-testid="ai-provider-profiles"] fieldset').nth(1);
  await cardB.getByLabel('配置名称').fill('Profile B');
  await cardB.getByLabel('服务地址 (Base URL)').fill('https://b.example.com/v1');
  await cardB.getByLabel('默认模型').fill('model-b');
  await cardB.getByLabel('替换 API 密钥').fill('sk-b');
  await cardB.getByRole('button', { name: '保存配置', exact: true }).click();
  await expect(cardB).toContainText('已配置');

  const idA = await cardA.getAttribute('data-profile-id');
  const idB = await cardB.getAttribute('data-profile-id');
  await cardB.getByLabel('配置名称').fill('');

  const savesBeforeDelete = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ai_provider_settings' && call.args?.config).length);
  await cardA.getByRole('button', { name: '删除', exact: true }).click();
  await expect(services.locator(`[data-testid="ai-provider-profiles"] fieldset[data-profile-id="${idA}"]`)).toHaveCount(0);
  await expect(services.locator(`[data-testid="ai-provider-profiles"] fieldset[data-profile-id="${idB}"]`)).toBeVisible();
  await expect(services.locator(`[data-testid="ai-provider-profiles"] fieldset[data-profile-id="${idB}"]`).getByLabel('配置名称')).toHaveValue('');
  await expect(services.locator('[data-testid="ai-provider-profiles"] [role="status"]')).toHaveCount(0);
  const savesAfterDelete = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ai_provider_settings' && call.args?.config).length);
  expect(savesAfterDelete).toBe(savesBeforeDelete);
  const deleteCalls = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ai_provider_delete_profile').map((call) => call.args));
  expect(deleteCalls).toEqual([{ profileId: idA }]);
  expect(await page.evaluate(() => window.testNative.calls.filter((call) => call.command === 'ai_provider_clear_key'))).toEqual([]);
});

test('unreadable legacy AI credential surfaces error while keeping legacy clear and new profile recovery working', async ({ page }) => {
  await nativeFixture(page, {
    translation_settings: [{
      value: {
        preferences: {
          active_provider: 'disabled', source_language: 'auto', target_language: 'zh-CN',
          deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' },
        },
        keys: { deepl: 'configured', openai_compatible: 'unreadable' },
      },
    }],
    ai_provider_settings: [
      { error: 'credential_unreadable: Unreadable credential' },
      { error: 'credential_unreadable: Unreadable credential' },
      { value: { profiles: [] } },
      { value: { profiles: [{ id: 'recovered-ai', name: 'Recovered AI', protocol: 'openai_compatible', base_url: 'https://api.example.com/v1', default_model: 'gpt-4o-mini', api_key_state: 'configured' }] } },
    ],
  });
  await page.goto('/');
  await openSettings(page, 'services');

  const services = page.locator('.settings-pane[data-state="active"]');
  const aiSection = services.locator('[data-testid="ai-provider-profiles"]');
  await services.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await expect(aiSection.getByRole('status')).toContainText('无法读取密钥，请重新配置');
  await expect(aiSection).not.toContainText('尚未配置共享 AI 模型提供商');
  await services.getByRole('tab', { name: 'DeepL', exact: true }).click();
  await expect(services.getByRole('group', { name: 'DeepL', exact: true })).toBeVisible();
  await services.getByRole('tab', { name: 'AI 配置', exact: true }).click();

  // Recovery path 1: clear the unreadable legacy key slot (`default-openai` clears legacy `openai_compatible`).
  await aiSection.getByRole('button', { name: '清除旧密钥', exact: true }).click();
  await expect(aiSection.getByRole('button', { name: '清除旧密钥', exact: true })).toHaveCount(0);
  await expect(aiSection).toContainText('尚未配置共享 AI 模型提供商');
  const clearCalls = await page.evaluate(() =>
    window.testNative.calls.filter((call) => call.command === 'ai_provider_clear_key'));
  expect(clearCalls).toEqual([{ command: 'ai_provider_clear_key', args: { profileId: 'default-openai' }, options: undefined }]);

  // Recovery path 2: create and save a new shared AI profile with a replacement key.
  await aiSection.getByRole('button', { name: '新增 AI 配置', exact: true }).click();
  const card = aiSection.locator('fieldset').first();
  await card.getByLabel('配置名称').fill('Recovered AI');
  await card.getByLabel('服务地址 (Base URL)').fill('https://api.example.com/v1');
  await card.getByLabel('默认模型').fill('gpt-4o-mini');
  await card.getByLabel('替换 API 密钥').fill('sk-recovered');
  await card.getByRole('button', { name: '保存配置', exact: true }).click();
  await expect(card).toContainText('已配置');
});

test('unreadable legacy AI credential allows direct profile creation and save to recover', async ({ page }) => {
  await nativeFixture(page, {
    translation_settings: [{
      value: {
        preferences: {
          active_provider: 'disabled', source_language: 'auto', target_language: 'zh-CN',
          deepl: { tier: 'free' }, openai_compatible: { base_url: '', model: '' },
        },
        keys: { deepl: 'missing', openai_compatible: 'unreadable' },
      },
    }],
    ai_provider_settings: [
      { error: 'credential_unreadable: Unreadable credential' },
      { error: 'credential_unreadable: Unreadable credential' },
      { value: { profiles: [{ id: 'direct-recovery', name: 'Direct Recovery', protocol: 'openai_compatible', base_url: 'https://api.example.com/v1', default_model: 'gpt-4o-mini', api_key_state: 'configured' }] } },
    ],
  });
  await page.goto('/');
  await openSettings(page, 'services');

  const aiSection = page.locator('.settings-pane[data-state="active"] [data-testid="ai-provider-profiles"]');
  await page.getByRole('tab', { name: 'AI 配置', exact: true }).click();
  await expect(aiSection.getByRole('status')).toContainText('无法读取密钥，请重新配置');
  await aiSection.getByRole('button', { name: '新增 AI 配置', exact: true }).click();
  const card = aiSection.locator('fieldset').first();
  await card.getByLabel('配置名称').fill('Direct Recovery');
  await card.getByLabel('服务地址 (Base URL)').fill('https://api.example.com/v1');
  await card.getByLabel('默认模型').fill('gpt-4o-mini');
  await card.getByLabel('替换 API 密钥').fill('sk-direct');
  await card.getByRole('button', { name: '保存配置', exact: true }).click();
  await expect(card).toContainText('已配置');
  await expect(aiSection.getByRole('button', { name: '清除旧密钥', exact: true })).toHaveCount(0);
});
