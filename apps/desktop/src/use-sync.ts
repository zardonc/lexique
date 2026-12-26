import { useEffect, useRef, useState } from 'react';
import type { RuntimeAdapter } from './platform/runtime';
import type { SyncAction, SyncResponse, SyncView } from './platform/sync';
import { errorMessage } from './platform/vocabulary';
import { clearPendingReviews, releasePendingReviews, resolvePendingReviews } from './pending-review-requests';

export function useSync(runtime: RuntimeAdapter, onReplaced: () => void) {
  const [view, setView] = useState<SyncView | null>(), [error, setError] = useState(''), [busy, setBusy] = useState(false), [version, setVersion] = useState(0);
  const [subscription, setSubscription] = useState(0);
  const last = useRef<string | null>(null), running = useRef(false), initialized = useRef(false);
  function accept(value: SyncView | null) {
    if (initialized.current && value?.last_sync_at && last.current !== value.last_sync_at) setVersion((old) => old + 1);
    initialized.current = true;
    last.current = value?.last_sync_at ?? null; setView(value);
  }
  useEffect(() => {
    let disposed = false, received = false, unlisten: (() => void) | undefined;
    const failed = (cause: unknown) => { if (!disposed) setError(errorMessage(cause)); };
    void runtime.onSyncStatus((value) => { if (!disposed) { received = true; accept(value); setError(''); } }, failed).then(async (cleanup) => {
      if (disposed) { cleanup(); return; }
      unlisten = cleanup;
      const value = await runtime.syncStatus();
      if (!disposed && !received) { accept(value); setError(''); }
    }).catch(failed);
    return () => { disposed = true; unlisten?.(); };
  }, [runtime, subscription]);
  async function reload() {
    try { accept(await runtime.syncStatus()); setError(''); } catch (cause) { setError(errorMessage(cause)); }
  }
  async function received(response: SyncResponse, replacing: boolean) {
    if (response.kind === 'status') {
      accept(response.data);
      if (replacing && response.data.state === 'synced') { clearPendingReviews(); onReplaced(); }
    }
    if (response.kind === 'resolution') { setVersion((old) => old + 1); await reload(); }
  }
  async function run(action: SyncAction) {
    if (running.current) return null;
    running.current = true; setBusy(true); setError('');
    const replacing = action.action === 'connect' && action.choice === 'replace_local';
    try {
      if (replacing) await resolvePendingReviews(runtime, true);
      const response = await runtime.syncAction(action);
      await received(response, replacing);
      if (action.action === 'connect' || action.action === 'repair') setVersion((old) => old + 1);
      return response;
    } catch (cause) {
      if (action.action === 'disconnect') await reload();
      setError(errorMessage(cause)); return null;
    }
    finally { if (replacing) releasePendingReviews(); running.current = false; setBusy(false); }
  }
  return { view, error, busy, version, run, reload, retry: () => { setError(''); setSubscription((value) => value + 1); } };
}
export type SyncController = ReturnType<typeof useSync>;
