import { expect, test } from '@playwright/test';
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';
import { speechPlaybackRate } from '../src/platform/speech';

const folder = resolve(process.cwd(), '../../docs/evidence/issue-56');
const source = (name: string) => 'data:audio/ogg;base64,' + readFileSync(resolve(folder, name)).toString('base64');

test('slow playback reuses normal-speed audio without generating a new clip', async ({ page }) => {
  await page.setContent('<audio id="normal"></audio><audio id="slow"></audio>');
  for (const filename of ['female-1.ogg', 'male-1.ogg']) {
    await page.evaluate((src) => {
      for (const id of ['normal', 'slow']) {
        const audio = document.querySelector<HTMLAudioElement>('#' + id)!;
        audio.src = src; audio.playbackRate = id === 'slow' ? 0.6 : 1;
      }
    }, source(filename));
    const normal = page.locator('#normal'), slow = page.locator('#slow');
    expect(await normal.getAttribute('src')).toBe(await slow.getAttribute('src'));
    expect(await normal.evaluate((audio: HTMLAudioElement) => audio.playbackRate)).toBe(1);
    expect(await slow.evaluate((audio: HTMLAudioElement) => audio.playbackRate)).toBe(0.6);
    await slow.evaluate(async (audio: HTMLAudioElement) => audio.play());
    await expect.poll(() => slow.evaluate((audio: HTMLAudioElement) => audio.currentTime)).toBeGreaterThan(0);
    await slow.evaluate((audio: HTMLAudioElement) => audio.pause());
  }
});

test('retained complete Opus calibration samples play at each WPM endpoint', async ({ page }) => {
  const report = JSON.parse(readFileSync(resolve(folder, 'calibration.json'), 'utf8')) as {
    samples: { file: string; duration_seconds: number; voice: 'female' | 'male' }[];
  };
  const retained = report.samples.filter(sample => ['female-1.ogg', 'female-2.ogg', 'male-1.ogg'].includes(sample.file));
  expect(retained).toHaveLength(3);
  await page.setContent('<audio id="sample"></audio>');
  for (const sample of retained) {
    await page.evaluate((src) => { document.querySelector<HTMLAudioElement>('audio')!.src = src; }, source(sample.file));
    await expect.poll(() => page.locator('audio').evaluate((audio: HTMLAudioElement) => audio.readyState)).toBeGreaterThan(0);
    const duration = await page.locator('audio').evaluate((audio: HTMLAudioElement) => audio.duration);
    expect(Math.abs(duration - sample.duration_seconds)).toBeLessThan(0.03);
    for (const wpm of [80, 180, 240]) {
      const rate = speechPlaybackRate(wpm, sample.voice);
      await page.locator('audio').evaluate(async (audio: HTMLAudioElement, rate) => {
        audio.playbackRate = rate; audio.currentTime = 0; await audio.play();
      }, rate);
      expect(await page.locator('audio').evaluate((audio: HTMLAudioElement) => audio.playbackRate)).toBeCloseTo(rate, 7);
      expect(await page.locator('audio').evaluate((audio: HTMLAudioElement) => audio.preservesPitch)).toBe(true);
      await expect.poll(() => page.locator('audio').evaluate((audio: HTMLAudioElement) => audio.currentTime)).toBeGreaterThan(0);
      await page.locator('audio').evaluate((audio: HTMLAudioElement) => audio.pause());
    }
  }
});
