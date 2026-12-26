import { Button } from './components/ui/button';
import { useEffect, useRef, useState } from 'react';
import { Dialog, DialogContent, DialogTitle } from './components/ui/dialog';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { SyncPreview, SyncView } from './platform/sync';
import type { SyncController } from './use-sync';
import { errorMessage } from './platform/vocabulary';
import { syncDate, syncMessages } from './sync-content';
import { requiresRejoin, rejoinText } from './replica-rejoin-content';
import { useBackupExport } from './backup-settings';

export function SyncSummary({ summary, locale, heading }: { readonly summary: SyncPreview['local']; readonly locale: Locale; readonly heading: string }) {
  const text = syncMessages[locale];
  return <section className="sync-summary" aria-label={heading}><h4>{heading}</h4><dl>
    <dt>{text.vocabulary}</dt><dd>{summary.vocabulary}</dd><dt>{text.grammar}</dt><dd>{summary.grammar}</dd><dt>{text.categories}</dt><dd>{summary.categories}</dd>
    <dt>{text.updated}</dt><dd>{syncDate(summary.recent_update, locale)}</dd>
  </dl></section>;
}

export function useSyncPreview(runtime: RuntimeAdapter, folder: string) {
  const [preview, setPreview] = useState<SyncPreview>(), [error, setError] = useState(''), [retry, setRetry] = useState(0);
  useEffect(() => {
    let disposed = false; setPreview(undefined); setError('');
    void runtime.syncAction({ action: 'preview', folder_id: folder || null }).then((response) => {
      if (response.kind !== 'preview') throw new Error('Unexpected preview response');
      if (!disposed) setPreview(response.data);
    }).catch((cause: unknown) => { if (!disposed) setError(errorMessage(cause)); });
    return () => { disposed = true; };
  }, [runtime, folder, retry]);
  return { preview, error, retry: () => setRetry((value) => value + 1) };
}

function SyncPreviewContent({ state, locale }: { readonly state: ReturnType<typeof useSyncPreview>; readonly locale: Locale }) {
  const text = syncMessages[locale], { preview, error, retry } = state;
  return <>{preview ? <div className="sync-compare"><SyncSummary summary={preview.local} locale={locale} heading={text.local} />
    {preview.remote && <SyncSummary summary={preview.remote.summary} locale={locale} heading={text.remote} />}</div> : <p aria-live="polite">{text.loading}</p>}
    {preview?.remote && !preview.remote.ready && <p role="alert">{text.notReady} {preview.remote.report.detail}</p>}
    {error && <p role="alert">{error} <Button variant="outline" onClick={retry}>{text.retry}</Button></p>}</>;
}

type ConnectChoice = 'merge' | 'replace_local' | 'new_dataset';
function SyncConnectChoices({ locale, repair, rejoining, choice, ready, loaded, onChange }: {
  readonly locale: Locale; readonly repair?: boolean; readonly rejoining?: boolean; readonly choice: ConnectChoice | undefined; readonly ready: boolean; readonly loaded: boolean; readonly onChange: (choice: ConnectChoice) => void;
}) {
  const original = syncMessages[locale], text = rejoining ? { ...original, firstTitle: rejoinText[locale].title, merge: rejoinText[locale].merge, replace: rejoinText[locale].replace } : original;
  return <fieldset><legend>{text.firstTitle}</legend>
    {!repair && <><label><input type="radio" name="sync-choice" checked={choice === 'merge'} disabled={!ready} onChange={() => onChange('merge')} />{text.merge}</label>
      <label><input type="radio" name="sync-choice" checked={choice === 'replace_local'} disabled={!ready} onChange={() => onChange('replace_local')} />{text.replace}</label><p>{text.replaceHint}</p></>}
    {!rejoining && <label><input type="radio" name="sync-choice" checked={choice === 'new_dataset'} disabled={!loaded} onChange={() => onChange('new_dataset')} />{text.newDataset}</label>}
  </fieldset>;
}

function useSyncDatasets(runtime: RuntimeAdapter, sync: SyncController, repair?: boolean) {
  const [initial] = useState(() => requiresRejoin(sync.view?.state) && sync.view?.folder_id
    ? [{ folder_id: sync.view.folder_id, name: sync.view.folder_name ?? sync.view.folder_id, dataset_id: sync.view.dataset_id, modified_time: null }]
    : sync.view?.datasets ?? []);
  const [datasets, setDatasets] = useState(initial), [error, setError] = useState(''), [retry, setRetry] = useState(0);
  const [loading, setLoading] = useState(!repair && initial.length === 0);
  useEffect(() => {
    if (repair || initial.length > 0) return;
    let disposed = false; setLoading(true); setError('');
    void runtime.syncAction({ action: 'datasets' }).then((response) => {
      if (response.kind !== 'datasets') throw new Error('Unexpected datasets response');
      if (!disposed) setDatasets(response.data);
    }).catch((cause: unknown) => { if (!disposed) setError(errorMessage(cause)); })
      .finally(() => { if (!disposed) setLoading(false); });
    return () => { disposed = true; };
  }, [runtime, initial, repair, retry]);
  return { datasets, error, loading, retry: () => setRetry((value) => value + 1) };
}

function connectionFolder(datasets: SyncView['datasets'], repair: boolean | undefined, selected: string | undefined) {
  return selected ?? (!repair && datasets.length === 1 ? datasets[0].folder_id : '');
}

function DatasetSelector({ state, locale, folder, onChange }: { readonly state: ReturnType<typeof useSyncDatasets>; readonly locale: Locale; readonly folder: string; readonly onChange: (folder: string) => void }) {
  const text = syncMessages[locale], { datasets, loading, error, retry } = state;
  return <><label>{text.chooseDataset}<select aria-label={text.chooseDataset} value={folder} disabled={loading} onChange={(event) => onChange(event.target.value)}>
    <option value="">{text.noDataset}</option>{datasets.map((root) => <option key={root.folder_id} value={root.folder_id}>{root.name} · {root.dataset_id.slice(0, 8)} · {syncDate(root.modified_time, locale)}</option>)}
  </select></label>
    {loading && <p role="status">{text.loading}</p>}
    {error && <p role="alert">{error} <Button variant="outline" onClick={retry}>{text.retry}</Button></p>}</>;
}

function connectionAllowed(preview: SyncPreview | undefined, choice: ConnectChoice | undefined) { return !!preview && !!choice && (choice === 'new_dataset' || preview.remote?.ready === true); }

function connectionChoice(preview: SyncPreview | undefined, choice: ConnectChoice | undefined, repair: boolean | undefined) {
  return !repair && preview?.remote === null ? 'new_dataset' : choice;
}

function useEmptyConnection(preview: SyncPreview | undefined, folder: string, { repair, sync, onClose, singleDataset }: { readonly repair: boolean | undefined; readonly sync: SyncController; readonly onClose: () => void; readonly singleDataset: boolean }) {
  const automatic = !repair && singleDataset && preview?.local_empty === true && !!preview.remote;
  const previous = useRef<SyncPreview | undefined>(undefined);
  useEffect(() => {
    if (!automatic || !folder || !preview?.remote?.ready || previous.current === preview) return;
    previous.current = preview;
    void sync.run({ action: 'connect', folder_id: folder, choice: 'merge' }).then((result) => { if (result) onClose(); });
  }, [automatic, preview, folder, sync, onClose]);
  return automatic;
}

function useRejoinProtection(runtime: RuntimeAdapter, sync: SyncController) {
  const [rejoining] = useState(() => requiresRejoin(sync.view?.state));
  const [acknowledged, setAcknowledged] = useState(false);
  const backup = useBackupExport(runtime, () => {}, () => {});
  return { rejoining, acknowledged, setAcknowledged, backup, ready: !rejoining || acknowledged || backup.status?.state === 'completed' };
}
function RejoinProtection({ runtime, sync, locale, protection }: { readonly runtime: RuntimeAdapter; readonly sync: SyncController;
  readonly locale: Locale; readonly protection: ReturnType<typeof useRejoinProtection> }) {
  const { backup, acknowledged, setAcknowledged } = protection, text = rejoinText[locale];
  if (!protection.rejoining) return null;
  return <><p>{text.hint}</p><p>{sync.view?.error}</p><p>{text.pending}: {sync.view?.pending ?? 0}</p><p>{text.backupHint}</p>
    <Button disabled={backup.active || !runtime.backupAvailable()} onClick={() => { void backup.start(); }}>{text.backup}</Button>
    <label><input type="checkbox" disabled={backup.active} checked={acknowledged} onChange={(event) => setAcknowledged(event.target.checked)} />{text.acknowledge}</label>
    <RejoinBackupState backup={backup} locale={locale} />
  </>;
}
function RejoinBackupState({ backup, locale }: { readonly backup: ReturnType<typeof useBackupExport>; readonly locale: Locale }) {
  return <>{backup.status?.state === 'completed' && <p role="status">{backup.status.result.destination}</p>}
    {backup.error && <p role="alert">{backup.error}</p>}
    {backup.status?.state === 'failed' && <p role="alert">{backup.status.error}</p>}
    {backup.active && <div className="actions"><Button onClick={() => { void backup.refresh().catch(backup.failed); }}>{syncMessages[locale].retry}</Button><Button onClick={() => { void backup.cancel(); }}>{syncMessages[locale].cancel}</Button></div>}
  </>;
}
interface DialogProps { readonly runtime: RuntimeAdapter; readonly sync: SyncController; readonly locale: Locale; readonly repair?: boolean; readonly onClose: () => void }
function useDialogConnection({ runtime, sync, repair, onClose }: DialogProps, protection: ReturnType<typeof useRejoinProtection>) {
  const discovery = useSyncDatasets(runtime, sync, repair);
  const [selected, setFolder] = useState<string>();
  const folder = connectionFolder(discovery.datasets, repair, selected);
  const [choice, setChoice] = useState<ConnectChoice | undefined>(repair ? undefined : 'merge');
  const previewState = useSyncPreview(runtime, folder);
  const preview = discovery.loading || discovery.error ? undefined : previewState.preview;
  const automatic = useEmptyConnection(preview, folder, { repair: repair || protection.rejoining, sync, onClose, singleDataset: discovery.datasets.length === 1 });
  const effectiveChoice = automatic ? 'merge' : connectionChoice(preview, choice, repair);
  const allowed = connectionAllowed(preview, effectiveChoice) && protection.ready && !protection.backup.active;
  async function confirm() {
    if (!allowed || !effectiveChoice) return;
    const selectedFolder = effectiveChoice === 'new_dataset' && folder !== sync.view?.created_folder_id ? null : folder || null;
    const result = await sync.run(repair ? { action: 'repair', choice: 'new_dataset' } : { action: 'connect', folder_id: selectedFolder, choice: effectiveChoice });
    if (result) onClose();
  }
  return { discovery, folder, setFolder, setChoice, previewState, preview, automatic, effectiveChoice, allowed, confirm };
}
export function SyncConnectDialog(props: DialogProps) {
  const { runtime, sync, locale, repair, onClose } = props, text = syncMessages[locale];
  const protection = useRejoinProtection(runtime, sync), connection = useDialogConnection(props, protection);
  const title = protection.rejoining ? rejoinText[locale].title : repair ? text.newRepair : text.firstTitle;
  return <Dialog open onOpenChange={(open) => { if (!open && !sync.busy) onClose(); }}>
    <DialogContent className="sync-dialog" aria-describedby={undefined}>
    <DialogTitle>{title}</DialogTitle>
    <RejoinProtection runtime={runtime} sync={sync} locale={locale} protection={protection} />
    <fieldset disabled={sync.busy || protection.backup.active}>
      {!repair && <DatasetSelector state={connection.discovery} locale={locale} folder={connection.folder} onChange={(next) => { connection.setFolder(next); connection.setChoice('merge'); }} />}
      <SyncPreviewContent state={connection.previewState} locale={locale} />
      {!connection.automatic && <SyncConnectChoices locale={locale} repair={repair} rejoining={protection.rejoining} choice={connection.effectiveChoice} ready={connection.allowed} loaded={!!connection.preview} onChange={connection.setChoice} />}
      {sync.error && <p role="alert">{sync.error}</p>}
      <div className="actions"><Button disabled={!connection.allowed} onClick={() => { void connection.confirm(); }}>{text.confirm}</Button><Button variant="outline" onClick={onClose}>{text.close}</Button></div>
    </fieldset>
    </DialogContent>
  </Dialog>;
}
