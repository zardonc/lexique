import { Button } from './components/ui/button';
import type { Locale } from './content';
import type { SyncConflict } from './platform/sync-protocol';
import type { SyncController } from './use-sync';
import type { SyncConflictEditor } from './use-sync-conflicts';
import { canMergeSyncValue } from './use-sync-conflicts';
import { syncMessages } from './sync-content';
import { SyncConflictContent } from './sync-conflict-content';
import { SyncConflictMerge } from './sync-conflict-merge';
import type { RuntimeAdapter } from './platform/runtime';
import { SyncRatingHistory, useSyncCardHistory } from './sync-card-history';
import type { SyncCardHistory } from './platform/sync-protocol';

export function syncConflictTitle(conflict: SyncConflict) {
  const value = conflict.branch_a.value.kind === 'deleted' ? conflict.branch_b.value : conflict.branch_a.value;
  if (value.kind === 'vocabulary') return value.value.headword;
  if (value.kind === 'grammar') return value.value.title;
  if (value.kind === 'grammar_card') return value.value.question;
  if (value.kind === 'category') return value.value.name;
  return conflict.entity.sync_id.slice(0, 8);
}

function ConflictBranchPanel({ editor, branch, locale, ordinal, history, card }: {
  readonly editor: SyncConflictEditor; readonly branch: SyncConflict['branch_a']; readonly locale: Locale; readonly ordinal: number;
  readonly history: readonly SyncCardHistory[] | undefined; readonly card: boolean;
}) {
  const text = syncMessages[locale], disabled = editor.busy || editor.stale;
  return <section aria-label={`${text.branch} ${ordinal}`}><h4>{text.branch} {ordinal}</h4>
    <SyncConflictContent value={branch.value} locale={locale} onExample={editor.canAddExamples ? editor.addExample : undefined} />
    {card && <><h4>{text.history}</h4>{history ? <SyncRatingHistory history={history.filter((item) => branch.op_ids.includes(item.payload.op_id))} locale={locale} /> : <p>{text.loading}</p>}</>}
    <div className="actions"><Button variant="outline" type="button" disabled={!editor.canSelectBranch(branch) || (card && !history)} onClick={() => { void editor.selectBranch(branch); }}>{branch.value.kind === 'deleted' ? text.confirmDeletion : text.chooseBranch}</Button>
      {editor.canMergeBranch(branch) && <Button variant="outline" type="button" disabled={disabled || editor.dirty} onClick={() => editor.change(branch.value)}>{text.useForMerge}</Button>}</div>
  </section>;
}

function ConflictMergeForm({ editor, locale }: { readonly editor: SyncConflictEditor; readonly locale: Locale }) {
  const text = syncMessages[locale];
  if (!editor.draft || !canMergeSyncValue(editor.draft)) return null;
  return <form onSubmit={(event) => { event.preventDefault(); void editor.save(); }}>
    <fieldset disabled={editor.busy || editor.stale}><legend>{text.merged}</legend><SyncConflictMerge draft={editor.draft} locale={locale} onChange={editor.change} />
      <Button type="submit">{text.saveMerge}</Button></fieldset>
  </form>;
}

function ConflictCompare({ runtime, editor, locale }: { readonly runtime: RuntimeAdapter; readonly editor: SyncConflictEditor; readonly locale: Locale }) {
  const text = syncMessages[locale], conflict = editor.selected;
  const { history, error } = useSyncCardHistory(runtime, conflict);
  if (!conflict) return null;
  return <><h3>{text.compare}</h3>{conflict.base && <details><summary>{text.base}</summary><SyncConflictContent value={conflict.base} locale={locale} /></details>}
    {error && <p role="alert">{error}</p>}
    <div className="sync-compare">{[conflict.branch_a, conflict.branch_b].map((branch, index) => <ConflictBranchPanel key={branch.op_ids[0]} editor={editor} branch={branch} ordinal={index + 1} locale={locale} history={history} card={conflict.conflict_kind === 'card_progress'} />)}</div>
    {history && <details><summary>{text.history}</summary><SyncRatingHistory history={history} locale={locale} /></details>}
    <ConflictMergeForm editor={editor} locale={locale} />
  </>;
}

export function SyncConflicts({ runtime, editor, sync, locale, beforeChange }: {
  readonly runtime: RuntimeAdapter; readonly editor: SyncConflictEditor; readonly sync: SyncController; readonly locale: Locale; readonly beforeChange: (action: () => void) => void;
}) {
  const text = syncMessages[locale];
  return <section className="sync-conflicts" aria-label={text.conflicts}>
    <Button variant="outline" type="button" disabled={editor.busy} onClick={() => beforeChange(editor.reload)}>{text.retry}</Button>
    {editor.loading && <p aria-live="polite">{text.loading}</p>}{editor.error && <p role="alert">{editor.error}</p>}
    {editor.resolved && <p role="status">{text.resolved}</p>}{!editor.loading && editor.items.length === 0 && <p>{text.noConflicts}</p>}
    <ul className="sync-conflict-list">{editor.items.map((conflict) => <li key={conflict.conflict_id}><Button variant="outline" type="button" aria-pressed={editor.selected?.conflict_id === conflict.conflict_id}
      disabled={editor.busy} onClick={() => beforeChange(() => editor.open(conflict))}>{syncConflictTitle(conflict)} · {conflict.conflict_id}</Button></li>)}</ul>
    {editor.stale && <p role="alert">{text.stale}</p>}
    {sync.error && <p role="alert">{text.resolveError}: {sync.error}</p>}
    <ConflictCompare runtime={runtime} editor={editor} locale={locale} />
  </section>;
}
