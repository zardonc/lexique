import { useEffect, useState } from 'react';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { SyncCardHistory, SyncConflict } from './platform/sync-protocol';
import { errorMessage } from './platform/vocabulary';
import { syncDate, syncMessages } from './sync-content';
import { SyncCardContent } from './sync-conflict-content';

export function useSyncCardHistory(runtime: RuntimeAdapter, conflict: SyncConflict | null) {
  const [history, setHistory] = useState<readonly SyncCardHistory[]>(), [error, setError] = useState('');
  useEffect(() => {
    let disposed = false; setHistory(undefined); setError('');
    if (conflict?.conflict_kind !== 'card_progress') return;
    void runtime.syncAction({ action: 'card_history', card_sync_id: conflict.entity.sync_id }).then((response) => {
      if (response.kind !== 'card_history') throw new Error('Unexpected card history response');
      if (!disposed) setHistory(response.data);
    }).catch((cause: unknown) => { if (!disposed) setError(errorMessage(cause)); });
    return () => { disposed = true; };
  }, [runtime, conflict]);
  return { history, error };
}

export function SyncRatingHistory({ history, locale }: { readonly history: readonly SyncCardHistory[]; readonly locale: Locale }) {
  const text = syncMessages[locale];
  return <ol className="sync-card-history">{history.map((item) => <li key={item.payload.op_id}>
    <p>{item.record_type === 'rating' ? text.ratings[item.payload.rating.rating] : text.undo} · {item.payload.active ? text.active : text.retained}</p>
    {item.record_type === 'rating' ? <><p>{syncDate(item.payload.rating.reviewed_at, locale, true)} · {item.payload.rating.learning_day} · {item.payload.rating.timezone}</p>
      <SyncCardContent value={item.payload.rating.result.card} locale={locale} /></> : <><p>{syncDate(item.payload.undo.undone_at, locale, true)}</p><SyncCardContent value={item.payload.undo.restored_state} locale={locale} /></>}
  </li>)}</ol>;
}
