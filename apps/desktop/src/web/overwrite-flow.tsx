import { useState } from 'react';
import { Dialog, DialogContent, DialogTitle } from '../components/ui/dialog';
import { Button } from '../components/ui/button';
import type { WebRuntimeAdapter } from './runtime';

export const backupText = {
  en: { title: 'Backup and restore', download: 'Download JSON backup', import: 'Restore JSON or desktop backup', replace: 'Replace this library?',
    counts: 'Vocabulary / grammar / cards / categories', pending: 'Pending operations', backup: 'Download backup and continue',
    saved: 'I saved the downloaded backup — continue', acknowledge: 'I understand that this replaces my library without a completed backup',
    overwrite: 'Overwrite without backup', cancel: 'Cancel', restore: 'Restore', done: 'Library restored' },
  zh: { title: '备份与恢复', download: '下载 JSON 备份', import: '恢复 JSON 或桌面备份', replace: '覆盖当前学习库？',
    counts: '生词 / 语法 / 卡片 / 分类', pending: '待同步操作', backup: '下载备份并继续', saved: '已保存下载的备份，继续',
    acknowledge: '我理解这会在没有完成备份的情况下覆盖学习库', overwrite: '不备份直接覆盖', cancel: '取消', restore: '恢复', done: '学习库已恢复' },
  fr: { title: 'Sauvegarde et restauration', download: 'Télécharger la sauvegarde JSON', import: 'Restaurer JSON ou une sauvegarde de bureau',
    replace: 'Remplacer cette bibliothèque ?', counts: 'Mots / grammaire / cartes / catégories', pending: 'Opérations en attente',
    backup: 'Télécharger puis continuer', saved: 'J’ai enregistré la sauvegarde — continuer',
    acknowledge: 'Je comprends que ma bibliothèque sera remplacée sans sauvegarde terminée', overwrite: 'Remplacer sans sauvegarde',
    cancel: 'Annuler', restore: 'Restaurer', done: 'Bibliothèque restaurée' },
};
export async function downloadBackup(host: WebRuntimeAdapter) {
  const snapshot = await host.exportSnapshot(), url = URL.createObjectURL(new Blob([JSON.stringify(snapshot)], { type: 'application/json' }));
  const link = document.createElement('a'); link.href = url; link.download = `lexique-learning-${new Date().toISOString().slice(0, 10)}.json`;
  document.body.append(link); link.click(); link.remove(); window.setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
export interface Replacement {
  readonly counts: Awaited<ReturnType<WebRuntimeAdapter['replacementCounts']>>;
  readonly run: (revision: number) => Promise<void>;
  readonly title?: string;
  readonly action?: string;
  readonly acknowledge?: string;
}
/** Shared replacement flow for restore, account switching and replica re-pairing. */
export function OverwriteFlow({ host, replacement, locale, close }: { readonly host: WebRuntimeAdapter; readonly replacement: Replacement;
  readonly locale: keyof typeof backupText; readonly close: () => void }) {
  const [acknowledged, setAcknowledged] = useState(false), [downloaded, setDownloaded] = useState(false), [busy, setBusy] = useState(false), [error, setError] = useState('');
  const original = backupText[locale], text = { ...original, replace: replacement.title ?? original.replace, overwrite: replacement.action ?? original.overwrite,
    acknowledge: replacement.acknowledge ?? original.acknowledge }, counts = replacement.counts;
  async function download() {
    setBusy(true); setError('');
    try { const current = await host.replacementCounts(); if (current.revision !== counts.revision) throw new Error('Library changed. Cancel and prepare again.');
      await downloadBackup(host); setDownloaded(true); }
    catch (cause) { setError(String(cause)); } finally { setBusy(false); }
  }
  async function replace() {
    setBusy(true); setError('');
    try { await replacement.run(counts.revision); close(); }
    catch (cause) { setError(String(cause)); } finally { setBusy(false); }
  }
  return <Dialog open onOpenChange={(open) => { if (!open && !busy) close(); }}><DialogContent>
    <DialogTitle>{text.replace}</DialogTitle><p>{text.counts}: {counts.vocabulary} / {counts.grammar} / {counts.cards} / {counts.categories}</p>
    <p>{text.pending}: {counts.pending}</p><div className="actions">
      <Button disabled={busy} onClick={() => { void download(); }}>{text.backup}</Button>
      {downloaded && <Button disabled={busy} onClick={() => { void replace(); }}>{text.saved}</Button>}
    </div><label><input type="checkbox" checked={acknowledged} disabled={busy} onChange={(event) => setAcknowledged(event.target.checked)} />{text.acknowledge}</label>
    <div className="actions"><Button disabled={busy || !acknowledged} onClick={() => { void replace(); }}>{text.overwrite}</Button>
      <Button disabled={busy} onClick={close}>{text.cancel}</Button></div>{error && <p role="alert">{error}</p>}
  </DialogContent></Dialog>;
}
