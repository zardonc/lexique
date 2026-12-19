import { z } from 'zod';
import type { OcrError, OcrErrorCode, WebWorkerLanguage } from './platform/ocr';
import { selectionText } from './platform/selection';

const workerResponseSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('progress'), requestId: z.number().int().positive(), progress: z.number().min(0).max(1) }),
  z.object({ kind: z.literal('complete'), requestId: z.number().int().positive(), text: selectionText,
    confidence: z.number().min(0).max(100), elapsedMs: z.number().nonnegative() }),
  z.object({ kind: z.literal('failed'), requestId: z.number().int().positive(), message: z.string().max(2000) }),
]);

export interface WorkerRecognizeParams {
  readonly requestId: number;
  readonly image: string;
  readonly languages: WebWorkerLanguage;
  readonly psm: '6' | '7';
  readonly idleTimeoutMinutes: number;
  readonly onProgress: (progress: number) => void;
}

export interface WorkerRecognizeResult {
  readonly text: string;
  readonly confidence: number;
  readonly elapsedMs: number;
}

export class ResidentOcrWorker {
  private worker: Worker | undefined;
  private busyRequestId: number | undefined;
  private idleTimer: number | undefined;
  private switchTimer: number | undefined;
  private requestTimer: number | undefined;
  private rejectPending: ((reason: OcrError) => void) | undefined;

  private clearTimers() {
    window.clearTimeout(this.idleTimer); this.idleTimer = undefined;
    window.clearTimeout(this.switchTimer); this.switchTimer = undefined;
    window.clearTimeout(this.requestTimer); this.requestTimer = undefined;
  }

  terminate() {
    this.clearTimers();
    this.busyRequestId = undefined;
    this.rejectPending = undefined;
    this.worker?.terminate();
    this.worker = undefined;
  }

  abortInFlight() {
    if (this.busyRequestId === undefined) return;
    const reject = this.rejectPending;
    this.terminate();
    reject?.({ code: 'cancelled', message: 'OCR request cancelled' });
  }

  scheduleSwitchUnload(delayMs = 30_000) {
    if (!this.worker) return;
    window.clearTimeout(this.switchTimer);
    this.switchTimer = window.setTimeout(() => {
      if (this.busyRequestId === undefined) this.terminate();
    }, delayMs);
  }

  private scheduleIdleUnload(minutes: number) {
    window.clearTimeout(this.idleTimer);
    this.idleTimer = window.setTimeout(() => {
      if (this.busyRequestId === undefined) this.terminate();
    }, Math.max(1, minutes) * 60_000);
  }

  private ensureWorker(): Worker {
    if (!this.worker) {
      this.worker = new Worker(new URL('./ocr.worker.ts', import.meta.url), { type: 'module' });
    }
    return this.worker;
  }

  recognize(params: WorkerRecognizeParams): Promise<WorkerRecognizeResult> {
    this.abortInFlight();
    window.clearTimeout(this.idleTimer);
    window.clearTimeout(this.switchTimer);
    const worker = this.ensureWorker();
    this.busyRequestId = params.requestId;
    return new Promise((resolve, reject) => {
      this.rejectPending = reject;
      const finish = () => {
        window.clearTimeout(this.requestTimer); this.requestTimer = undefined;
        this.busyRequestId = undefined; this.rejectPending = undefined;
      };
      const fail = (message: string, kill: boolean, code: OcrErrorCode = 'invalid_response') => {
        finish();
        if (kill) this.terminate();
        else this.scheduleIdleUnload(params.idleTimeoutMinutes);
        reject({ code, message });
      };
      worker.onerror = (event) => { event.preventDefault(); fail(event.message || 'Worker crashed', true); };
      worker.onmessage = (event: MessageEvent<unknown>) => {
        const parsed = workerResponseSchema.safeParse(event.data);
        if (!parsed.success) { fail('Invalid OCR response', true); return; }
        const data = parsed.data;
        if (data.requestId !== params.requestId) return;
        if (data.kind === 'progress') { params.onProgress(data.progress); return; }
        if (data.kind === 'failed') { fail(data.message, false); return; }
        finish();
        this.scheduleIdleUnload(params.idleTimeoutMinutes);
        resolve({ text: data.text, confidence: data.confidence, elapsedMs: data.elapsedMs });
      };
      this.requestTimer = window.setTimeout(() => fail('OCR timed out after 30 seconds', true, 'timeout'), 30_000);
      worker.postMessage({
        kind: 'recognize', requestId: params.requestId, image: params.image,
        base: new URL('ocr/', document.baseURI).href, languages: params.languages, psm: params.psm,
      });
    });
  }
}
