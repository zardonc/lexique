import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import type { WebRuntimeAdapter } from '../src/web/runtime';
import { start, create, save, runtimeCall, failWrite } from './helpers';

async function speech(page: Page, languages = ['en-US', 'fr-CA', 'fr_FR']) {
  await page.addInitScript((languages) => {
    Object.defineProperty(window, 'SpeechSynthesisUtterance', { value: class {
      voice = null; lang = ''; onstart = null; onend = null; onerror = null;
      constructor(readonly text: string) {}
    } });
    const utterances: SpeechSynthesisUtterance[] = [];
    const engine = new EventTarget();
    Object.assign(engine, {
      getVoices: () => languages.map((lang) => ({ lang, name: `System ${lang}`, voiceURI: lang, localService: true, default: false })),
      speak: (utterance: SpeechSynthesisUtterance) => { utterances.push(utterance); },
      cancel: () => {},
    });
    Object.defineProperty(window, 'speechSynthesis', { value: engine });
    Object.assign(window, { speechTest: {
      count: () => utterances.length,
      voices: (next: string[]) => { languages = next; engine.dispatchEvent(new Event('voiceschanged')); },
      event: (index: number, type: string, error?: string) => {
        const event = new Event(type); if (error) Object.assign(event, { error });
        const utterance = utterances[index];
        if (type === 'start') utterance.onstart?.call(utterance, event as SpeechSynthesisEvent);
        if (type === 'end') utterance.onend?.call(utterance, event as SpeechSynthesisEvent);
        if (type === 'error') utterance.onerror?.call(utterance, event as SpeechSynthesisErrorEvent);
      },
    } });
  }, languages);
}

async function enrolled(page: Page, word = 'école') {
  await start(page); await create(page, word); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await expect(page.getByTestId('web-cards')).toContainText('listening');
}

async function enable(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const toggle = page.getByRole('checkbox', { name: 'Enable browser French speech', exact: true });
  await toggle.click(); await expect(toggle).toBeChecked();
  await page.getByRole('button', { name: 'Review', exact: true }).click();
}
async function event(page: Page, index: number, type: string | { readonly error: string }) {
  await page.evaluate(({ index, type, error }) => {
    (window as unknown as { speechTest: { event: (index: number, type: string, error?: string) => void } }).speechTest.event(index, type, error);
  }, { index, type: typeof type === 'string' ? type : 'error', error: typeof type === 'string' ? undefined : type.error });
}

test('only actual current speech start unlocks persistent listening rating and refresh undo', async ({ page }) => {
  await speech(page); await enrolled(page); await enable(page);
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.locator('.queue-review-card')).toHaveAttribute('data-kind', 'listening');
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  const easy = page.getByRole('button', { name: 'Easy', exact: true });
  await expect(easy).toBeDisabled();
  await page.getByRole('button', { name: 'Replay', exact: true }).click();
  await expect(page.getByText('Waiting for speech to start', { exact: true })).toBeVisible();
  await expect(easy).toBeDisabled();
  await event(page, 0, 'start'); await expect(easy).toBeEnabled();
  await event(page, 0, 'end'); await expect(easy).toBeEnabled();
  await easy.click();
  await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled();
  await page.reload(); await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Undo last rating', exact: true }).click();
  const progress = await runtimeCall(page, 'reviewProgress', 2);
  expect(progress).toMatchObject({ ok: true, result: { revision: 2, card: { phase: 'new' } } });
});

test('browser speech opt-in is local and keeps dual cards and user pause', async ({ page }) => {
  await speech(page); await enrolled(page);
  const before = await runtimeCall(page, 'reviewCards', 1);
  await runtimeCall(page, 'reviewPause', 1, true);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const toggle = page.getByRole('checkbox', { name: 'Enable browser French speech', exact: true });
  await expect(toggle).not.toBeChecked();
  await expect(page.getByTestId('web-speech-status')).toContainText('Listening cards deferred');
  const pending = await page.getByTestId('web-pending').textContent();
  await toggle.click(); await expect(toggle).toBeChecked();
  await expect(page.getByRole('combobox', { name: 'French voice', exact: true })).toHaveValue('fr_FR');
  await expect(page.getByTestId('web-speech-status')).toContainText('Browser system speech');
  expect(await runtimeCall(page, 'reviewCards', 1)).toEqual(before);
  expect(await runtimeCall(page, 'reviewPause', 1)).toEqual({ ok: true, result: true });
  await expect(page.getByTestId('web-pending')).toHaveText(pending!);
  await page.reload(); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(toggle).toBeChecked(); await toggle.click(); await expect(toggle).not.toBeChecked();
  expect(await runtimeCall(page, 'reviewPause', 1)).toEqual({ ok: true, result: true });
});

test('no French voice keeps listening deferred and late French variants become available', async ({ page }) => {
  await speech(page, ['en-US', 'french', 'francais']); await enrolled(page); await enable(page);
  await expect(page.getByTestId('web-speech-status')).toContainText('No French voice available');
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.locator('.queue-review-card')).toHaveCount(0);
  await page.evaluate(() => {
    (window as unknown as { speechTest: { voices: (languages: string[]) => void } }).speechTest.voices(['FR_ca', 'fr-BE', 'en-US']);
  });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const voice = page.getByRole('combobox', { name: 'French voice', exact: true });
  await expect(voice.locator('option')).toHaveCount(2); await voice.selectOption('fr-BE');
  await expect(voice).toHaveValue('fr-BE');
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.locator('.queue-review-card')).toHaveAttribute('data-kind', 'listening');
});

test('cancel, errors and new sessions clear eligibility and ignore stale starts', async ({ page }) => {
  await speech(page); await enrolled(page); await enable(page);
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  const easy = page.getByRole('button', { name: 'Easy', exact: true }), replay = page.getByRole('button', { name: 'Replay', exact: true });
  await replay.click(); await event(page, 0, 'start'); await expect(easy).toBeEnabled();
  await page.getByRole('button', { name: 'Cancel playback', exact: true }).click();
  await event(page, 0, 'start'); await expect(easy).toBeDisabled();
  await replay.click(); await event(page, 0, 'start'); await expect(easy).toBeDisabled();
  await event(page, 1, 'start'); await expect(easy).toBeEnabled();
  await replay.click(); await expect(easy).toBeDisabled();
  await event(page, 1, 'start'); await expect(easy).toBeDisabled();
  await event(page, 2, { error: 'not-allowed' });
  await expect(page.getByRole('alert').filter({ hasText: 'denied playback permission' })).toBeVisible();
  await event(page, 2, 'start'); await expect(easy).toBeDisabled();
  await replay.click(); await event(page, 3, 'start'); await expect(easy).toBeEnabled();
  await event(page, 3, { error: 'audio-hardware' }); await expect(easy).toBeDisabled();
  await expect(page.getByRole('alert').filter({ hasText: 'audio-hardware' })).toBeVisible();
  expect(await runtimeCall(page, 'undoTarget')).toEqual({ ok: true, result: null });
});

test('old-card callbacks cannot unlock another card or a reopened listening card', async ({ page }) => {
  await speech(page); await enrolled(page, 'école');
  await create(page, 'maison'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await enable(page); await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.locator('.queue-review-card')).toHaveAttribute('data-kind', 'listening');
  await page.getByRole('button', { name: 'Replay', exact: true }).click();
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.locator('.queue-review-card')).toHaveAttribute('data-kind', 'recognition');
  await event(page, 0, 'start');
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.locator('.queue-review-card')).toHaveAttribute('data-kind', 'listening');
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  const easy = page.getByRole('button', { name: 'Easy', exact: true });
  await event(page, 0, 'start'); await expect(easy).toBeDisabled();
  await page.getByRole('button', { name: 'Replay', exact: true }).click();
  await event(page, 0, 'start'); await expect(easy).toBeDisabled();
  await event(page, 1, 'start'); await expect(easy).toBeEnabled();
  await page.getByRole('button', { name: 'Notes', exact: true }).click();
  await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  await event(page, 1, 'start'); await expect(easy).toBeDisabled();
});

test('a failed local opt-in commit preserves the previous preference and pause', async ({ page }) => {
  await speech(page); await enrolled(page); await runtimeCall(page, 'reviewPause', 1, true);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const toggle = page.getByRole('checkbox', { name: 'Enable browser French speech', exact: true });
  await failWrite(page, 'abort', 'metadata'); await toggle.click();
  await expect(page.getByTestId('web-speech-status').getByRole('alert')).toBeVisible();
  await expect(toggle).not.toBeChecked();
  expect(await runtimeCall(page, 'reviewPause', 1)).toEqual({ ok: true, result: true });
  await page.reload(); await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(toggle).not.toBeChecked();
});

test('removing a selected voice clears playback eligibility', async ({ page }) => {
  await speech(page); await enrolled(page); await enable(page);
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  const easy = page.getByRole('button', { name: 'Easy', exact: true });
  await page.getByRole('button', { name: 'Replay', exact: true }).click();
  await event(page, 0, 'start'); await expect(easy).toBeEnabled();
  await page.evaluate(() => {
    (window as unknown as { speechTest: { voices: (languages: string[]) => void } }).speechTest.voices(['en-US']);
  });
  await expect(page.locator('.rating-choices button:enabled')).toHaveCount(0);
  await event(page, 0, 'start'); await expect(page.locator('.rating-choices button:enabled')).toHaveCount(0);
  await expect(page.getByTestId('web-speech-status')).toContainText('No French voice available');
});

test('production speech rating and undo use the emitted WASM and persistent store', async ({ page }) => {
  test.skip(process.env.WEB_PRODUCTION !== '1', 'Production bundle check');
  await speech(page); await page.goto('/index.html');
  await page.getByLabel('Language', { exact: true }).selectOption('en');
  await expect(page.getByTestId('web-storage')).toContainText(/persistent|best-effort/);
  await create(page, 'école'); await save(page);
  await page.getByRole('button', { name: 'Add to review', exact: true }).click();
  await enable(page); await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await page.getByRole('button', { name: 'Show answer', exact: true }).click();
  const easy = page.getByRole('button', { name: 'Easy', exact: true });
  await page.getByRole('button', { name: 'Replay', exact: true }).click(); await expect(easy).toBeDisabled();
  await event(page, 0, 'start'); await expect(easy).toBeEnabled(); await easy.click();
  await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeEnabled();
  await page.reload(); await page.getByRole('button', { name: 'Review', exact: true }).click();
  await page.getByRole('button', { name: 'Undo last rating', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Undo last rating', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.locator('.queue-review-card')).toHaveAttribute('data-kind', 'listening');
  await page.getByRole('button', { name: 'Show answer', exact: true }).click(); await expect(easy).toBeDisabled();
});

test('the real runtime rejects a listening rating before start and commits only after start', async ({ page }) => {
  await speech(page); await enrolled(page);
  const result = await page.evaluate(async () => {
    const path = '/src/web/runtime.ts';
    const module = await import(path) as { readonly WebRuntimeAdapter: typeof WebRuntimeAdapter };
    const host = new module.WebRuntimeAdapter(() => {});
    try {
      await host.speech.choose({ enabled: true, voice: 'fr_FR' });
      const request = { operation: crypto.randomUUID(), card_id: 2, expected_revision: 0, rating: 'easy' as const, timezone: 'UTC' };
      async function attempt() {
        try { return { ok: true, progress: await host.adapter.rateReview(request) }; }
        catch (cause) { return { ok: false, code: (cause as { readonly code: string }).code }; }
      }
      await host.adapter.reviewPause(1, true); const paused = await attempt();
      await host.adapter.reviewPause(1, false);
      const before = await attempt(); host.speech.play(2, 'école'); const queued = await attempt();
      (window as unknown as { speechTest: { event: (index: number, type: string) => void } }).speechTest.event(0, 'start');
      const started = await attempt(); return { paused, before, queued, started };
    } finally { await host.close(); }
  });
  expect(result.paused).toEqual({ ok: false, code: 'paused' });
  expect(result.before).toEqual({ ok: false, code: 'deferred' });
  expect(result.queued).toEqual({ ok: false, code: 'deferred' });
  expect(result.started).toMatchObject({ ok: true, progress: { revision: 1 } });
  await page.reload();
  expect(await runtimeCall(page, 'reviewProgress', 2)).toMatchObject({ ok: true, result: { revision: 1 } });
});
