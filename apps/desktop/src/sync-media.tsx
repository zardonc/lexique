import { Button } from './components/ui/button';
import { useEffect, useState } from 'react';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { SyncController } from './use-sync';
import { errorMessage } from './platform/vocabulary';
import { syncMessages } from './sync-content';

export function SyncMedia({ runtime, sync, locale, onNewDataset }: {
  readonly runtime: RuntimeAdapter; readonly sync: SyncController; readonly locale: Locale; readonly onNewDataset: () => void;
}) {
  const text = syncMessages[locale], [files, setFiles] = useState<readonly { readonly path: string; readonly reason: string }[]>([]), [error, setError] = useState('');
  const state = sync.view?.state;
  useEffect(() => {
    if (state !== 'quarantined' && state !== 'waiting_for_complete_batch') return;
    let disposed = false;
    void runtime.syncAction({ action: 'media_anomalies' }).then((response) => {
      if (response.kind !== 'media_anomalies') throw new Error('Unexpected media anomaly response');
      if (!disposed) { setFiles(response.data); setError(''); }
    }).catch((cause: unknown) => { if (!disposed) setError(errorMessage(cause)); });
    return () => { disposed = true; };
  }, [runtime, state, sync.view?.error]);
  if (state !== 'quarantined' && state !== 'waiting_for_complete_batch') return null;
  return <section className="sync-media" aria-label={text.media}><h4>{text.media}</h4><p>{text.repairHint}</p>
    {sync.view?.report?.detail && <p role="alert">{sync.view.report.detail}</p>}
    {error && <p role="alert">{error}</p>}<ul>{files.map((file) => <li key={file.path}><strong>{file.path}</strong> · {file.reason}</li>)}</ul>
    <div className="actions"><Button variant="outline" disabled={sync.busy} onClick={() => { void sync.run({ action: 'repair', choice: 'recheck' }); }}>{text.recheck}</Button>
      <Button variant="outline" disabled={sync.busy} onClick={onNewDataset}>{text.newRepair}</Button></div>
  </section>;
}
