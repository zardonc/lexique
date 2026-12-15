import { useEffect, useState } from 'react';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import { useToast } from './components/ui/toast';
import type { Locale } from './content';
import { AiVisionFieldset } from './ocr-ai-vision-settings';
import {
  appleVisionLevelLabels, ocrEngineNames, ocrEngineStatuses, ocrSettingsMessages,
  webWorkerLanguageLabels, webWorkerPsmLabels,
} from './ocr-content';
import { OnnxModelFieldset } from './onnx-model-settings';
import type { OcrEngineId, OcrEngineInfo, OcrPreferences, WebWorkerLanguage, WebWorkerPsmMode } from './platform/ocr';
import type { RuntimeAdapter } from './platform/runtime';
import type { AiProviderProfileView } from './platform/translation';
import { errorMessage } from './platform/vocabulary';

const defaultAppleLanguages = ['fr-FR', 'en-US', 'zh-Hans'] as const;

function parseLanguages(raw: string): readonly string[] {
  const unique: string[] = [];
  for (const token of raw.split(',')) {
    const trimmed = token.trim().slice(0, 64);
    if (trimmed && !unique.includes(trimmed)) unique.push(trimmed);
  }
  return unique.length ? unique.slice(0, 32) : defaultAppleLanguages;
}

function EngineCapabilityList({ engines, locale }: { readonly engines: readonly OcrEngineInfo[]; readonly locale: Locale }) {
  const names = ocrEngineNames[locale], statuses = ocrEngineStatuses[locale];
  return <ul className="ocr-engine-list">{engines.map((engine) => <li key={engine.engine_id}>
    <strong>{names[engine.engine_id]}</strong>
    <span className="ocr-status-badge" data-status={engine.status}>{statuses[engine.status]}</span>
    {engine.reason && <span className="ocr-engine-reason">{engine.reason}</span>}
  </li>)}</ul>;
}

function WebWorkerFieldset({ prefs, locale, disabled, onChange }: {
  readonly prefs: OcrPreferences; readonly locale: Locale; readonly disabled: boolean;
  readonly onChange: (next: OcrPreferences['web_worker']) => void;
}) {
  const text = ocrSettingsMessages[locale], ww = prefs.web_worker;
  const langLabels = webWorkerLanguageLabels[locale], psmLabels = webWorkerPsmLabels[locale];
  const languages: readonly WebWorkerLanguage[] = ['fra+eng', 'fra', 'eng'];
  const psmModes: readonly WebWorkerPsmMode[] = ['auto', 'block', 'single_line'];
  return <fieldset>
    <legend>{text.webWorkerTitle}</legend>
    <label>{text.languages}<select value={ww.languages} disabled={disabled}
      onChange={(event) => onChange({ ...ww, languages: event.target.value as WebWorkerLanguage })}>
      {languages.map((lang) => <option key={lang} value={lang}>{langLabels[lang]}</option>)}
    </select></label>
    <label><input type="checkbox" checked={ww.upscale_small_images} disabled={disabled}
      onChange={(event) => onChange({ ...ww, upscale_small_images: event.target.checked })} />{text.upscale}</label>
    <label><input type="checkbox" checked={ww.auto_invert_dark} disabled={disabled}
      onChange={(event) => onChange({ ...ww, auto_invert_dark: event.target.checked })} />{text.autoInvert}</label>
    <label><input type="checkbox" checked={ww.adaptive_threshold} disabled={disabled}
      onChange={(event) => onChange({ ...ww, adaptive_threshold: event.target.checked })} />{text.adaptiveThreshold}</label>
    <label>{text.psm}<select value={ww.psm_mode} disabled={disabled}
      onChange={(event) => onChange({ ...ww, psm_mode: event.target.value as WebWorkerPsmMode })}>
      {psmModes.map((mode) => <option key={mode} value={mode}>{psmLabels[mode]}</option>)}
    </select></label>
    <label>{text.idleTimeout}<Input type="number" min={1} max={120} value={ww.idle_timeout_minutes} disabled={disabled}
      onChange={(event) => {
        const parsed = Number.parseInt(event.target.value, 10);
        if (!Number.isNaN(parsed)) onChange({ ...ww, idle_timeout_minutes: Math.max(1, Math.min(120, parsed)) });
      }} /></label>
  </fieldset>;
}

function AppleVisionFieldset({ prefs, engine, locale, disabled, onChange, onOpenPermission }: {
  readonly prefs: OcrPreferences['apple_vision']; readonly engine: OcrEngineInfo; readonly locale: Locale;
  readonly disabled: boolean; readonly onChange: (next: OcrPreferences['apple_vision']) => void;
  readonly onOpenPermission: () => void;
}) {
  const text = ocrSettingsMessages[locale], levels = appleVisionLevelLabels[locale];
  const [langDraft, setLangDraft] = useState(prefs.recognition_languages.join(', '));
  useEffect(() => { setLangDraft(prefs.recognition_languages.join(', ')); }, [prefs.recognition_languages]);
  const showAutoDetect = engine.supports_auto_language_detection === true;
  const denied = engine.status === 'permission_denied';
  return <fieldset className="ocr-apple-vision-settings">
    <legend>{text.appleVisionTitle}</legend>
    <p className="ocr-permission-row">
      <span>{text.permissionStatus}{denied ? text.permissionDenied : text.permissionGranted}</span>{' '}
      <Button type="button" variant="outline" disabled={disabled} onClick={onOpenPermission}>
        {text.openScreenRecordingSettings}
      </Button>
    </p>
    <label>{text.recognitionLevel}<select value={prefs.recognition_level} disabled={disabled}
      onChange={(event) => onChange({ ...prefs, recognition_level: event.target.value as 'accurate' | 'fast' })}>
      <option value="accurate">{levels.accurate}</option>
      <option value="fast">{levels.fast}</option>
    </select></label>
    <label><input type="checkbox" checked={prefs.uses_language_correction} disabled={disabled}
      onChange={(event) => onChange({ ...prefs, uses_language_correction: event.target.checked })} />{text.usesLanguageCorrection}</label>
    {showAutoDetect && <label><input type="checkbox" checked={prefs.automatically_detects_language} disabled={disabled}
      onChange={(event) => onChange({ ...prefs, automatically_detects_language: event.target.checked })} />{text.automaticallyDetectsLanguage}</label>}
    <label>{text.recognitionLanguages}<Input type="text" value={langDraft} disabled={disabled}
      onChange={(event) => {
        setLangDraft(event.target.value);
        onChange({ ...prefs, recognition_languages: parseLanguages(event.target.value) });
      }} /></label>
    <p>{text.recognitionLanguagesHint}</p>
  </fieldset>;
}

function OcrGeneralControls({ prefs, selectable, locale, disabled, onChange }: {
  readonly prefs: OcrPreferences; readonly selectable: readonly OcrEngineInfo[]; readonly locale: Locale;
  readonly disabled: boolean; readonly onChange: (next: OcrPreferences) => void;
}) {
  const text = ocrSettingsMessages[locale], names = ocrEngineNames[locale], statuses = ocrEngineStatuses[locale];
  return <>
    <label>{text.defaultEngine}<select value={prefs.active_engine} disabled={disabled}
      onChange={(event) => onChange({ ...prefs, active_engine: event.target.value as OcrEngineId })}>
      {selectable.map((engine) => <option key={engine.engine_id} value={engine.engine_id}>
        {names[engine.engine_id]} ({statuses[engine.status]})
      </option>)}
    </select></label>
    <label><input type="checkbox" checked={prefs.auto_fallback_to_local} disabled={disabled}
      onChange={(event) => onChange({ ...prefs, auto_fallback_to_local: event.target.checked })} />{text.autoFallback}</label>
    <p>{text.autoFallbackHint}</p>
    <label><input type="checkbox" checked={prefs.merge_line_breaks} disabled={disabled}
      onChange={(event) => onChange({ ...prefs, merge_line_breaks: event.target.checked })} />{text.mergeLineBreaks}</label>
    <p>{text.mergeHint}</p>
  </>;
}

function useOcrSettingsState(runtime: RuntimeAdapter, locale: Locale) {
  const text = ocrSettingsMessages[locale], notify = useToast();
  const [prefs, setPrefs] = useState<OcrPreferences | null | undefined>(undefined);
  const [engines, setEngines] = useState<readonly OcrEngineInfo[]>([]);
  const [profiles, setProfiles] = useState<readonly AiProviderProfileView[]>([]);
  const [busy, setBusy] = useState(false), [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    void Promise.all([runtime.ocrSettings(), runtime.ocrAvailableEngines(), runtime.aiProviderSettings()])
      .then(([loaded, available, aiSettings]) => {
        if (!active) return;
        setPrefs(loaded);
        setEngines((available ?? []).filter((engine) => engine.supported));
        setProfiles(aiSettings?.profiles ?? []);
      }).catch((cause: unknown) => { if (active) setError(`${text.failure}${errorMessage(cause)}`); });
    return () => { active = false; };
  }, [runtime, text.failure]);

  async function refresh() {
    const [loaded, available, aiSettings] = await Promise.all([
      runtime.ocrSettings(), runtime.ocrAvailableEngines(), runtime.aiProviderSettings(),
    ]);
    if (loaded) setPrefs(loaded);
    if (available) setEngines(available.filter((engine) => engine.supported));
    if (aiSettings) setProfiles(aiSettings.profiles);
  }

  async function save() {
    if (!prefs) return;
    setBusy(true); setError('');
    try {
      const next = await runtime.ocrSettings(prefs);
      if (!next) throw new Error(text.preview);
      setPrefs(next);
      await refresh();
      notify(text.saved);
    } catch (cause: unknown) { setError(`${text.failure}${errorMessage(cause)}`); }
    finally { setBusy(false); }
  }

  function openScreenRecording() {
    setError('');
    void runtime.ocrOpenScreenRecordingSettings().catch((cause: unknown) => setError(`${text.failure}${errorMessage(cause)}`));
  }

  return { prefs, setPrefs, engines, profiles, busy, error, save, refresh, openScreenRecording };
}

export function OcrSettingsPanel({ runtime, locale }: { readonly runtime: RuntimeAdapter; readonly locale: Locale }) {
  const text = ocrSettingsMessages[locale];
  const { prefs, setPrefs, engines, profiles, busy, error, save, refresh, openScreenRecording } = useOcrSettingsState(runtime, locale);

  if (prefs === null) return <section className="ocr-settings" aria-labelledby="ocr-panel-title"><h3 id="ocr-panel-title">{text.title}</h3><p>{text.preview}</p></section>;
  if (!prefs) return <section className="ocr-settings" aria-labelledby="ocr-panel-title"><h3 id="ocr-panel-title">{text.title}</h3><p role="status">{error || text.loading}</p></section>;

  const selectable = engines.length ? engines : [{ engine_id: prefs.active_engine, supported: true, status: 'ready' as const, reason: null }];
  const appleVisionEngine = engines.find((engine) => engine.engine_id === 'apple_vision' && engine.supported);
  return <section className="ocr-settings" aria-labelledby="ocr-panel-title">
    <h3 id="ocr-panel-title">{text.title}</h3>
    <h4>{text.enginesTitle}</h4>
    <EngineCapabilityList engines={selectable} locale={locale} />
    <OcrGeneralControls prefs={prefs} selectable={selectable} locale={locale} disabled={busy} onChange={setPrefs} />
    <WebWorkerFieldset prefs={prefs} locale={locale} disabled={busy}
      onChange={(web_worker) => setPrefs({ ...prefs, web_worker })} />
    {appleVisionEngine && <AppleVisionFieldset prefs={prefs.apple_vision} engine={appleVisionEngine} locale={locale}
      disabled={busy} onChange={(apple_vision) => setPrefs({ ...prefs, apple_vision })}
      onOpenPermission={openScreenRecording} />}
    <OnnxModelFieldset runtime={runtime} locale={locale} prefs={prefs} disabled={busy}
      onChange={(onnx_local) => setPrefs({ ...prefs, onnx_local })} onModelsChanged={refresh} />
    <AiVisionFieldset prefs={prefs} profiles={profiles} locale={locale} disabled={busy} runtime={runtime}
      onChange={(ai_vision) => setPrefs({ ...prefs, ai_vision })} />
    <div className="actions"><Button disabled={busy} onClick={() => void save()}>{text.save}</Button></div>
    {error && <p role="alert">{error}</p>}
  </section>;
}
