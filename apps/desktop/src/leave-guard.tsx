import { useEffect, useRef, useState } from 'react';
import type { RuntimeAdapter } from './platform/runtime';
import { errorMessage } from './platform/vocabulary';
import type { NotebookText } from './notebook-content';
import { Dialog, DialogContent, DialogTitle } from './components/ui/dialog';
import { Button } from './components/ui/button';
import { useToast } from './components/ui/toast';

export interface LeaveNotebook {
  readonly busy: boolean;
  readonly dirty: boolean;
  readonly error: string;
  readonly save: () => Promise<boolean>;
  readonly clear: () => void;
  readonly excerptPending?: boolean;
  readonly meaningRequired?: boolean;
  readonly audioError?: string;
  readonly conflict?: unknown;
  readonly existing?: unknown;
}

export function useLeaveGuard(runtime: RuntimeAdapter, notebook: LeaveNotebook, batchBusy: boolean) {
  const [pending, setPending] = useState<(() => void) | null>(null);
  const [error, setError] = useState('');
  const deferred = useRef<(() => void) | null>(null);
  function request(action: () => void) {
    if (notebook.busy || batchBusy) { deferred.current = action; return; }
    if (notebook.dirty) setPending(() => action);
    else action();
  }
  useEffect(() => {
    if (notebook.busy || batchBusy || !deferred.current) return;
    const action = deferred.current; deferred.current = null; request(action);
  }, [notebook.busy, batchBusy]);
  const latest = useRef({ request, notebook });
  useEffect(() => { latest.current = { request, notebook }; });
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const close = () => { void runtime.finishClose().catch((cause: unknown) => setError(errorMessage(cause))); };
    void runtime.onCloseRequested(() => latest.current.request(close)).then((cleanup) => {
      if (disposed) cleanup(); else unlisten = cleanup;
    }).catch((cause: unknown) => setError(errorMessage(cause)));
    function beforeUnload(event: BeforeUnloadEvent) {
      if (latest.current.notebook.dirty) { event.preventDefault(); event.returnValue = ''; }
    }
    window.addEventListener('beforeunload', beforeUnload);
    return () => { disposed = true; unlisten?.(); window.removeEventListener('beforeunload', beforeUnload); };
  }, [runtime]);
  function leave() { setPending(null); notebook.clear(); pending?.(); }
  async function saveLeave() { const saved = await notebook.save(); if (saved) leave(); return saved; }
  return { request, pending: pending !== null, error, leave, saveLeave, stay: () => setPending(null) };
}

export function LeaveDialog({ guard, notebook, text }: {
  readonly guard: ReturnType<typeof useLeaveGuard>; readonly notebook: LeaveNotebook; readonly text: NotebookText;
}) {
  const stay = useRef<HTMLButtonElement>(null);
  const notify = useToast();
  return <Dialog open={!!guard.pending} onOpenChange={(open) => { if (!open && !notebook.busy) guard.stay(); }}>
    <DialogContent aria-describedby={undefined} onOpenAutoFocus={(event) => { event.preventDefault(); stay.current?.focus(); }}>
    <DialogTitle>{text.leave}</DialogTitle>
    {notebook.excerptPending && <p role="alert">{text.pendingExcerpt}</p>}
    {notebook.meaningRequired && <p role="alert">{text.exampleSenseRequired}</p>}
    {notebook.error && <p role="alert">{text.saveError}: {notebook.error}</p>}
    {notebook.audioError && <p role="alert">{text.saved}. {text.listeningPending}: {notebook.audioError}</p>}
    {!!notebook.conflict && <p role="alert">{text.conflict}</p>}
    {!!notebook.existing && <p role="alert">{text.existing}</p>}
    <div className="actions"><Button disabled={notebook.busy || notebook.excerptPending} onClick={() => { void guard.saveLeave().then((saved) => { if (saved) notify(text.saved); }); }}>{text.saveLeave}</Button>
      <Button variant="outline" disabled={notebook.busy} onClick={guard.leave}>{text.discard}</Button>
      <Button ref={stay} variant="outline" disabled={notebook.busy} onClick={guard.stay}>{text.stay}</Button></div>
    </DialogContent>
  </Dialog>;
}
