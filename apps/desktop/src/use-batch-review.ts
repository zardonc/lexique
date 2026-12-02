import { useEffect, useRef, useState } from 'react';
import type { BatchRequest, BatchStatus, RuntimeAdapter } from './platform/runtime';
import type { VocabularyRecord } from './platform/vocabulary';
import { errorMessage } from './platform/vocabulary';
import { QueueRefresh } from './queue-refresh';
import { subscribeReviewEvents } from './review-events';
import { pendingBatchKey, pendingReviewRevision, readPendingBatch, removePendingReview } from './pending-review-requests';

function useBatchSubscription({ runtime, setPending, setError, setStatus }: {
  readonly runtime: RuntimeAdapter; readonly setPending: (value: BatchRequest | null) => void;
  readonly setError: (value: string) => void; readonly setStatus: (value: BatchStatus | null) => void;
}) {
  useEffect(() => {
    let active = true;
    try { setPending(readPendingBatch()); } catch (cause) { setError(errorMessage(cause)); }
    const controller = new QueueRefresh({ visible: () => document.visibilityState !== 'hidden',
      failed: (cause) => { if (active) setError(errorMessage(cause)); },
      read: async () => { const value = await runtime.reviewBatchStatus(); if (active) setStatus(value); } });
    const resume = () => { if (document.visibilityState === 'hidden') controller.suspend(); else controller.invalidate(); };
    const stop = subscribeReviewEvents(runtime, { changed: () => controller.invalidate(), resumed: resume,
      failed: (cause) => setError(errorMessage(cause)) });
    controller.invalidate(true);
    return () => { active = false; controller.stop(); stop(); };
  }, [runtime, setPending, setError, setStatus]);
}

export function useBatchReview(runtime: RuntimeAdapter) {
  const [status, setStatus] = useState<BatchStatus | null>(null);
  const [pending, setPending] = useState<BatchRequest | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState('');
  const submitting = useRef(false);
  useBatchSubscription({ runtime, setPending, setError, setStatus });
  async function submit(request: BatchRequest) {
    if (submitting.current) return;
    const revision = pendingReviewRevision();
    submitting.current = true; setWorking(true); setError('');
    try {
      localStorage.setItem(pendingBatchKey, JSON.stringify(request)); setPending(request);
      const value = await runtime.addReviewBatch(request);
      if (!value) throw new Error('Native review storage unavailable');
      if (!removePendingReview(pendingBatchKey, revision)) return;
      setStatus(value); setPending(null);
    } catch (cause) { setError(errorMessage(cause)); }
    finally { submitting.current = false; setWorking(false); }
  }
  async function run(records: readonly VocabularyRecord[], action: 'add' | 'pause' | 'resume') {
    if (!records.length || submitting.current || pending) return;
    if (action === 'add') { await submit({ operation: crypto.randomUUID(), vocabulary_ids: records.map((record) => record.id) }); return; }
    submitting.current = true; setWorking(true); setError(''); setResult('');
    try {
      for (const record of records) {
        if (await runtime.reviewPause(record.id, action === 'pause') === null) throw new Error('Native review storage unavailable');
      }
      setResult(String(records.length));
    } catch (cause) { setError(errorMessage(cause)); }
    finally { submitting.current = false; setWorking(false); }
  }
  async function cancel() {
    if (!status) return;
    const revision = pendingReviewRevision();
    try { await runtime.cancelReviewBatch(status.operation); if (revision !== pendingReviewRevision()) return; setStatus(await runtime.reviewBatchStatus(status.operation)); }
    catch (cause) { setError(errorMessage(cause)); }
  }
  async function retryAudio(id: number) {
    const revision = pendingReviewRevision();
    try { await runtime.generateSpeech(id, true); if (revision !== pendingReviewRevision()) return; setStatus(await runtime.reviewBatchStatus()); }
    catch (cause) { setError(errorMessage(cause)); }
  }
  function confirmPending(value: BatchStatus | null) { setPending(readPendingBatch()); setError(''); if (value) setStatus(value); }
  return { status, pending, working, error, result, run, cancel, retryAudio, confirmPending,
    reset: () => { setPending(readPendingBatch()); setStatus(null); setError(''); setResult(''); }, retry: () => pending && submit(pending) };
}

export type BatchReview = ReturnType<typeof useBatchReview>;
