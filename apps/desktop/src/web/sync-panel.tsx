import { useState, useEffect } from 'react';
import { Button } from '../components/ui/button';
import { useSync } from '../use-sync';
import { useSyncConflicts } from '../use-sync-conflicts';
import { SyncConflicts } from '../sync-conflicts';
import { syncMessages } from '../sync-content';
import { OverwriteFlow } from './overwrite-flow';
import type { Replacement } from './overwrite-flow';
import type { WebRuntimeAdapter } from './runtime';
import type { Locale } from '../content';
import type { SyncController } from '../use-sync';
import type { SyncView } from '../platform/sync';
import { WebProviderControl } from './provider-control';
import { ReplicaRoster } from '../replica-roster';
import { rejoinText, requiresRejoin } from '../replica-rejoin-content';
import { providerSyncText } from '../sync-provider-content';

const labels = {
  en: { load: 'Load cloud datasets', merge: 'Merge libraries', replace: 'Use cloud library', create: 'Create new dataset', hint: 'Use the same Google project or Microsoft Application ID as your desktop app.' },
  zh: { load: '读取云端数据集', merge: '合并学习库', replace: '使用云端学习库', create: '新建数据集', hint: '请使用与桌面应用相同的 Google 项目或 Microsoft 应用 ID。' },
  fr: { load: 'Charger les jeux cloud', merge: 'Fusionner les bibliothèques', replace: 'Utiliser la bibliothèque cloud', create: 'Créer un jeu de données', hint: 'Utilisez le même projet Google ou ID d’application Microsoft que sur votre ordinateur.' },
};
function useConnection(host: WebRuntimeAdapter, sync: SyncController, locale: Locale) {
  const [folder, setFolder] = useState(''), [busy, setBusy] = useState(false), [error, setError] = useState(''), [replacement, setReplacement] = useState<Replacement | null>(null);
  useEffect(() => { setFolder(''); }, [sync.view?.provider]);
  useEffect(() => { if (requiresRejoin(sync.view?.state)) setFolder(sync.view?.folder_id ?? ''); }, [sync.view?.state, sync.view?.folder_id]);
  async function connect(choice: 'merge' | 'replace_local' | 'new_dataset') {
    setBusy(true); setError('');
    try {
      const counts = await host.replacementCounts(), run = async (revision: number) => { await host.sync.connect(choice, folder || null, revision); await sync.reload(); };
      if (requiresRejoin(sync.view?.state)) { const text = rejoinText[locale]; setReplacement({ counts, run, title: text.title,
        action: choice === 'merge' ? text.merge : text.replace, acknowledge: text.acknowledge }); }
      else if (choice === 'replace_local' && counts.nonempty) setReplacement({ counts, run }); else await run(counts.revision);
    } catch (cause) { setError(String(cause)); } finally { setBusy(false); }
  }
  return { folder, setFolder, busy, error, replacement, setReplacement, connect };
}
export function WebSyncPanel({ host, locale }: { readonly host: WebRuntimeAdapter; readonly locale: Locale }) {
  const sync = useSync(host.adapter, () => {}), editor = useSyncConflicts(host.adapter, sync), text = syncMessages[locale], label = labels[locale], connection = useConnection(host, sync, locale);
  return <section aria-label={text.title}><h2>{text.title}</h2><p>{label.hint}</p>
    <WebProviderControl sync={sync} locale={locale} />
    <SyncStatus view={sync.view} locale={locale} /><ConnectionControls sync={sync} busy={connection.busy} locale={locale} />
    <FirstConnection view={sync.view} connection={connection} busy={sync.busy} locale={locale} />
    {requiresRejoin(sync.view?.state) && <RejoinControls view={sync.view!} connection={connection} locale={locale} />}
    <ReplicaRoster sync={sync} locale={locale} />
    {connection.replacement && <OverwriteFlow host={host} locale={locale} replacement={connection.replacement} close={() => connection.setReplacement(null)} />}
    <SyncConflicts runtime={host.adapter} sync={sync} editor={editor} locale={locale} beforeChange={(run) => run()} />
    <SyncError connection={connection.error} sync={sync} />
  </section>;
}
function SyncStatus({ view, locale }: { readonly view: SyncView | null | undefined; readonly locale: Locale }) {
  const text = syncMessages[locale];
  return <><p role="status" data-testid="web-sync-status">{view ? text.states[view.state] : text.loading} · {text.pending}: {view?.pending ?? 0}</p>
    {view?.state === 'upgrade_required' && <p role="alert">{text.upgradeHint}</p>}
    {view?.account_email && <p>{text.email}: {view.account_email}</p>}</>;
}
function ConnectionControls({ sync, busy, locale }: { readonly sync: SyncController; readonly busy: boolean; readonly locale: Locale }) {
  const text = providerSyncText(locale, sync.view?.provider), disabled = busy || sync.busy || !sync.view?.default_client_available;
  return <div className="actions"><Button disabled={disabled} onClick={() => { void sync.run({ action: 'oauth_start' }); }}>{text.connect}</Button>
    <Button disabled={disabled} onClick={() => { void sync.run({ action: 'datasets' }); }}>{labels[locale].load}</Button>
    <Button disabled={disabled || !sync.view?.folder_id || requiresRejoin(sync.view?.state)} onClick={() => { void sync.run({ action: 'manual' }); }}>{text.syncNow}</Button></div>;
}
function RejoinControls({ view, connection, locale }: { readonly view: SyncView; readonly connection: ReturnType<typeof useConnection>; readonly locale: Locale }) {
  const text = rejoinText[locale];
  return <section aria-label={text.title}><h3>{text.title}</h3><p>{text.hint}</p><p>{text.cloud}: {view.folder_name} · {view.dataset_id}</p>
    <p>{text.pending}: {view.pending}</p><div className="actions">
      <Button disabled={connection.busy} onClick={() => { void connection.connect('merge'); }}>{text.merge}</Button>
      <Button disabled={connection.busy} onClick={() => { void connection.connect('replace_local'); }}>{text.replace}</Button>
    </div></section>;
}
function FirstConnection({ view, connection, busy, locale }: { readonly view: SyncView | null | undefined; readonly connection: ReturnType<typeof useConnection>; readonly busy: boolean; readonly locale: Locale }) {
  const text = syncMessages[locale], label = labels[locale], disabled = busy || connection.busy || !view?.default_client_available;
  if (view?.folder_id && view.state !== 'needs_first_connect') return null;
  return <><label>{text.dataset}<select aria-label={text.dataset} value={connection.folder} disabled={disabled} onChange={(event) => connection.setFolder(event.target.value)}>
    <option value="">{text.chooseDataset}</option>{view?.datasets.map((row) => <option key={row.folder_id} value={row.folder_id}>{row.name}</option>)}</select></label>
    <div className="actions"><Button disabled={disabled || !connection.folder} onClick={() => { void connection.connect('merge'); }}>{label.merge}</Button>
      <Button disabled={disabled || !connection.folder} onClick={() => { void connection.connect('replace_local'); }}>{label.replace}</Button>
      <Button disabled={disabled} onClick={() => { void connection.connect('new_dataset'); }}>{label.create}</Button></div></>;
}
function SyncError({ connection, sync }: { readonly connection: string; readonly sync: SyncController }) {
  const error = connection || sync.error || sync.view?.error;
  return error ? <p role="alert">{error}</p> : null;
}
