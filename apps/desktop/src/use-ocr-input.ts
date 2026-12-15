import { useEffect, useRef, useState } from 'react';
import type { AiVisionOcrPreset, OcrEngineId, OcrEngineInfo, OcrError, OcrFallbackInfo, OcrPreferences } from './platform/ocr';
import { parseOcrError, postprocessWebWorkerText, resolveWebWorkerPsm } from './platform/ocr';
import type { RuntimeAdapter } from './platform/runtime';
import type { OcrImage, SelectionEvent } from './platform/selection';
import { errorMessage } from './platform/vocabulary';
import { ResidentOcrWorker } from './ocr-worker-client';

interface OcrState {
  readonly image?: OcrImage;
  readonly busy: boolean;
  readonly progress: number;
  readonly confidence?: number;
  readonly elapsedMs?: number;
  readonly lastEngine?: OcrEngineId;
  readonly lastPreset?: AiVisionOcrPreset;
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
  requestId: number,
  effectiveEngine: OcrEngineId,
  params: { readonly requestedEngine?: OcrEngineId; readonly requestedPreset?: AiVisionOcrPreset },
) {
  return {
    request_id: requestId,
    engine_id: params.requestedEngine ?? null,
    ai_vision_preset: effectiveEngine === 'ai_vision' ? (params.requestedPreset ?? null) : null,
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
    readonly prefs: OcrPreferences | null;
    readonly onProgress: (p: number) => void;
  },
): Promise<CompletedOcr> {
  const effectiveEngine = effectiveEngineOf(params.requestedEngine, params.prefs);
  if (effectiveEngine !== 'web_worker') worker.scheduleSwitchUnload(30_000);
  const response = await runtime.ocrRecognize(buildRecognizeRequest(params.requestId, effectiveEngine, params));
  if (response?.kind === 'result') return fromNativeResult(response);
  if (!response && effectiveEngine !== 'web_worker') throw { code: 'unconfigured', message: 'Desktop runtime required' };
  const image = response ? response.image : params.image;
  const fallbackFrom = response?.fallback_from ?? undefined;
  return runWebWorker(worker, { requestId: params.requestId, image, prefs: params.prefs, fallbackFrom, onProgress: params.onProgress });
}

function useOcrCapabilities(runtime: RuntimeAdapter, visible: boolean) {
  const [preferences, setPreferences] = useState<OcrPreferences | null | undefined>(undefined);
  const [availableEngines, setAvailableEngines] = useState<readonly OcrEngineInfo[] | null | undefined>(undefined);
  const prefsRef = useRef<OcrPreferences | null | undefined>(undefined);

  useEffect(() => {
    if (!visible) return;
    let active = true;
    void Promise.all([runtime.ocrSettings(), runtime.ocrAvailableEngines()]).then(([prefs, engines]) => {
      if (!active) return;
      prefsRef.current = prefs;
      setPreferences(prefs);
      setAvailableEngines(engines);
    }).catch(() => {});
    return () => { active = false; };
  }, [runtime, visible]);

  async function resolvePrefs(): Promise<OcrPreferences | null> {
    if (prefsRef.current !== undefined) return prefsRef.current;
    const loaded = await runtime.ocrSettings();
    prefsRef.current = loaded;
    return loaded;
  }

  return { preferences, availableEngines, resolvePrefs };
}

function appendStreamed(current: string, delta: string): string {
  return Array.from(current + delta).slice(0, 5_000).join('');
}

function nextRequestId(current: number, explicitId?: number): number {
  return explicitId ? Math.max(current + 1, explicitId) : current + 1;
}

function resolvePresetOverride(
  presetOverride: AiVisionOcrPreset | null | undefined,
  current: AiVisionOcrPreset | undefined,
): AiVisionOcrPreset | undefined {
  return presetOverride === null ? undefined : (presetOverride ?? current);
}

function resolveLastPreset(
  engine: OcrEngineId,
  requestedPreset: AiVisionOcrPreset | undefined,
  prefs: OcrPreferences | null,
): AiVisionOcrPreset | undefined {
  return engine === 'ai_vision' ? (requestedPreset ?? prefs?.ai_vision.preset) : undefined;
}

function applyErrorState(current: OcrState, cause: unknown): OcrState {
  const parsed = parseOcrError(cause);
  return { ...current, busy: false, error: parsed.code === 'cancelled' ? undefined : parsed };
}

function applyCompletedState(
  current: OcrState,
  done: CompletedOcr,
  lastPreset: AiVisionOcrPreset | undefined,
): OcrState {
  return {
    ...current, busy: false, lastEngine: done.engine, lastPreset, elapsedMs: done.elapsedMs,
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

function useOcrRunner(runtime: RuntimeAdapter, edit: (value: string) => void, resolvePrefs: () => Promise<OcrPreferences | null>) {
  const [state, setState] = useState<OcrState>(initialState);
  const [overrideEngine, setOverrideEngine] = useState<OcrEngineId | undefined>(undefined);
  const [overridePreset, setOverridePreset] = useState<AiVisionOcrPreset | undefined>(undefined);
  const requestRef = useRef(0), workerRef = useRef<ResidentOcrWorker | undefined>(undefined);

  function stop() {
    requestRef.current++; workerRef.current?.abortInFlight(); void runtime.ocrCancel();
    setState((current) => ({ ...current, busy: false }));
  }

  function reset() { setOverrideEngine(undefined); setOverridePreset(undefined); setState(initialState); }

  async function executeForRequest(identity: number, params: RecognizeRunParams) {
    const prefs = await resolvePrefs();
    if (identity !== requestRef.current) return;
    const requestedEngine = params.engineOverride ?? overrideEngine;
    const requestedPreset = resolvePresetOverride(params.presetOverride, overridePreset);
    const worker = workerRef.current ?? (workerRef.current = new ResidentOcrWorker());
    const done = await executeRecognition(runtime, worker, {
      requestId: identity, image: params.targetImage, requestedEngine, requestedPreset, prefs,
      onProgress: (progress) => { if (identity === requestRef.current) setState((current) => ({ ...current, progress })); },
    });
    if (identity !== requestRef.current) return;
    setState((current) => applyCompletedState(current, done, resolveLastPreset(done.engine, requestedPreset, prefs)));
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
    } finally {
      unlisten?.();
    }
  }

  return { state, setState, overrideEngine, setOverrideEngine, overridePreset, setOverridePreset, requestRef, workerRef, stop, reset, runRecognize };
}

export function useOcrInput(runtime: RuntimeAdapter, { selection, visible, edit }: UseOcrOptions) {
  const { preferences, availableEngines, resolvePrefs } = useOcrCapabilities(runtime, visible);
  const runner = useOcrRunner(runtime, edit, resolvePrefs);
  const wasVisibleRef = useRef(visible);
  function cancel() { runner.stop(); void runtime.ocrClearCache(); runner.reset(); }

  useEffect(() => { const left = wasVisibleRef.current && !visible; wasVisibleRef.current = visible; if (left) cancel(); }, [visible]);
  useEffect(() => {
    runner.stop();
    if (!selection) return;
    if (selection.kind === 'image') {
      runner.setOverrideEngine(undefined); runner.setOverridePreset(undefined);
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

  function openScreenRecordingSettings() {
    void runtime.ocrOpenScreenRecordingSettings().catch((cause: unknown) => {
      runner.setState((current) => ({ ...current, error: { code: 'permission_denied', message: errorMessage(cause) } }));
    });
  }

  return {
    ...runner.state, preferences, availableEngines, overrideEngine: runner.overrideEngine, overridePreset: runner.overridePreset,
    selectedEngine: runner.overrideEngine ?? preferences?.active_engine ?? 'web_worker',
    recognize: (engineOverride?: OcrEngineId, presetOverride?: AiVisionOcrPreset) => {
      if (runner.state.image) void runner.runRecognize({ targetImage: runner.state.image, engineOverride, presetOverride });
    },
    switchEngine: (engineId: OcrEngineId, preset?: AiVisionOcrPreset) => {
      runner.setOverrideEngine(engineId);
      runner.setOverridePreset(engineId === 'ai_vision' ? preset : undefined);
      if (runner.state.image) {
        void runner.runRecognize({
          targetImage: runner.state.image,
          engineOverride: engineId,
          presetOverride: engineId === 'ai_vision' ? (preset ?? null) : null,
        });
      }
    },
    screen, stop: runner.stop, cancel, openScreenRecordingSettings,
  };
}
