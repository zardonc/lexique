import { Button } from './components/ui/button';
import { useEffect, useRef } from 'react';
import { useToast } from './components/ui/toast';
import { Cloud } from 'lucide-react';
import type { Locale } from './content';
import type { SyncController } from './use-sync';
import { syncMessages, type SyncText } from './sync-content';

function sidebarLabel(view: SyncController['view'], hasError: boolean, text: SyncText): string {
  if (!view) return text.states.unavailable;
  if (view.cleanup_pending) return text.cleanupPaused;
  const state = hasError && view.state !== 'disconnected' ? text.states.unavailable : text.states[view.state];
  if (view.conflicts) return `${text.conflicts} · ${view.conflicts}`;
  return view.state === 'pending_upload' ? `${state} · ${view.pending}` : state;
}

export function SyncSidebar({ sync, locale, localeReady, disabled, onSettings, onConflicts }: {
  readonly sync: SyncController; readonly locale: Locale; readonly localeReady: boolean; readonly disabled?: boolean; readonly onSettings: () => void; readonly onConflicts: () => void;
}) {
  const text = syncMessages[locale], view = sync.view;
  const notify = useToast(), notifiedReplica = useRef<string | null>(null);
  useEffect(() => {
    if (localeReady && view?.replica_rotated && notifiedReplica.current !== view.replica_id) {
      notifiedReplica.current = view.replica_id;
      notify(text.replicaHint);
    }
  }, [view, text.replicaHint, localeReady, notify]);
  const label = sidebarLabel(view, Boolean(sync.error), text);
  function activate() {
    if (view?.cleanup_pending) { onSettings(); return; }
    if (view?.conflicts) { onConflicts(); return; }
    if (view?.folder_id && ['synced', 'pending_upload', 'offline', 'syncing'].includes(view.state) && !sync.error) void sync.run({ action: 'manual' });
    else onSettings();
  }
  return <div className="sync-sidebar"><Button variant="ghost" type="button" aria-label={label} title={label} disabled={disabled || sync.busy} onClick={activate}>
    <Cloud size={18} aria-hidden="true" /><span className="nav-label" aria-live="polite">{label}</span>
    {!!view?.conflicts && <span className="sync-badge" aria-hidden="true">{view.conflicts}</span>}
  </Button></div>;
}
