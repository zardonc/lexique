import { useEffect, useState } from 'react';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import { useToast } from './components/ui/toast';
import type { Locale } from './content';
import { AiVisionFieldset } from './ocr-ai-vision-settings';
import {
  ocrEngineNames, ocrEngineStatuses, ocrErrorLabels, ocrSettingsMessages,
  tencentSettingsMessages, webWorkerLanguageLabels, webWorkerPsmLabels,
} from './ocr-content';
import { TencentCloudFieldset, type TencentDraftCredentials } from './ocr-tencent-settings';
import { OnnxModelFieldset } from './onnx-model-settings';
import {
  parseOcrError,
  type OcrEngineId, type OcrEngineInfo, type OcrPreferences,
  type TencentCredentialState, type TencentCredentialUpdate,
  type WebWorkerLanguage, type WebWorkerPsmMode,
} from './platform/ocr';
import type { RuntimeAdapter } from './platform/runtime';
import type { AiProviderProfileView } from './platform/translation';
import { errorMessage } from './platform/vocabulary';

const emptyDraft: TencentDraftCredentials = { secretId: '', secretKey: '' };

function resolveTencentDraft(draft: TencentDraftCredentials, partialError: string): TencentCredentialUpdate | undefined {
  const secretId = draft.secretId.trim(), secretKey = draft.secretKey.trim();
  if (!secretId && !secretKey) return undefined;
  if (!secretId || !secretKey) throw new Error(partialError);
  return { secret_id: secretId, secret_key: secretKey };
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

interface ActionContext {
  readonly runtime: RuntimeAdapter;
  readonly locale: Locale;
  readonly prefs: OcrPreferences | null | undefined;
  readonly draft: TencentDraftCredentials;
  readonly setPrefs: (next: OcrPreferences | null) => void;
  readonly setEngines: (next: readonly OcrEngineInfo[]) => void;
  readonly setTencentState: (next: TencentCredentialState) => void;
  readonly setDraft: (next: TencentDraftCredentials) => void;
  readonly setTencentStatus: (next: string) => void;
  readonly setBusy: (next: boolean) => void;
  readonly setError: (next: string) => void;
}

function useOcrSettingsActions(ctx: ActionContext) {
  const text = ocrSettingsMessages[ctx.locale], tcText = tencentSettingsMessages[ctx.locale];
  const notify = useToast();
  const refreshEngines = async () => {
    const refreshed = await ctx.runtime.ocrAvailableEngines();
    if (refreshed) ctx.setEngines(refreshed.filter((engine) => engine.supported));
  };
  const run = async (task: () => Promise<void>) => {
    ctx.setBusy(true); ctx.setError(''); ctx.setTencentStatus('');
    try { await task(); }
    catch (cause: unknown) { ctx.setError(`${text.failure}${errorMessage(cause)}`); }
    finally { ctx.setBusy(false); }
  };
  const save = () => void run(async () => {
    if (!ctx.prefs) return;
    const credsUpdate = resolveTencentDraft(ctx.draft, tcText.partialCreds);
    const next = await ctx.runtime.ocrSettings(ctx.prefs);
    if (!next) throw new Error(text.preview);
    ctx.setPrefs(next);
    if (credsUpdate) {
      const creds = await ctx.runtime.ocrTencentCredentials(credsUpdate);
      if (creds) ctx.setTencentState(creds.state);
      ctx.setDraft(emptyDraft);
    }
    await refreshEngines();
    notify(text.saved);
  });
  const clearTencent = () => void run(async () => {
    const creds = await ctx.runtime.ocrTencentClearCredentials();
    if (creds) ctx.setTencentState(creds.state);
    ctx.setDraft(emptyDraft);
    await refreshEngines();
    notify(tcText.cleared);
  });
  const testTencent = async () => {
    if (!ctx.prefs) return;
    ctx.setBusy(true); ctx.setError(''); ctx.setTencentStatus('');
    try {
      const draftCreds = resolveTencentDraft(ctx.draft, tcText.partialCreds);
      const result = await ctx.runtime.ocrTestTencentCloud(ctx.prefs.tencent_cloud, draftCreds);
      ctx.setTencentStatus(`${tcText.testSuccess}: ${result.host} · ${result.elapsed_ms} ms (${result.detected_text})`);
    } catch (cause: unknown) {
      const parsed = parseOcrError(cause);
      ctx.setTencentStatus(`${tcText.testFailure}${ocrErrorLabels[ctx.locale][parsed.code]}${parsed.message ? ` (${parsed.message})` : ''}`);
    } finally { ctx.setBusy(false); }
  };
  return { save, clearTencent, testTencent };
}

function useOcrSettingsData(runtime: RuntimeAdapter, locale: Locale) {
  const text = ocrSettingsMessages[locale];
  const [prefs, setPrefs] = useState<OcrPreferences | null | undefined>(undefined);
  const [engines, setEngines] = useState<readonly OcrEngineInfo[]>([]);
  const [profiles, setProfiles] = useState<readonly AiProviderProfileView[]>([]);
  const [tencentState, setTencentState] = useState<TencentCredentialState>('missing');
  const [draft, setDraft] = useState<TencentDraftCredentials>(emptyDraft);
  const [tencentStatus, setTencentStatus] = useState('');
  const [busy, setBusy] = useState(false), [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    void Promise.all([runtime.ocrSettings(), runtime.ocrAvailableEngines(), runtime.aiProviderSettings(), runtime.ocrTencentCredentials()])
      .then(([loaded, available, aiSettings, creds]) => {
        if (!active) return;
        setPrefs(loaded);
        setEngines((available ?? []).filter((engine) => engine.supported));
        setProfiles(aiSettings?.profiles ?? []);
        if (creds) setTencentState(creds.state);
      }).catch((cause: unknown) => { if (active) setError(`${text.failure}${errorMessage(cause)}`); });
    return () => { active = false; setDraft(emptyDraft); };
  }, [runtime, text.failure]);

  const refresh = async () => {
    const [loaded, available, aiSettings] = await Promise.all([
      runtime.ocrSettings(), runtime.ocrAvailableEngines(), runtime.aiProviderSettings(),
    ]);
    if (loaded) setPrefs(loaded);
    if (available) setEngines(available.filter((engine) => engine.supported));
    if (aiSettings) setProfiles(aiSettings.profiles);
  };

  const actions = useOcrSettingsActions({
    runtime, locale, prefs, draft, setPrefs, setEngines, setTencentState, setDraft, setTencentStatus, setBusy, setError,
  });
  return { prefs, setPrefs, engines, profiles, tencentState, draft, setDraft, tencentStatus, busy, error, actions, refresh };
}

export function OcrSettingsPanel({ runtime, locale }: { readonly runtime: RuntimeAdapter; readonly locale: Locale }) {
  const text = ocrSettingsMessages[locale], names = ocrEngineNames[locale], statuses = ocrEngineStatuses[locale];
  const data = useOcrSettingsData(runtime, locale);
  const { prefs, setPrefs, engines, profiles, tencentState, draft, setDraft, tencentStatus, busy, error, actions, refresh } = data;

  if (prefs === null) return <section className="ocr-settings" aria-labelledby="ocr-panel-title"><h3 id="ocr-panel-title">{text.title}</h3><p>{text.preview}</p></section>;
  if (!prefs) return <section className="ocr-settings" aria-labelledby="ocr-panel-title"><h3 id="ocr-panel-title">{text.title}</h3><p role="status">{error || text.loading}</p></section>;

  const selectable = engines.length ? engines : [{ engine_id: prefs.active_engine, supported: true, status: 'ready' as const, reason: null }];
  return <section className="ocr-settings" aria-labelledby="ocr-panel-title">
    <h3 id="ocr-panel-title">{text.title}</h3>
    <h4>{text.enginesTitle}</h4>
    <EngineCapabilityList engines={selectable} locale={locale} />
    <label>{text.defaultEngine}<select value={prefs.active_engine} disabled={busy}
      onChange={(event) => setPrefs({ ...prefs, active_engine: event.target.value as OcrEngineId })}>
      {selectable.map((engine) => <option key={engine.engine_id} value={engine.engine_id}>
        {names[engine.engine_id]} ({statuses[engine.status]})
      </option>)}
    </select></label>
    <label><input type="checkbox" checked={prefs.merge_line_breaks} disabled={busy}
      onChange={(event) => setPrefs({ ...prefs, merge_line_breaks: event.target.checked })} />{text.mergeLineBreaks}</label>
    <p>{text.mergeHint}</p>
    <WebWorkerFieldset prefs={prefs} locale={locale} disabled={busy} onChange={(web_worker) => setPrefs({ ...prefs, web_worker })} />
    <OnnxModelFieldset runtime={runtime} locale={locale} prefs={prefs} disabled={busy}
      onChange={(onnx_local) => setPrefs({ ...prefs, onnx_local })} onModelsChanged={refresh} />
    <TencentCloudFieldset value={prefs.tencent_cloud} locale={locale} disabled={busy} credentialState={tencentState}
      draft={draft} statusMessage={tencentStatus} onChange={(tencent_cloud) => setPrefs({ ...prefs, tencent_cloud })}
      onDraftChange={setDraft} onClearCredentials={actions.clearTencent} onTestConnection={() => void actions.testTencent()} />
    <AiVisionFieldset prefs={prefs} profiles={profiles} locale={locale} disabled={busy} runtime={runtime}
      onChange={(ai_vision) => setPrefs({ ...prefs, ai_vision })} />
    <div className="actions"><Button disabled={busy} onClick={actions.save}>{text.save}</Button></div>
    {error && <p role="alert">{error}</p>}
  </section>;
}
