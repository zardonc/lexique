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
    readonly prefs?: OcrPreferences | null;
    readonly fallbackFrom?: OcrFallbackInfo;
    readonly onProgress: (p: number) => void;
  },
): Promise<CompletedOcr> {
  const ww = params.prefs?.web_worker;
  const psm = resolveWebWorkerPsm(ww?.psm_mode ?? 'auto', params.image.width, params.image.height);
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
  const fallbackFrom = response?.fallback_from ?? undefined;
  return runWebWorker(worker, { requestId: params.requestId, image, prefs: params.prefs, fallbackFrom, onProgress: params.onProgress });
}

function useOcrCapabilities(runtime: RuntimeAdapter, visible: boolean) {
  const [preferences, setPreferences] = useState<OcrPreferences | null | undefined>(undefined);
  const [availableEngines, setAvailableEngines] = useState<readonly OcrEngineInfo[] | null | undefined>(undefined);
  const [onnxStatus, setOnnxStatus] = useState<OcrOnnxStatus | null | undefined>(undefined);
  const prefsRef = useRef<OcrPreferences | null | undefined>(undefined);

  useEffect(() => {
    if (!visible) return;
    let active = true;
    void Promise.all([
      runtime.ocrSettings(),
      runtime.ocrAvailableEngines(),
      runtime.ocrOnnxStatus().catch(() => null),
    ]).then(([prefs, engines, onnx]) => {
      if (!active) return;
      prefsRef.current = prefs;
      setPreferences(prefs);
      setAvailableEngines(engines);
      setOnnxStatus(onnx);
    }).catch(() => {});
    return () => { active = false; };
  }, [runtime, visible]);

  async function resolvePrefs(): Promise<OcrPreferences | null> {
    if (prefsRef.current !== undefined) return prefsRef.current;
    const loaded = await runtime.ocrSettings();
    prefsRef.current = loaded;
    return loaded;
  }

  return { preferences, availableEngines, onnxStatus, resolvePrefs };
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
  options: { readonly identity: number; readonly requestRef: { readonly current: number }; readonly edit: (value: string) => void },
) {
  let streamed = '';
  return runtime.listenOcrStream((event) => {
    if (options.identity !== options.requestRef.current || event.request_id !== options.identity) return;
    streamed = appendStreamed(streamed, event.delta);
    if (streamed) options.edit(streamed);
  });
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

function useOcrRunner(runtime: RuntimeAdapter, edit: (value: string) => void, resolvePrefs: () => Promise<OcrPreferences | null>) {
  const [state, setState] = useState<OcrState>(initialState);
  const overrides = useOcrOverrides();
  const requestRef = useRef(0), workerRef = useRef<ResidentOcrWorker | undefined>(undefined);

  function stop() {
    requestRef.current++; workerRef.current?.abortInFlight(); void runtime.ocrCancel();
    setState((current) => ({ ...current, busy: false }));
  }

  function reset() { overrides.clear(); setState(initialState); }

  async function executeForRequest(identity: number, params: RecognizeRunParams) {
    const prefs = await resolvePrefs();
    if (identity !== requestRef.current) return;
    const requestedEngine = params.engineOverride ?? overrides.engine;
    const requestedPreset = resolveOverride(params.presetOverride, overrides.preset);
    const requestedOnnxPack = resolveOverride(params.onnxPackOverride, overrides.onnxPack);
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
    const identity = nextRequestId(requestRef.current, params.explicitId);
    requestRef.current = identity; workerRef.current?.abortInFlight(); void runtime.ocrCancel();
    setState({ ...initialState, image: params.targetImage, busy: true });
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await subscribeOcrStream(runtime, { identity, requestRef, edit });
      if (identity === requestRef.current) await executeForRequest(identity, params);
    } catch (cause: unknown) {
      if (identity === requestRef.current) setState((current) => applyErrorState(current, cause));
    } finally { unlisten?.(); }
  }

  return { state, setState, overrides, requestRef, workerRef, stop, reset, runRecognize };
}

export function useOcrInput(runtime: RuntimeAdapter, { selection, visible, edit }: UseOcrOptions) {
  const { preferences, availableEngines, onnxStatus, resolvePrefs } = useOcrCapabilities(runtime, visible);
  const runner = useOcrRunner(runtime, edit, resolvePrefs);
  const wasVisibleRef = useRef(visible);
  function cancel() { runner.stop(); void runtime.ocrClearCache(); runner.reset(); }

  useEffect(() => { const left = wasVisibleRef.current && !visible; wasVisibleRef.current = visible; if (left) cancel(); }, [visible]);
  useEffect(() => {
    runner.stop();
    if (!selection) return;
    if (selection.kind === 'image') {
      runner.overrides.clear();
      runner.setState({ ...initialState, image: selection.image });
      if (selection.recognize) void runner.runRecognize({ targetImage: selection.image, explicitId: selection.request });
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
    ...runner.state, preferences, availableEngines, onnxStatus,
    overrideEngine: runner.overrides.engine, overridePreset: runner.overrides.preset, overrideOnnxPack: runner.overrides.onnxPack,
    selectedEngine: runner.overrides.engine ?? preferences?.active_engine ?? 'web_worker',
    recognize: (engineOverride?: OcrEngineId, presetOverride?: AiVisionOcrPreset) => {
      if (runner.state.image) void runner.runRecognize({ targetImage: runner.state.image, engineOverride, presetOverride });
    },
    switchEngine, screen, stop: runner.stop, cancel, openScreenRecordingSettings,
  };
}
