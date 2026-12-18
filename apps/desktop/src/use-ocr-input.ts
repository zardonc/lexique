import { useEffect, useRef, useState } from 'react';
import type {
  AiVisionOcrPreset, OcrEngineId, OcrEngineInfo, OcrError, OcrFallbackInfo,
  OcrOnnxStatus, OcrPreferences, OnnxLanguagePack, OnnxModelTier,
} from './platform/ocr';
import { parseOcrError, postprocessWebWorkerText, resolveWebWorkerPsm } from './platform/ocr';
import type { RuntimeAdapter } from './platform/runtime';
import type { OcrImage, SelectionEvent } from './platform/selection';
import { errorMessage } from './platform/vocabulary';
import { ResidentOcrWorker } from './ocr-worker-client';

export interface OnnxPackSelection {
  readonly tier: OnnxModelTier;
  readonly language: OnnxLanguagePack;
}

export interface SwitchEngineOptions {
  readonly preset?: AiVisionOcrPreset;
  readonly onnxPack?: OnnxPackSelection;
}

interface OcrState {
  readonly image?: OcrImage;
  readonly busy: boolean;
  readonly progress: number;
  readonly confidence?: number;
  readonly elapsedMs?: number;
  readonly lastEngine?: OcrEngineId;
  readonly lastPreset?: AiVisionOcrPreset;
  readonly lastOnnxPack?: OnnxPackSelection;
  readonly fallbackFrom?: OcrFallbackInfo;
  readonly error?: OcrError;
  readonly empty: boolean;
}

interface CompletedOcr {
  readonly text: string;
  readonly engine: OcrEngineId;
  readonly elapsedMs: number;
  readonly confidence?: number;
  readonly fallbackFrom?: OcrFallbackInfo;
}

interface RecognizeRunParams {
  readonly targetImage: OcrImage;
  readonly engineOverride?: OcrEngineId;
  readonly presetOverride?: AiVisionOcrPreset | null;
  readonly onnxPackOverride?: OnnxPackSelection | null;
  readonly explicitId?: number;
  readonly refreshPrefs?: boolean;
}

const initialState: OcrState = { busy: false, progress: 0, empty: false };

interface UseOcrOptions {
  readonly selection?: SelectionEvent;
  readonly visible: boolean;
  readonly edit: (value: string) => void;
}

async function runWebWorker(
  worker: ResidentOcrWorker,
  params: {
    readonly requestId: number;
    readonly image: OcrImage;
    readonly sourceDimensions: { readonly width: number; readonly height: number };
    readonly prefs?: OcrPreferences | null;
    readonly fallbackFrom?: OcrFallbackInfo;
    readonly onProgress: (p: number) => void;
  },
): Promise<CompletedOcr> {
  const ww = params.prefs?.web_worker;
  const psm = resolveWebWorkerPsm(
    ww?.psm_mode ?? 'auto',
    params.sourceDimensions.width,
    params.sourceDimensions.height,
  );
  const raw = await worker.recognize({
    requestId: params.requestId,
    image: params.image.data_url,
    languages: ww?.languages ?? 'fra+eng',
    psm,
    idleTimeoutMinutes: ww?.idle_timeout_minutes ?? 10,
    onProgress: params.onProgress,
  });
  const processed = postprocessWebWorkerText(raw.text, params.prefs?.merge_line_breaks ?? false);
  return {
    text: processed.text,
    engine: 'web_worker',
    elapsedMs: raw.elapsedMs,
    confidence: raw.confidence,
    fallbackFrom: params.fallbackFrom,
  };
}

function fromNativeResult(response: Extract<Awaited<ReturnType<RuntimeAdapter['ocrRecognize']>>, { readonly kind: 'result' }>): CompletedOcr {
  return {
    text: response.text, engine: response.engine_id, elapsedMs: response.elapsed_ms,
    confidence: response.confidence ?? undefined, fallbackFrom: response.fallback_from ?? undefined,
  };
}

function effectiveEngineOf(requested?: OcrEngineId, prefs?: OcrPreferences | null): OcrEngineId {
  return requested ?? prefs?.active_engine ?? 'web_worker';
}

function buildRecognizeRequest(
  effectiveEngine: OcrEngineId,
  params: {
    readonly requestId: number;
    readonly requestedEngine?: OcrEngineId;
    readonly requestedPreset?: AiVisionOcrPreset;
    readonly requestedOnnxPack?: OnnxPackSelection;
  },
) {
  return {
    request_id: params.requestId,
    engine_id: params.requestedEngine ?? null,
    ai_vision_preset: effectiveEngine === 'ai_vision' ? (params.requestedPreset ?? null) : null,
    onnx_tier: effectiveEngine === 'onnx_local' ? (params.requestedOnnxPack?.tier ?? null) : null,
    onnx_language_pack: effectiveEngine === 'onnx_local' ? (params.requestedOnnxPack?.language ?? null) : null,
  };
}

async function executeRecognition(
  runtime: RuntimeAdapter,
  worker: ResidentOcrWorker,
  params: {
    readonly requestId: number;
    readonly image: OcrImage;
    readonly requestedEngine?: OcrEngineId;
    readonly requestedPreset?: AiVisionOcrPreset;
    readonly requestedOnnxPack?: OnnxPackSelection;
    readonly prefs: OcrPreferences | null;
    readonly onProgress: (p: number) => void;
  },
): Promise<CompletedOcr> {
  const effectiveEngine = effectiveEngineOf(params.requestedEngine, params.prefs);
  if (effectiveEngine !== 'web_worker') worker.scheduleSwitchUnload(30_000);
  const response = await runtime.ocrRecognize(buildRecognizeRequest(effectiveEngine, params));
  if (response?.kind === 'result') return fromNativeResult(response);
  if (!response && effectiveEngine !== 'web_worker') throw { code: 'unconfigured', message: 'Desktop runtime required' };
  const image = response ? response.image : params.image;
  const sourceDimensions = { width: params.image.width, height: params.image.height };
  const fallbackFrom = response?.fallback_from ?? undefined;
  return runWebWorker(worker, {
    requestId: params.requestId, image, sourceDimensions, prefs: params.prefs, fallbackFrom, onProgress: params.onProgress,
  });
}

function firstRejectedReason(results: readonly PromiseSettledResult<unknown>[]): unknown {
  for (const item of results) {
    if (item.status === 'rejected') return item.reason;
  }
  return undefined;
}

function ocrDefaultsKey(prefs: OcrPreferences | null | undefined): string | undefined {
  if (!prefs) return undefined;
  return `${prefs.active_engine}:${prefs.ai_vision.preset}:${prefs.onnx_local.tier}:${prefs.onnx_local.language_pack}`;
}

interface ResolvedPrefs {
  readonly prefs: OcrPreferences | null;
  readonly defaultsChanged: boolean;
}

function useOcrCapabilities(runtime: RuntimeAdapter, visible: boolean, onDefaultsChanged: () => void) {
  const [preferences, setPreferences] = useState<OcrPreferences | null | undefined>(undefined);
  const [availableEngines, setAvailableEngines] = useState<readonly OcrEngineInfo[] | null | undefined>(undefined);
  const [onnxStatus, setOnnxStatus] = useState<OcrOnnxStatus | null | undefined>(undefined);
  const [capabilityError, setCapabilityError] = useState<OcrError | undefined>(undefined);
  const prefsRef = useRef<OcrPreferences | null | undefined>(undefined);
  const defaultsKeyRef = useRef<string | undefined>(undefined);
  const onDefaultsChangedRef = useRef(onDefaultsChanged);
  onDefaultsChangedRef.current = onDefaultsChanged;

  function applyLoadedPrefs(loaded: OcrPreferences | null): boolean {
    const nextKey = ocrDefaultsKey(loaded);
    const changed = nextKey !== undefined && defaultsKeyRef.current !== undefined && defaultsKeyRef.current !== nextKey;
    if (nextKey !== undefined) defaultsKeyRef.current = nextKey;
    prefsRef.current = loaded;
    setPreferences(loaded);
    if (changed) onDefaultsChangedRef.current();
    return changed;
  }

  useEffect(() => {
    if (!visible) {
      prefsRef.current = undefined;
      return;
    }
    let active = true;
    void Promise.allSettled([
      runtime.ocrSettings(),
      runtime.ocrAvailableEngines(),
      runtime.ocrOnnxStatus(),
    ]).then(([prefsRes, enginesRes, onnxRes]) => {
      if (!active) return;
      if (prefsRes.status === 'fulfilled') applyLoadedPrefs(prefsRes.value);
      if (enginesRes.status === 'fulfilled') setAvailableEngines(enginesRes.value);
      if (onnxRes.status === 'fulfilled') setOnnxStatus(onnxRes.value);
      const failure = firstRejectedReason([prefsRes, enginesRes, onnxRes]);
      setCapabilityError(failure === undefined ? undefined : parseOcrError(failure));
    });
    return () => { active = false; };
  }, [runtime, visible]);

  async function resolvePrefs(forceRefresh = false): Promise<ResolvedPrefs> {
    if (!forceRefresh && prefsRef.current !== undefined) return { prefs: prefsRef.current, defaultsChanged: false };
    const loaded = await runtime.ocrSettings();
    const defaultsChanged = applyLoadedPrefs(loaded);
    return { prefs: loaded, defaultsChanged };
  }

  return { preferences, availableEngines, onnxStatus, capabilityError, resolvePrefs };
}

function appendStreamed(current: string, delta: string): string {
  return Array.from(current + delta).slice(0, 5_000).join('');
}

function nextRequestId(current: number, explicitId?: number): number {
  return explicitId ? Math.max(current + 1, explicitId) : current + 1;
}

function resolveOverride<T>(override: T | null | undefined, current: T | undefined): T | undefined {
  return override === null ? undefined : (override ?? current);
}

function resolveLastPreset(
  engine: OcrEngineId,
  requestedPreset: AiVisionOcrPreset | undefined,
  prefs: OcrPreferences | null,
): AiVisionOcrPreset | undefined {
  return engine === 'ai_vision' ? (requestedPreset ?? prefs?.ai_vision.preset) : undefined;
}

function resolveLastOnnxPack(
  engine: OcrEngineId,
  requestedPack: OnnxPackSelection | undefined,
  prefs: OcrPreferences | null,
): OnnxPackSelection | undefined {
  if (engine !== 'onnx_local') return undefined;
  if (requestedPack) return requestedPack;
  if (!prefs) return undefined;
  return { tier: prefs.onnx_local.tier, language: prefs.onnx_local.language_pack };
}

function applyErrorState(current: OcrState, cause: unknown): OcrState {
  const parsed = parseOcrError(cause);
  return { ...current, busy: false, error: parsed.code === 'cancelled' ? undefined : parsed };
}

function applyCompletedState(
  current: OcrState,
  done: CompletedOcr,
  meta: { readonly lastPreset?: AiVisionOcrPreset; readonly lastOnnxPack?: OnnxPackSelection },
): OcrState {
  return {
    ...current, busy: false, lastEngine: done.engine, lastPreset: meta.lastPreset,
    lastOnnxPack: meta.lastOnnxPack, elapsedMs: done.elapsedMs,
    confidence: done.confidence, fallbackFrom: done.fallbackFrom, empty: !done.text.trim(),
  };
}

function subscribeOcrStream(
  runtime: RuntimeAdapter,
  options: { readonly identity: number; readonly requestRef: { readonly current: number }; readonly edit: (value: string) => void; readonly failed: (cause: unknown) => void },
) {
  let streamed = '';
  return runtime.listenOcrStream((event) => {
    if (options.identity !== options.requestRef.current || event.request_id !== options.identity) return;
    streamed = appendStreamed(streamed, event.delta);
    if (streamed) options.edit(streamed);
  }, options.failed);
}

function useOcrOverrides() {
  const [engine, setEngine] = useState<OcrEngineId | undefined>(undefined);
  const [preset, setPreset] = useState<AiVisionOcrPreset | undefined>(undefined);
  const [onnxPack, setOnnxPack] = useState<OnnxPackSelection | undefined>(undefined);

  function clear() { setEngine(undefined); setPreset(undefined); setOnnxPack(undefined); }
  function select(engineId: OcrEngineId, options?: SwitchEngineOptions) {
    const nextPreset = engineId === 'ai_vision' ? options?.preset : undefined;
    const nextOnnx = engineId === 'onnx_local' ? options?.onnxPack : undefined;
    setEngine(engineId); setPreset(nextPreset); setOnnxPack(nextOnnx);
    return { nextPreset, nextOnnx };
  }

  return { engine, preset, onnxPack, clear, select };
}

interface OcrRunnerOptions {
  readonly edit: (value: string) => void;
  readonly overrides: ReturnType<typeof useOcrOverrides>;
  readonly resolvePrefs: (forceRefresh?: boolean) => Promise<ResolvedPrefs>;
}

function useOcrRunner(runtime: RuntimeAdapter, { edit, overrides, resolvePrefs }: OcrRunnerOptions) {
  const [state, setState] = useState<OcrState>(initialState);
  const requestRef = useRef(0), activeNativeRequestRef = useRef<number | undefined>(undefined), workerRef = useRef<ResidentOcrWorker | undefined>(undefined);

  function stop() {
    const previousId = activeNativeRequestRef.current; activeNativeRequestRef.current = undefined;
    requestRef.current++; workerRef.current?.abortInFlight();
    if (previousId !== undefined) void runtime.ocrCancel(previousId);
    setState((current) => ({ ...current, busy: false }));
  }
  function reset() { setState(initialState); }

  async function executeForRequest(identity: number, params: RecognizeRunParams) {
    const { prefs, defaultsChanged } = await resolvePrefs(params.refreshPrefs);
    if (identity !== requestRef.current) return;
    const requestedEngine = params.engineOverride ?? (defaultsChanged ? undefined : overrides.engine);
    const requestedPreset = resolveOverride(params.presetOverride, defaultsChanged ? undefined : overrides.preset);
    const requestedOnnxPack = resolveOverride(params.onnxPackOverride, defaultsChanged ? undefined : overrides.onnxPack);
    const worker = workerRef.current ?? (workerRef.current = new ResidentOcrWorker());
    const done = await executeRecognition(runtime, worker, {
      requestId: identity, image: params.targetImage, requestedEngine, requestedPreset, requestedOnnxPack, prefs,
      onProgress: (progress) => { if (identity === requestRef.current) setState((current) => ({ ...current, progress })); },
    });
    if (identity !== requestRef.current) return;
    setState((current) => applyCompletedState(current, done, {
      lastPreset: resolveLastPreset(done.engine, requestedPreset, prefs),
      lastOnnxPack: resolveLastOnnxPack(done.engine, requestedOnnxPack, prefs),
    }));
    if (done.text.trim()) edit(done.text);
  }

  async function runRecognize(params: RecognizeRunParams) {
    const previousId = activeNativeRequestRef.current, identity = nextRequestId(requestRef.current, params.explicitId);
    requestRef.current = identity; activeNativeRequestRef.current = identity; workerRef.current?.abortInFlight();
    if (previousId !== undefined && previousId !== identity) void runtime.ocrCancel(previousId);
    setState({ ...initialState, image: params.targetImage, busy: true });
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await subscribeOcrStream(runtime, { identity, requestRef, edit, failed: (cause) => {
        if (identity === requestRef.current) { stop(); setState((current) => applyErrorState(current, cause)); }
      } });
      if (identity === requestRef.current) await executeForRequest(identity, params);
    } catch (cause: unknown) {
      if (identity === requestRef.current) setState((current) => applyErrorState(current, cause));
    } finally { if (activeNativeRequestRef.current === identity) activeNativeRequestRef.current = undefined; unlisten?.(); }
  }

  return { state, setState, overrides, requestRef, workerRef, stop, reset, runRecognize };
}

export function useOcrInput(runtime: RuntimeAdapter, { selection, visible, edit }: UseOcrOptions) {
  const overrides = useOcrOverrides();
  const { preferences, availableEngines, onnxStatus, capabilityError, resolvePrefs } = useOcrCapabilities(runtime, visible, overrides.clear);
  const runner = useOcrRunner(runtime, { edit, overrides, resolvePrefs });
  const wasVisibleRef = useRef(visible);
  function cancel() { runner.stop(); void runtime.ocrClearCache(); runner.reset(); }

  useEffect(() => { const left = wasVisibleRef.current && !visible; wasVisibleRef.current = visible; if (left) cancel(); }, [visible]);
  useEffect(() => {
    runner.stop();
    if (!selection) return;
    if (selection.kind === 'image') {
      runner.setState({ ...initialState, image: selection.image });
      if (selection.recognize) {
        void runner.runRecognize({ targetImage: selection.image, explicitId: selection.request, refreshPrefs: true });
      }
      return;
    }
    if (selection.kind === 'captured' || selection.kind === 'cancelled') void runtime.ocrClearCache();
    runner.reset();
  }, [selection]);
  useEffect(() => () => { runner.requestRef.current++; runner.workerRef.current?.terminate(); }, []);

  function screen() {
    cancel();
    void runtime.captureScreen().catch((cause: unknown) => {
      runner.setState((current) => ({ ...current, error: { code: 'invalid_response', message: errorMessage(cause) } }));
    });
  }

  function switchEngine(engineId: OcrEngineId, options?: SwitchEngineOptions) {
    const { nextPreset, nextOnnx } = runner.overrides.select(engineId, options);
    if (runner.state.image) {
      void runner.runRecognize({ targetImage: runner.state.image, engineOverride: engineId, presetOverride: nextPreset ?? null, onnxPackOverride: nextOnnx ?? null });
    }
  }

  function openScreenRecordingSettings() {
    void runtime.ocrOpenScreenRecordingSettings().catch((cause: unknown) => {
      runner.setState((current) => ({ ...current, error: { code: 'permission_denied', message: errorMessage(cause) } }));
    });
  }

  return {
    ...runner.state, preferences, availableEngines, onnxStatus, capabilityError,
    overrideEngine: runner.overrides.engine, overridePreset: runner.overrides.preset, overrideOnnxPack: runner.overrides.onnxPack,
    selectedEngine: runner.overrides.engine ?? preferences?.active_engine ?? 'web_worker',
    recognize: (engineOverride?: OcrEngineId, presetOverride?: AiVisionOcrPreset) => {
      if (runner.state.image) void runner.runRecognize({ targetImage: runner.state.image, engineOverride, presetOverride });
    },
    switchEngine, screen, stop: runner.stop, cancel, openScreenRecordingSettings,
  };
}
