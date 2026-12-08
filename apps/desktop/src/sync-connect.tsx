import { Button } from './components/ui/button';
import { useEffect, useRef, useState } from 'react';
import { Dialog, DialogContent, DialogTitle } from './components/ui/dialog';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { SyncPreview } from './platform/sync';
import type { SyncController } from './use-sync';
import { errorMessage } from './platform/vocabulary';
import { syncDate, syncMessages } from './sync-content';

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
function SyncConnectChoices({ locale, repair, choice, ready, loaded, onChange }: {
  readonly locale: Locale; readonly repair?: boolean; readonly choice: ConnectChoice | undefined; readonly ready: boolean; readonly loaded: boolean; readonly onChange: (choice: ConnectChoice) => void;
}) {
  const text = syncMessages[locale];
  return <fieldset><legend>{text.firstTitle}</legend>
    {!repair && <><label><input type="radio" name="sync-choice" checked={choice === 'merge'} disabled={!ready} onChange={() => onChange('merge')} />{text.merge}</label>
      <label><input type="radio" name="sync-choice" checked={choice === 'replace_local'} disabled={!ready} onChange={() => onChange('replace_local')} />{text.replace}</label><p>{text.replaceHint}</p></>}
    <label><input type="radio" name="sync-choice" checked={choice === 'new_dataset'} disabled={!loaded} onChange={() => onChange('new_dataset')} />{text.newDataset}</label>
  </fieldset>;
}

function initialFolder(sync: SyncController, repair?: boolean) {
  const roots = sync.view?.datasets ?? [];
  return !repair && roots.length === 1 ? roots[0].folder_id : '';
}

function DatasetSelector({ sync, locale, folder, onChange }: { readonly sync: SyncController; readonly locale: Locale; readonly folder: string; readonly onChange: (folder: string) => void }) {
  const text = syncMessages[locale];
  return <label>{text.chooseDataset}<select aria-label={text.chooseDataset} value={folder} onChange={(event) => onChange(event.target.value)}>
    <option value="">{text.noDataset}</option>{sync.view?.datasets.map((root) => <option key={root.folder_id} value={root.folder_id}>{root.name} · {root.dataset_id.slice(0, 8)} · {syncDate(root.modified_time, locale)}</option>)}
  </select></label>;
}

function connectionAllowed(preview: SyncPreview | undefined, choice: ConnectChoice | undefined) { return !!preview && !!choice && (choice === 'new_dataset' || preview.remote?.ready === true); }

function useEmptyConnection(preview: SyncPreview | undefined, folder: string, { repair, sync, onClose }: { readonly repair: boolean | undefined; readonly sync: SyncController; readonly onClose: () => void }) {
  const automatic = !repair && preview?.local_empty === true && !!preview.remote;
  const previous = useRef<SyncPreview | undefined>(undefined);
  useEffect(() => {
    if (!automatic || !folder || !preview?.remote?.ready || previous.current === preview) return;
    previous.current = preview;
    void sync.run({ action: 'connect', folder_id: folder, choice: 'merge' }).then((result) => { if (result) onClose(); });
  }, [automatic, preview, folder, sync, onClose]);
  return automatic;
}

export function SyncConnectDialog({ runtime, sync, locale, repair, onClose }: {
  readonly runtime: RuntimeAdapter; readonly sync: SyncController; readonly locale: Locale; readonly repair?: boolean; readonly onClose: () => void;
}) {
  const text = syncMessages[locale];
  const [folder, setFolder] = useState(() => initialFolder(sync, repair));
  const [choice, setChoice] = useState<ConnectChoice | undefined>(repair ? undefined : 'merge');
  const previewState = useSyncPreview(runtime, folder), { preview } = previewState;
  const automatic = useEmptyConnection(preview, folder, { repair, sync, onClose });
  const effectiveChoice = automatic ? 'merge' : choice;
  const allowed = connectionAllowed(preview, effectiveChoice);
  const title = repair ? text.newRepair : text.firstTitle;
  async function confirm() {
    if (!allowed || !effectiveChoice) return;
    const selectedFolder = effectiveChoice === 'new_dataset' && folder !== sync.view?.created_folder_id ? null : folder || null;
    const result = await sync.run(repair ? { action: 'repair', choice: 'new_dataset' } : { action: 'connect', folder_id: selectedFolder, choice: effectiveChoice });
    if (result) onClose();
  }
  return <Dialog open onOpenChange={(open) => { if (!open && !sync.busy) onClose(); }}>
    <DialogContent className="sync-dialog" aria-describedby={undefined}>
    <DialogTitle>{title}</DialogTitle>
    <fieldset disabled={sync.busy}>
      {!repair && <DatasetSelector sync={sync} locale={locale} folder={folder} onChange={(next) => { setFolder(next); setChoice('merge'); }} />}
      <SyncPreviewContent state={previewState} locale={locale} />
      {!automatic && <SyncConnectChoices locale={locale} repair={repair} choice={choice} ready={preview?.remote?.ready === true} loaded={!!preview} onChange={setChoice} />}
      {sync.error && <p role="alert">{sync.error}</p>}
      <div className="actions"><Button disabled={!allowed} onClick={() => { void confirm(); }}>{text.confirm}</Button><Button variant="outline" onClick={onClose}>{text.close}</Button></div>
    </fieldset>
    </DialogContent>
  </Dialog>;
}
