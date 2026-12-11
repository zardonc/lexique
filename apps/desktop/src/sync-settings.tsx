import { Button } from './components/ui/button';
import { useEffect, useState } from 'react';
import type { Locale } from './content';
import type { SyncController } from './use-sync';
import { syncDate, syncMessages } from './sync-content';
import type { SyncView } from './platform/sync';
import { googleClientIdPattern, googleClientSecretPattern, googleClientIdMaxLength, googleClientSecretMaxLength } from './platform/sync';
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
  const text = syncMessages[locale], [client, setClient] = useState(''), [secret, setSecret] = useState('');
  async function apply() {
    if (await sync.run({ action: 'client', client_id: client.trim(), client_secret: secret.trim() })) {
      setClient(''); setSecret('');
    }
  }
  return <details open={sync.view?.state === 'configuration_needed' || undefined}><summary>{text.advanced}</summary>
    <p id="sync-client-hint">{text.clientHint}</p>
    {sync.view?.client_mode === 'byo' && <p role="status">{text.clientSaved}</p>}
    <form aria-label={text.advanced} onSubmit={(event) => { event.preventDefault(); void apply(); }}>
      <label htmlFor="sync-client-id">{text.client}<input id="sync-client-id" name="client_id" required autoComplete="off" autoCapitalize="none" spellCheck={false} pattern={googleClientIdPattern} aria-describedby="sync-client-hint" value={client} maxLength={googleClientIdMaxLength} disabled={!sync.view || sync.busy} onChange={(event) => setClient(event.target.value.trim())} /></label>
      <label htmlFor="sync-client-secret">{text.clientSecret}<input id="sync-client-secret" name="client_secret" type="password" required autoComplete="new-password" autoCapitalize="none" spellCheck={false} pattern={googleClientSecretPattern} aria-describedby="sync-client-hint" value={secret} maxLength={googleClientSecretMaxLength} disabled={!sync.view || sync.busy} onChange={(event) => setSecret(event.target.value.trim())} /></label>
      <div className="actions"><Button type="submit" variant="outline" disabled={!sync.view || sync.busy}>{text.applyClient}</Button>
        <Button type="button" variant="outline" disabled={!sync.view || sync.busy} onClick={() => { void sync.run({ action: 'client', client_id: null, client_secret: null }).then((result) => { if (result) { setClient(''); setSecret(''); } }); }}>{text.external}</Button></div>
    </form>
  </details>;
}

function SyncAccount({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = syncMessages[locale], view = sync.view;
  if (!view) return <Button variant="outline" disabled>{text.connect}</Button>;
  if (view.state === 'authorizing') return <Button variant="outline" disabled={sync.busy} onClick={() => { void sync.run({ action: 'oauth_cancel' }); }}>{text.cancel}</Button>;
  const connected = !!(view.folder_id || view.account_email);
  return <div className="actions">
    {(!connected || view.state === 'reauthorization_needed') && <Button variant="outline" disabled={sync.busy} onClick={() => { void sync.run({ action: 'oauth_start' }); }}>{text.connect}</Button>}
    {connected && <Button variant="outline" disabled={sync.busy} onClick={() => { void sync.run({ action: 'disconnect' }); }}>{text.disconnect}</Button>}
    {view.folder_id && <Button variant="outline" disabled={sync.busy || view.state === 'upgrade_required' || view.state === 'reauthorization_needed'} onClick={() => { void sync.run({ action: 'manual' }); }}>{text.syncNow}</Button>}
  </div>;
}

function SyncPreferences({ sync, view, locale }: { readonly sync: SyncController; readonly view: SyncView; readonly locale: Locale }) {
  const text = syncMessages[locale], intervals = [0, 5, 15, 30] as const;
  return <><label>{text.interval}<select aria-label={text.interval} value={view.interval_minutes} disabled={sync.busy} onChange={(event) => {
    const minutes = intervals.find((value) => value === Number(event.target.value));
    if (minutes !== undefined) void sync.run({ action: 'interval', minutes });
  }}>{intervals.map((value) => <option key={value} value={value}>{value === 0 ? text.manual : `${value} ${text.minutes}`}</option>)}</select></label>
    {view.replica_rotated && <p>{text.replicaHint}</p>}
    {view.state === 'reauthorization_needed' && <p role="alert">{text.authHint}</p>}
    {view.state === 'configuration_needed' && <p role="alert">{text.configHint}</p>}
    {view.state === 'upgrade_required' && <p role="alert">{text.upgradeHint}</p>}
  </>;
}

function SyncStatusLine({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = syncMessages[locale], view = sync.view;
  const label = view === undefined ? text.loading : view === null ? text.unavailable : text.states[view.state];
  return <><p aria-live="polite">{sync.error ? text.states.unavailable : label}</p>
    {sync.error && <p role="alert">{sync.error}<Button variant="outline" onClick={sync.retry}>{text.retry}</Button></p>}
    {view?.error && <p role="alert">{view.error}</p>}</>;
}

function canChooseDataset(view: SyncController['view']) {
  return view?.state === 'needs_first_connect' || (view?.state === 'upgrade_required' && !view.folder_id);
}

export function SyncSettings({ runtime, sync, locale, visible, onConflicts }: {
  readonly runtime: RuntimeAdapter; readonly sync: SyncController; readonly locale: Locale; readonly visible: boolean; readonly onConflicts: () => void;
}) {
  const text = syncMessages[locale], view = sync.view;
  const [dialog, setDialog] = useState<'connect' | 'repair' | null>(null);
  useEffect(() => { if (visible && view?.state === 'needs_first_connect') setDialog('connect'); }, [visible, view?.state]);
  return <section className="sync-settings" aria-labelledby="sync-settings-heading">
    <h3 id="sync-settings-heading">{text.title}</h3><SyncStatusLine sync={sync} locale={locale} />
    {view && <><SyncMetadata view={view} locale={locale} /><SyncPreferences sync={sync} view={view} locale={locale} /></>}
    <SyncAccount sync={sync} locale={locale} /><p>{text.disconnectedHint}</p>
    {canChooseDataset(view) && <Button variant="outline" disabled={sync.busy} onClick={() => setDialog('connect')}>{text.firstTitle}</Button>}
    {!!view?.conflicts && <Button variant="outline" onClick={onConflicts}>{text.openConflicts} · {view.conflicts}</Button>}
    <SyncMedia runtime={runtime} sync={sync} locale={locale} onNewDataset={() => setDialog('repair')} />
    <SyncAdvanced sync={sync} locale={locale} />
    {visible && dialog && <SyncConnectDialog key={dialog} runtime={runtime} sync={sync} locale={locale} repair={dialog === 'repair'} onClose={() => setDialog(null)} />}
  </section>;
}
