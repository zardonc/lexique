import { useEffect, useState } from 'react';
import type { Locale } from './content';
import type { SyncController } from './use-sync';
import { syncDate, syncMessages } from './sync-content';
import type { SyncView } from './platform/sync';
import type { RuntimeAdapter } from './platform/runtime';
import { SyncConnectDialog } from './sync-connect';
import { SyncMedia } from './sync-media';

function SyncMetadata({ view, locale }: { readonly view: SyncView; readonly locale: Locale }) {
  const text = syncMessages[locale];
  return <dl className="sync-metadata">
    <dt>{text.email}</dt><dd>{view.account_email ?? text.none}</dd><dt>{text.folder}</dt><dd>{view.folder_name ?? text.none}</dd>
    <dt>{text.dataset}</dt><dd>{view.dataset_id.slice(0, 8)}</dd><dt>{text.lastSync}</dt><dd>{syncDate(view.last_sync_at, locale)}</dd>
    <dt>{text.pending}</dt><dd>{view.pending}</dd>
  </dl>;
}

function SyncAdvanced({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = syncMessages[locale], [client, setClient] = useState('');
  async function apply() { if (await sync.run({ action: 'client', client_id: client.trim() })) setClient(''); }
  return <details><summary>{text.advanced}</summary>
    <p id="sync-client-hint">{text.clientHint}</p>
    <label>{text.client}<input autoComplete="off" spellCheck={false} aria-describedby="sync-client-hint" value={client} maxLength={512} disabled={!sync.view || sync.busy} onChange={(event) => setClient(event.target.value)} /></label>
    <div className="actions"><button disabled={!sync.view || sync.busy || !client.trim()} onClick={() => { void apply(); }}>{text.applyClient}</button>
      <button disabled={!sync.view || sync.busy} onClick={() => { void sync.run({ action: 'client', client_id: null }); }}>{text.external}</button></div>
  </details>;
}

function SyncAccount({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = syncMessages[locale], view = sync.view;
  if (!view) return <button disabled>{text.connect}</button>;
  if (view.state === 'authorizing') return <button disabled={sync.busy} onClick={() => { void sync.run({ action: 'oauth_cancel' }); }}>{text.cancel}</button>;
  const connected = !!(view.folder_id || view.account_email);
  return <div className="actions">
    {(!connected || view.state === 'reauthorization_needed') && <button disabled={sync.busy} onClick={() => { void sync.run({ action: 'oauth_start' }); }}>{text.connect}</button>}
    {connected && <button disabled={sync.busy} onClick={() => { void sync.run({ action: 'disconnect' }); }}>{text.disconnect}</button>}
    {view.folder_id && <button disabled={sync.busy} onClick={() => { void sync.run({ action: 'manual' }); }}>{text.syncNow}</button>}
  </div>;
}

function SyncPreferences({ sync, view, locale }: { readonly sync: SyncController; readonly view: SyncView; readonly locale: Locale }) {
  const text = syncMessages[locale], intervals = [0, 5, 15, 30] as const;
  return <><label>{text.interval}<select aria-label={text.interval} value={view.interval_minutes} disabled={sync.busy} onChange={(event) => {
    const minutes = intervals.find((value) => value === Number(event.target.value));
    if (minutes !== undefined) void sync.run({ action: 'interval', minutes });
  }}>{intervals.map((value) => <option key={value} value={value}>{value === 0 ? text.manual : `${value} ${text.minutes}`}</option>)}</select></label>
    {view.replica_rotated && <p role="status">{text.replicaHint}</p>}
    {view.state === 'reauthorization_needed' && <p role="alert">{text.authHint}</p>}
    {view.state === 'configuration_needed' && <p role="alert">{text.configHint}</p>}
  </>;
}

function SyncStatusLine({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = syncMessages[locale], view = sync.view;
  const label = view === undefined ? text.loading : view === null ? text.unavailable : text.states[view.state];
  return <><p aria-live="polite">{sync.error ? text.states.unavailable : label}</p>
    {sync.error && <p role="alert">{sync.error}<button onClick={sync.retry}>{text.retry}</button></p>}
    {view?.error && <p role="alert">{view.error}</p>}</>;
}

export function SyncSettings({ runtime, sync, locale, onConflicts }: {
  readonly runtime: RuntimeAdapter; readonly sync: SyncController; readonly locale: Locale; readonly onConflicts: () => void;
}) {
  const text = syncMessages[locale], view = sync.view;
  const [dialog, setDialog] = useState<'connect' | 'repair' | null>(null);
  useEffect(() => { if (view?.state === 'needs_first_connect') setDialog('connect'); }, [view?.state]);
  return <section className="speech-settings sync-settings" aria-labelledby="sync-settings-heading">
    <h3 id="sync-settings-heading">{text.title}</h3><SyncStatusLine sync={sync} locale={locale} />
    {view && <><SyncMetadata view={view} locale={locale} /><SyncPreferences sync={sync} view={view} locale={locale} /></>}
    <SyncAccount sync={sync} locale={locale} /><p>{text.disconnectedHint}</p>
    {view?.state === 'needs_first_connect' && <button disabled={sync.busy} onClick={() => setDialog('connect')}>{text.firstTitle}</button>}
    {!!view?.conflicts && <button onClick={onConflicts}>{text.openConflicts} · {view.conflicts}</button>}
    {view && ['quarantined', 'waiting_for_complete_batch'].includes(view.state) && <SyncMedia runtime={runtime} sync={sync} locale={locale} onNewDataset={() => setDialog('repair')} />}
    <SyncAdvanced sync={sync} locale={locale} />
    {dialog && <SyncConnectDialog key={dialog} runtime={runtime} sync={sync} locale={locale} repair={dialog === 'repair'} onClose={() => setDialog(null)} />}
  </section>;
}
