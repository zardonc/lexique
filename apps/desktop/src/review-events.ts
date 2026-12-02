import type { RuntimeAdapter } from './platform/runtime';

export function subscribeReviewEvents(runtime: RuntimeAdapter, callbacks: {
  readonly changed: () => void; readonly resumed: () => void; readonly failed: (cause: unknown) => void;
}) {
  let active = true;
  let unlisten: (() => void) | undefined;
  let stopSync: (() => void) | undefined;
  const changed = () => { if (active) callbacks.changed(); };
  const resumed = () => { if (active) callbacks.resumed(); };
  const failed = (cause: unknown) => { if (active) callbacks.failed(cause); };
  void runtime.onReviewChanged(changed).then((stop) => { if (active) unlisten = stop; else stop(); })
    .catch((cause: unknown) => { if (active) callbacks.failed(cause); });
  void runtime.onSyncStatus(changed, failed).then((stop) => { if (active) stopSync = stop; else stop(); }).catch(failed);
  window.addEventListener('focus', resumed); window.addEventListener('pageshow', resumed);
  document.addEventListener('visibilitychange', resumed);
  return () => {
    active = false; unlisten?.(); stopSync?.();
    window.removeEventListener('focus', resumed); window.removeEventListener('pageshow', resumed);
    document.removeEventListener('visibilitychange', resumed);
  };
}
