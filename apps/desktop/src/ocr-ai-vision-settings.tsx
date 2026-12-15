import { useState } from 'react';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import type { Locale } from './content';
import { aiVisionPresetLabels, aiVisionSettingsMessages, ocrErrorLabels } from './ocr-content';
import {
  isLoopbackBaseUrl, parseOcrError,
  type AiVisionOcrPreset, type OcrPreferences,
} from './platform/ocr';
import type { RuntimeAdapter } from './platform/runtime';
import type { AiProviderProfileView } from './platform/translation';

const presetOptions: readonly AiVisionOcrPreset[] = [
  'plain_text', 'structured_markdown', 'formula_latex', 'table_markdown', 'custom',
];

function clampInt(raw: string, min: number, max: number): number | null {
  const parsed = Number.parseInt(raw, 10);
  return Number.isNaN(parsed) ? null : Math.max(min, Math.min(max, parsed));
}

function privacyText(
  selected: AiProviderProfileView | undefined,
  text: (typeof aiVisionSettingsMessages)[Locale],
) {
  if (!selected) return { kind: 'remote' as const, copy: `${text.privacyRemote} ${text.unboundHint}` };
  if (isLoopbackBaseUrl(selected.base_url)) return { kind: 'local' as const, copy: text.privacyLocal };
  return { kind: 'remote' as const, copy: text.privacyRemote };
}

function AiVisionNumericControls({ ai, text, disabled, onChange }: {
  readonly ai: OcrPreferences['ai_vision'];
  readonly text: (typeof aiVisionSettingsMessages)[Locale];
  readonly disabled: boolean;
  readonly onChange: (next: OcrPreferences['ai_vision']) => void;
}) {
  return <>
    <label>{text.maxImageSide}<Input type="number" min={256} max={4096} value={ai.max_image_side} disabled={disabled}
      onChange={(event) => {
        const value = clampInt(event.target.value, 256, 4096);
        if (value !== null) onChange({ ...ai, max_image_side: value });
      }} /></label>
    <label>{text.jpegQuality}<Input type="number" min={10} max={100} value={ai.jpeg_quality} disabled={disabled}
      onChange={(event) => {
        const value = clampInt(event.target.value, 10, 100);
        if (value !== null) onChange({ ...ai, jpeg_quality: value });
      }} /></label>
    <label><input type="checkbox" checked={ai.stream} disabled={disabled}
      onChange={(event) => onChange({ ...ai, stream: event.target.checked })} />{text.stream}</label>
    <label>{text.timeout}<Input type="number" min={1} max={180} value={ai.timeout_seconds} disabled={disabled}
      onChange={(event) => {
        const value = clampInt(event.target.value, 1, 180);
        if (value !== null) onChange({ ...ai, timeout_seconds: value });
      }} /></label>
  </>;
}

function useAiVisionTest(runtime: RuntimeAdapter, locale: Locale) {
  const text = aiVisionSettingsMessages[locale];
  const [testing, setTesting] = useState(false);
  const [status, setStatus] = useState('');

  async function run(ai: OcrPreferences['ai_vision']) {
    if (!ai.profile_id) return;
    setTesting(true);
    setStatus(text.testing);
    try {
      const result = await runtime.ocrTestAiVision({
        profile_id: ai.profile_id, model_override: ai.model_override, timeout_seconds: ai.timeout_seconds,
      });
      setStatus(`${text.testSuccess}: ${result.host} · ${result.model} · ${result.elapsed_ms} ms (${result.text})`);
    } catch (cause: unknown) {
      const parsed = parseOcrError(cause);
      const label = ocrErrorLabels[locale][parsed.code];
      setStatus(`${text.testFailure}${label}${parsed.message ? ` (${parsed.message})` : ''}`);
    } finally {
      setTesting(false);
    }
  }

  return { testing, status, run };
}

export function AiVisionFieldset({ prefs, profiles, locale, disabled, runtime, onChange }: {
  readonly prefs: OcrPreferences;
  readonly profiles: readonly AiProviderProfileView[];
  readonly locale: Locale;
  readonly disabled: boolean;
  readonly runtime: RuntimeAdapter;
  readonly onChange: (next: OcrPreferences['ai_vision']) => void;
}) {
  const text = aiVisionSettingsMessages[locale], presetLabels = aiVisionPresetLabels[locale], ai = prefs.ai_vision;
  const selected = profiles.find((profile) => profile.id === ai.profile_id);
  const privacy = privacyText(selected, text);
  const visionTest = useAiVisionTest(runtime, locale);

  return <fieldset className="ocr-ai-vision-settings">
    <legend>{text.title}</legend>
    <p className="ocr-privacy-notice" data-privacy={privacy.kind}>{privacy.copy}</p>
    <label>{text.profile}<select value={ai.profile_id ?? ''} disabled={disabled}
      onChange={(event) => onChange({ ...ai, profile_id: event.target.value || null })}>
      <option value="">{text.unbound}</option>
      {profiles.map((profile) => <option key={profile.id} value={profile.id}>
        {profile.name} ({profile.default_model || profile.base_url || profile.id})
      </option>)}
    </select></label>
    <label>{text.modelOverride}<Input value={ai.model_override} maxLength={256} disabled={disabled}
      placeholder={selected?.default_model || ''}
      onChange={(event) => onChange({ ...ai, model_override: event.target.value })} /></label>
    <label>{text.preset}<select value={ai.preset} disabled={disabled}
      onChange={(event) => onChange({ ...ai, preset: event.target.value as AiVisionOcrPreset })}>
      {presetOptions.map((preset) => <option key={preset} value={preset}>{presetLabels[preset]}</option>)}
    </select></label>
    <p>{text.presetHint}</p>
    <label>{text.customPrompt}<textarea className="ocr-ai-custom-prompt" rows={3} maxLength={4000}
      value={ai.custom_prompt} disabled={disabled} placeholder={text.customPromptPlaceholder}
      onChange={(event) => onChange({ ...ai, custom_prompt: event.target.value })} /></label>
    <AiVisionNumericControls ai={ai} text={text} disabled={disabled} onChange={onChange} />
    <div className="actions">
      <Button type="button" variant="outline" disabled={disabled || visionTest.testing || !ai.profile_id}
        onClick={() => void visionTest.run(ai)}>{text.testButton}</Button>
    </div>
    {visionTest.status && <p role="status">{visionTest.status}</p>}
  </fieldset>;
}
