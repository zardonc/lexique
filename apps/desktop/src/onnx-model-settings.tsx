import { useEffect, useState } from 'react';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import { useToast } from './components/ui/toast';
import type { Locale } from './content';
import {
  onnxLanguageLabels, onnxProgressPhaseLabels, onnxSettingsMessages, onnxTierLabels,
} from './ocr-content';
import {
  parseOcrError, type OcrModelProgressEvent, type OcrOnnxItemKind,
  type OcrOnnxItemStatus, type OcrOnnxStatus, type OcrPreferences,
} from './platform/ocr';
import type { RuntimeAdapter } from './platform/runtime';

interface OnnxCardActions {
  readonly onDownload: (kind: OcrOnnxItemKind, id: string) => void;
  readonly onCancel: (id: string) => void;
  readonly onImport: (kind: OcrOnnxItemKind, id: string) => void;
  readonly onDelete: (kind: OcrOnnxItemKind, id: string) => void;
}

interface OnnxCardProps {
  readonly item: OcrOnnxItemStatus;
  readonly label: string;
  readonly locale: Locale;
  readonly activeId: string | null;
  readonly progress: OcrModelProgressEvent | undefined;
  readonly disabled: boolean;
  readonly actions: OnnxCardActions;
}

function formatSizeMb(size: number | null): string {
  return size ? `${(size / (1024 * 1024)).toFixed(1)} MiB` : '';
}

function OnnxModelHeader({ item, label, locale }: {
  readonly item: OcrOnnxItemStatus; readonly label: string; readonly locale: Locale;
}) {
  const text = onnxSettingsMessages[locale], sizeLabel = formatSizeMb(item.size);
  return <div className="onnx-model-header">
    <strong>{label}</strong>
    <code className="onnx-model-id">{item.id}</code>
    {item.installed_version
      ? <span className="ocr-status-badge" data-status="ready">{text.installed} v{item.installed_version}</span>
      : <span className="ocr-status-badge" data-status="need_download">{text.notInstalled}</span>}
    {item.update_available && item.available_version && (
      <span className="ocr-status-badge onnx-update-badge" data-update-badge={item.id}>
        {text.updateAvailable} v{item.available_version}
      </span>
    )}
    {sizeLabel && <span className="onnx-model-size">{sizeLabel}</span>}
  </div>;
}

function OnnxCardButtons({ item, locale, isActive, busyOther, actions }: {
  readonly item: OcrOnnxItemStatus; readonly locale: Locale;
  readonly isActive: boolean; readonly busyOther: boolean; readonly actions: OnnxCardActions;
}) {
  const text = onnxSettingsMessages[locale];
  if (isActive) return <Button onClick={() => actions.onCancel(item.id)}>{text.cancel}</Button>;
  return <>
    {item.download_available && (
      <Button disabled={busyOther} onClick={() => actions.onDownload(item.kind, item.id)}>
        {item.update_available ? text.update : text.download}
      </Button>
    )}
    <Button disabled={busyOther} onClick={() => actions.onImport(item.kind, item.id)}>{text.importZip}</Button>
    {item.installed_version && (
      <Button disabled={busyOther} onClick={() => actions.onDelete(item.kind, item.id)}>{text.deleteItem}</Button>
    )}
  </>;
}

function OnnxModelCard({ item, label, locale, activeId, progress, disabled, actions }: OnnxCardProps) {
  const phases = onnxProgressPhaseLabels[locale];
  const isActive = activeId === item.id;
  const busyOther = disabled || (activeId !== null && !isActive);
  const showProgress = progress !== undefined && (isActive || !['completed', 'cancelled', 'failed'].includes(progress.phase));
  return <li className="onnx-model-card" data-onnx-item={item.id}>
    <OnnxModelHeader item={item} label={label} locale={locale} />
    {showProgress && <div className="onnx-progress" role="status" aria-live="polite">
      <progress max={100} value={progress.percent} />
      <span>{phases[progress.phase]} ({progress.percent}%)</span>
    </div>}
    <div className="actions onnx-model-actions">
      <OnnxCardButtons item={item} locale={locale} isActive={isActive} busyOther={busyOther} actions={actions} />
    </div>
  </li>;
}

function OnnxPrefsControls({ onnx, locale, disabled, onChange }: {
  readonly onnx: OcrPreferences['onnx_local']; readonly locale: Locale;
  readonly disabled: boolean; readonly onChange: (next: OcrPreferences['onnx_local']) => void;
}) {
  const text = onnxSettingsMessages[locale];
  const tierLabels = onnxTierLabels[locale], langLabels = onnxLanguageLabels[locale];
  return <>
    <label>{text.tier}<select value={onnx.tier} disabled={disabled}
      onChange={(event) => onChange({ ...onnx, tier: event.target.value as 'mobile' | 'server' })}>
      <option value="mobile">{tierLabels.mobile}</option>
      <option value="server">{tierLabels.server}</option>
    </select></label>
    <label>{text.languagePack}<select value={onnx.language_pack} disabled={disabled}
      onChange={(event) => onChange({ ...onnx, language_pack: event.target.value as 'latin' | 'ch' })}>
      <option value="latin">{langLabels.latin}</option>
      <option value="ch">{langLabels.ch}</option>
    </select></label>
    <label>{text.threads}<Input type="number" min={0} max={64} value={onnx.threads} disabled={disabled}
      onChange={(event) => {
        const parsed = Number.parseInt(event.target.value, 10);
        if (!Number.isNaN(parsed)) onChange({ ...onnx, threads: Math.max(0, Math.min(64, parsed)) });
      }} /></label>
    <label>{text.idleTimeout}<Input type="number" min={1} max={120} value={onnx.idle_timeout_minutes} disabled={disabled}
      onChange={(event) => {
        const parsed = Number.parseInt(event.target.value, 10);
        if (!Number.isNaN(parsed)) onChange({ ...onnx, idle_timeout_minutes: Math.max(1, Math.min(120, parsed)) });
      }} /></label>
  </>;
}

function OnnxCatalogLists({ status, tier, locale, activeId, progressMap, disabled, actions }: {
  readonly status: OcrOnnxStatus; readonly tier: 'mobile' | 'server'; readonly locale: Locale;
  readonly activeId: string | null; readonly progressMap: Readonly<Record<string, OcrModelProgressEvent>>;
  readonly disabled: boolean; readonly actions: OnnxCardActions;
}) {
  const text = onnxSettingsMessages[locale], langLabels = onnxLanguageLabels[locale];
  const tierPacks = status.packs.filter((pack) => pack.tier === tier);
  return <>
    <h5>{text.runtimeTitle}</h5>
    <ul className="ocr-engine-list onnx-model-list">
      <OnnxModelCard item={status.runtime} label={text.runtimeTitle} locale={locale}
        activeId={activeId} progress={progressMap[status.runtime.id]} disabled={disabled} actions={actions} />
    </ul>
    {status.runtime_restart_required && <p className="ocr-status-note" role="status">{text.runtimeRestartNotice}</p>}
    {status.runtime_pending_delete && <p className="ocr-status-note" role="status">{text.runtimePendingDeleteNotice}</p>}
    <h5>{text.packsTitle}</h5>
    <ul className="ocr-engine-list onnx-model-list">
      {tierPacks.map((pack) => <OnnxModelCard key={pack.id} item={pack}
        label={pack.language ? langLabels[pack.language] : pack.id} locale={locale}
        activeId={activeId} progress={progressMap[pack.id]} disabled={disabled} actions={actions} />)}
    </ul>
  </>;
}

export interface OnnxModelFieldsetProps {
  readonly runtime: RuntimeAdapter;
  readonly locale: Locale;
  readonly prefs: OcrPreferences;
  readonly disabled: boolean;
  readonly onChange: (next: OcrPreferences['onnx_local']) => void;
  readonly onModelsChanged: () => Promise<void>;
}

function useOnnxModelState(runtime: RuntimeAdapter, failurePrefix: string) {
  const [status, setStatus] = useState<OcrOnnxStatus | null>(null);
  const [progressMap, setProgressMap] = useState<Readonly<Record<string, OcrModelProgressEvent>>>({});
  const [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    void runtime.ocrOnnxStatus().then((loaded) => {
      if (active) setStatus(loaded);
    }).catch((cause: unknown) => {
      if (active) setError(`${failurePrefix}${parseOcrError(cause).message}`);
    });
    void runtime.onOcrModelProgress((event) => {
      if (active) setProgressMap((prev) => ({ ...prev, [event.item_id]: event }));
    }, (cause) => {
      if (active) setError(`${failurePrefix}${parseOcrError(cause).message}`);
    }).then((dispose) => {
      if (active) unlisten = dispose; else dispose();
    }).catch((cause: unknown) => {
      if (active) setError(`${failurePrefix}${parseOcrError(cause).message}`);
    });
    return () => { active = false; unlisten?.(); };
  }, [runtime, failurePrefix]);

  return { status, setStatus, progressMap, setProgressMap, error, setError };
}

function actionToast(
  action: 'install' | 'delete',
  kind: OcrOnnxItemKind,
  text: (typeof onnxSettingsMessages)[Locale],
): (next: OcrOnnxStatus | null) => string {
  return (next) => {
    if (action === 'install') {
      return kind === 'runtime' && next?.runtime_restart_required ? text.restartRequiredToast : text.installedToast;
    }
    return kind === 'runtime' && next?.runtime_pending_delete ? text.pendingDeleteToast : text.deletedToast;
  };
}

export function OnnxModelFieldset({ runtime, locale, prefs, disabled, onChange, onModelsChanged }: OnnxModelFieldsetProps) {
  const text = onnxSettingsMessages[locale];
  const notify = useToast();
  const { status, setStatus, progressMap, setProgressMap, error, setError } = useOnnxModelState(runtime, text.failure);
  const [checking, setChecking] = useState(false);
  const [activeId, setActiveId] = useState<string | null>(null);

  async function runAction(
    id: string | null,
    task: () => Promise<OcrOnnxStatus | null>,
    toast: string | ((next: OcrOnnxStatus | null) => string),
  ) {
    setError(''); if (id) setActiveId(id); else setChecking(true);
    try {
      const next = await task();
      if (next) setStatus(next);
      if (id) await onModelsChanged();
      notify(typeof toast === 'function' ? toast(next) : toast);
    } catch (cause: unknown) {
      const parsed = parseOcrError(cause);
      if (parsed.code === 'cancelled') notify(text.cancelledToast);
      else setError(`${text.failure}${parsed.message}`);
    } finally { if (id) setActiveId(null); else setChecking(false); }
  }

  const actions: OnnxCardActions = {
    onDownload: (k, id) => void runAction(id, () => runtime.ocrOnnxDownload(k, id), actionToast('install', k, text)),
    onCancel: (id) => void runtime.ocrOnnxCancelDownload(id).catch((cause: unknown) => setError(`${text.failure}${parseOcrError(cause).message}`)),
    onImport: (k, id) => void runAction(id, () => runtime.ocrOnnxImportZip(k, id), actionToast('install', k, text)),
    onDelete: (k, id) => {
      setProgressMap((prev) => { const copy = { ...prev }; delete copy[id]; return copy; });
      void runAction(id, () => runtime.ocrOnnxDelete(k, id), actionToast('delete', k, text));
    },
  };
  const controlsDisabled = disabled || checking || activeId !== null;

  return <fieldset className="onnx-model-settings">
    <legend>{text.title}</legend>
    <p>{text.offlineHint}</p>
    <OnnxPrefsControls onnx={prefs.onnx_local} locale={locale} disabled={controlsDisabled} onChange={onChange} />
    <div className="actions">
      <Button disabled={controlsDisabled} onClick={() => void runAction(null, () => runtime.ocrOnnxCheckUpdates(), text.checkedToast)}>
        {checking ? text.checking : text.checkUpdates}
      </Button>
      {status?.manifest_version && <span className="ocr-status-badge">{text.manifestVersion}: v{status.manifest_version}</span>}
    </div>
    {status && <OnnxCatalogLists status={status} tier={prefs.onnx_local.tier} locale={locale}
      activeId={activeId} progressMap={progressMap} disabled={disabled || checking} actions={actions} />}
    {error && <p role="alert">{error}</p>}
  </fieldset>;
}
