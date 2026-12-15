import { createWorker, OEM, PSM } from 'tesseract.js';
import type { WebWorkerLanguage } from './platform/ocr';

type RecognizeMessage = {
  readonly kind: 'recognize';
  readonly requestId: number;
  readonly image: string;
  readonly base: string;
  readonly languages: WebWorkerLanguage;
  readonly psm: '6' | '7';
};

type WorkerMessage = RecognizeMessage | { readonly kind: 'terminate' };

let engine: Awaited<ReturnType<typeof createWorker>> | undefined;
let loadedLanguages = '';
let loadedBase = '';
let workerUrl: string | undefined;
let activeRequestId = 0;

function failed(requestId: number, cause: unknown) {
  self.postMessage({
    kind: 'failed',
    requestId,
    message: String(cause ?? 'Local OCR failed; check the offline resources').slice(0, 2000),
  });
}

async function disposeEngine() {
  const current = engine;
  engine = undefined;
  loadedLanguages = '';
  if (current) await current.terminate();
}

async function disposeAll() {
  await disposeEngine();
  loadedBase = '';
  if (workerUrl) { URL.revokeObjectURL(workerUrl); workerUrl = undefined; }
}

async function ensureWorkerUrl(base: string): Promise<string> {
  if (workerUrl && loadedBase === base) return workerUrl;
  if (workerUrl) URL.revokeObjectURL(workerUrl);
  const script = await fetch(`${base}worker.min.js`);
  if (!script.ok) throw new Error(`Local OCR worker could not load: ${script.status}`);
  // shortcut: WebView2 cannot load nested custom-protocol workers; remove after Tauri #15755 is fixed.
  workerUrl = URL.createObjectURL(await script.blob());
  loadedBase = base;
  return workerUrl;
}

async function ensureEngine(base: string, languages: WebWorkerLanguage) {
  if (engine && loadedLanguages === languages && loadedBase === base) return engine;
  await disposeEngine();
  const url = await ensureWorkerUrl(base);
  const created = await createWorker(languages, OEM.LSTM_ONLY, {
    workerPath: url,
    corePath: base.slice(0, -1),
    langPath: base.slice(0, -1),
    gzip: false,
    workerBlobURL: false,
    cacheMethod: 'none',
    logger: ({ progress }) => self.postMessage({ kind: 'progress', requestId: activeRequestId, progress }),
    errorHandler: (cause) => failed(activeRequestId, cause),
  });
  engine = created;
  loadedLanguages = languages;
  return created;
}

async function handleRecognize(message: RecognizeMessage) {
  activeRequestId = message.requestId;
  const started = performance.now();
  try {
    const active = await ensureEngine(message.base, message.languages);
    await active.setParameters({ tessedit_pageseg_mode: message.psm === '7' ? PSM.SINGLE_LINE : PSM.SINGLE_BLOCK });
    const { data } = await active.recognize(message.image);
    self.postMessage({
      kind: 'complete',
      requestId: message.requestId,
      text: data.text,
      confidence: data.confidence,
      elapsedMs: Math.round(performance.now() - started),
    });
  } catch (cause) {
    await disposeEngine();
    failed(message.requestId, cause);
  }
}

self.onmessage = (event: MessageEvent<WorkerMessage>) => {
  if (event.data.kind === 'terminate') { void disposeAll(); return; }
  void handleRecognize(event.data);
};
