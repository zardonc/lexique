import { useState } from 'react';
import { Button } from './components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from './components/ui/dialog';
import type { Locale } from './content';
import type { SyncController } from './use-sync';
import { syncDate } from './sync-content';

const messages = {
  en: { title: 'Linked sync replicas', hint: 'Offline replicas stay active until you explicitly retire them.', current: 'This replica', active: 'Active', retired: 'Retired',
    unknown: 'No confirmation yet', latest: 'Latest confirmation', retire: 'Retire replica', confirmTitle: 'Confirm replica retirement', confirm: 'Confirm retirement', cancel: 'Cancel',
    warning: 'Retiring this replica advances the membership epoch. Older v1 clients require an upgrade and will stop synchronizing until upgraded. Local learning is kept.', agree: 'I understand the required upgrade.', epoch: 'Epoch' },
  zh: { title: '已关联同步副本', hint: '离线副本会保持活跃，只有您明确操作才会退役。', current: '当前副本', active: '活跃', retired: '已退役',
    unknown: '尚无确认', latest: '最近确认', retire: '退役副本', confirmTitle: '确认退役副本', confirm: '确认退役', cancel: '取消',
    warning: '退役会推进成员 epoch。旧版 v1 客户端需要升级，升级前将停止同步。本机学习数据会保留。', agree: '我已了解旧客户端需要升级。', epoch: 'Epoch' },
  fr: { title: 'Répliques de synchronisation liées', hint: 'Les répliques hors ligne restent actives jusqu’à leur retrait explicite.', current: 'Cette réplique', active: 'Active', retired: 'Retirée',
    unknown: 'Aucune confirmation', latest: 'Dernière confirmation', retire: 'Retirer la réplique', confirmTitle: 'Confirmer le retrait de la réplique', confirm: 'Confirmer le retrait', cancel: 'Annuler',
    warning: 'Le retrait avance l’époque des membres. Les anciens clients v1 doivent être mis à jour et arrêtent de synchroniser jusque-là. Les données locales sont conservées.', agree: 'Je comprends la mise à jour requise.', epoch: 'Époque' },
};

export function ReplicaRoster({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = messages[locale], view = sync.view, [selected, setSelected] = useState<string | null>(null), [agreed, setAgreed] = useState(false);
  if (!view || !view.folder_id) return null;
  const disabled = sync.busy || view.cleanup_pending || ['replica_retired', 'membership_changed', 'upgrade_required'].includes(view.state);
  async function confirm() {
    if (!selected || !agreed) return;
    const result = await sync.run({ action: 'retire_replica', replica_id: selected, confirmed: true });
    if (result?.kind === 'status') setSelected(null);
  }
  return <section className="sync-card" aria-label={text.title}>
    <h4>{text.title}</h4><p>{text.hint}</p><p>{text.epoch}: {view.epoch}</p>
    <ul>{view.replicas.map((replica) => <li key={replica.replica_id}>
      <code>{replica.replica_id}</code> · {replica.platform ?? text.unknown} · {replica.active ? text.active : text.retired}
      {replica.replica_id === view.replica_id && <span> · {text.current}</span>}
      <p>{text.latest}: {replica.last_sync_at ? syncDate(replica.last_sync_at, locale) : text.unknown}</p>
      {replica.active && replica.replica_id !== view.replica_id && <Button variant="outline" disabled={disabled}
        onClick={() => { setSelected(replica.replica_id); setAgreed(false); }}>{text.retire}</Button>}
    </li>)}</ul>
    <Dialog open={selected !== null} onOpenChange={(open) => { if (!open && !sync.busy) setSelected(null); }}>
      <DialogContent><DialogTitle>{text.confirmTitle}</DialogTitle><DialogDescription>{text.warning}</DialogDescription>
        <code>{selected}</code><label className="checkbox-field"><input type="checkbox" checked={agreed} disabled={sync.busy}
          onChange={(event) => setAgreed(event.target.checked)} />{text.agree}</label>
        {sync.error && <p role="alert">{sync.error}</p>}
        <div className="actions"><Button variant="outline" disabled={sync.busy} onClick={() => setSelected(null)}>{text.cancel}</Button>
          <Button disabled={disabled || !agreed} onClick={() => { void confirm(); }}>{text.confirm}</Button></div>
      </DialogContent>
    </Dialog>
  </section>;
}
