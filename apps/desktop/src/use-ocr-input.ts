import { useEffect, useRef, useState } from 'react';
import type { OcrEngineId, OcrEngineInfo, OcrError, OcrFallbackInfo, OcrPreferences } from './platform/ocr';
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

async function executeRecognition(
  runtime: RuntimeAdapter,
  worker: ResidentOcrWorker,
  params: {
    readonly requestId: number;
    readonly image: OcrImage;
    readonly requestedEngine?: OcrEngineId;
    readonly prefs: OcrPreferences | null;
    readonly onProgress: (p: number) => void;
  },
): Promise<CompletedOcr> {
  const effectiveEngine = effectiveEngineOf(params.requestedEngine, params.prefs);
  if (effectiveEngine !== 'web_worker') worker.scheduleSwitchUnload(30_000);
  const response = await runtime.ocrRecognize({ request_id: params.requestId, engine_id: params.requestedEngine ?? null });
  if (response?.kind === 'result') return fromNativeResult(response);
  if (!response && effectiveEngine !== 'web_worker') throw { code: 'unconfigured', message: 'Desktop runtime required' };
  return runWebWorker(worker, {
    requestId: params.requestId,
    image: response ? response.image : params.image,
    prefs: params.prefs,
    fallbackFrom: response?.fallback_from ?? undefined,
    onProgress: params.onProgress,
  });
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

function useOcrRunner(runtime: RuntimeAdapter, edit: (value: string) => void, resolvePrefs: () => Promise<OcrPreferences | null>) {
  const [state, setState] = useState<OcrState>(initialState);
  const [overrideEngine, setOverrideEngine] = useState<OcrEngineId | undefined>(undefined);
  const requestRef = useRef(0), workerRef = useRef<ResidentOcrWorker | undefined>(undefined);

  function stop() {
    requestRef.current++; workerRef.current?.abortInFlight(); void runtime.ocrCancel();
    setState((current) => ({ ...current, busy: false }));
  }

  function reset() { setOverrideEngine(undefined); setState(initialState); }

  async function runRecognize(targetImage: OcrImage, engineOverride?: OcrEngineId, explicitId?: number) {
    const identity = explicitId ? Math.max(requestRef.current + 1, explicitId) : requestRef.current + 1;
    requestRef.current = identity; workerRef.current?.abortInFlight(); void runtime.ocrCancel();
    setState({ ...initialState, image: targetImage, busy: true });
    try {
      const prefs = await resolvePrefs();
      if (identity !== requestRef.current) return;
      const worker = workerRef.current ?? (workerRef.current = new ResidentOcrWorker());
      const done = await executeRecognition(runtime, worker, {
        requestId: identity, image: targetImage, requestedEngine: engineOverride ?? overrideEngine, prefs,
        onProgress: (progress) => { if (identity === requestRef.current) setState((current) => ({ ...current, progress })); },
      });
      if (identity !== requestRef.current) return;
      setState((current) => ({
        ...current, busy: false, lastEngine: done.engine, elapsedMs: done.elapsedMs,
        confidence: done.confidence, fallbackFrom: done.fallbackFrom, empty: !done.text.trim(),
      }));
      if (done.text.trim()) edit(done.text);
    } catch (cause: unknown) {
      if (identity !== requestRef.current) return;
      const parsed = parseOcrError(cause);
      setState((current) => ({ ...current, busy: false, error: parsed.code === 'cancelled' ? undefined : parsed }));
    }
  }

  return { state, setState, overrideEngine, setOverrideEngine, requestRef, workerRef, stop, reset, runRecognize };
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
      runner.setOverrideEngine(undefined); runner.setState({ ...initialState, image: selection.image });
      if (selection.recognize) void runner.runRecognize(selection.image, undefined, selection.request);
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
    ...runner.state, preferences, availableEngines, overrideEngine: runner.overrideEngine,
    selectedEngine: runner.overrideEngine ?? preferences?.active_engine ?? 'web_worker',
    recognize: (engineOverride?: OcrEngineId) => { if (runner.state.image) void runner.runRecognize(runner.state.image, engineOverride); },
    switchEngine: (engineId: OcrEngineId) => { runner.setOverrideEngine(engineId); if (runner.state.image) void runner.runRecognize(runner.state.image, engineId); },
    screen, stop: runner.stop, cancel, openScreenRecordingSettings,
  };
}
