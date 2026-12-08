import { useEffect, useRef, useState } from 'react';
import type { RuntimeAdapter } from './platform/runtime';
import type { ConflictValue, SyncConflict } from './platform/sync-protocol';
import type { SyncController } from './use-sync';
import { errorMessage } from './platform/vocabulary';
import type { SyncExample } from './sync-conflict-content';

export function canMergeSyncValue(value: ConflictValue | null) { return !!value && ['vocabulary', 'grammar', 'grammar_card'].includes(value.kind); }
function deletionConflict(conflict: SyncConflict | null) { return conflict?.branch_a.value.kind === 'deleted' || conflict?.branch_b.value.kind === 'deleted'; }

export function useSyncConflicts(runtime: RuntimeAdapter, sync: SyncController) {
  const [items, setItems] = useState<readonly SyncConflict[]>([]), [selected, setSelected] = useState<SyncConflict | null>(null);
  const [draft, setDraft] = useState<ConflictValue | null>(null), [loading, setLoading] = useState(false), [error, setError] = useState('');
  const [retry, setRetry] = useState(0), [resolved, setResolved] = useState(false);
  const active = useRef<SyncConflict | null>(null);
  useEffect(() => {
    if (!sync.view?.conflicts) { setItems([]); setLoading(false); return; }
    let disposed = false; setLoading(true); setError('');
    void runtime.syncAction({ action: 'conflicts' }).then((response) => {
      if (response.kind !== 'conflicts') throw new Error('Unexpected conflict response');
      if (!disposed) setItems(response.data);
    }).catch((cause: unknown) => { if (!disposed) setError(errorMessage(cause)); }).finally(() => { if (!disposed) setLoading(false); });
    return () => { disposed = true; };
  }, [runtime, sync.view?.conflicts, sync.version, retry]);
  function clear() { active.current = null; setSelected(null); setDraft(null); }
  function open(conflict: SyncConflict) { active.current = conflict; setSelected(conflict); setDraft(deletionConflict(conflict) ? null : conflict.branch_a.value); setResolved(false); }
  async function resolve(result: { readonly selected_op_id: string } | { readonly result: ConflictValue }) {
    const conflict = active.current;
    if (!conflict) return false;
    if (deletionConflict(conflict) && (!('selected_op_id' in result) || ![conflict.branch_a, conflict.branch_b].some((branch) => branch.value.kind === 'deleted' && branch.op_ids.includes(result.selected_op_id)))) return false;
    const response = await sync.run({ action: 'resolve', conflict_id: conflict.conflict_id, ...result });
    if (!response) return false;
    clear(); setResolved(true); setRetry((value) => value + 1); return true;
  }
  const current = items.find((item) => item.conflict_id === selected?.conflict_id);
  const stale = !!selected && !loading && JSON.stringify(current) !== JSON.stringify(selected);
  const deletion = deletionConflict(selected);
  const dirty = !!selected && !deletion && JSON.stringify(draft) !== JSON.stringify(selected.branch_a.value);
  function canSelectBranch(branch: SyncConflict['branch_a']) { return !sync.busy && !stale && !dirty && (!deletion || branch.value.kind === 'deleted'); }
  function addExample(example: SyncExample) {
    if (draft?.kind !== 'vocabulary' || draft.value.more_examples.length >= 100) return;
    setDraft({ ...draft, value: { ...draft.value, more_examples: [...draft.value.more_examples, example] } });
  }
  return { items, selected, draft, loading, error, resolved, stale, dirty, deletion, canSelectBranch,
    canMergeBranch: (branch: SyncConflict['branch_a']) => !deletion && canMergeSyncValue(branch.value),
    canAddExamples: !deletion && draft?.kind === 'vocabulary', busy: sync.busy, clear, open,
    change: (value: ConflictValue) => { if (!deletion) setDraft(value); }, addExample,
    reload: () => { clear(); setRetry((value) => value + 1); },
    selectBranch: (branch: SyncConflict['branch_a']) => canSelectBranch(branch) ? resolve({ selected_op_id: branch.op_ids[0] }) : Promise.resolve(false),
    save: () => !deletion && !stale && canMergeSyncValue(draft) && draft ? resolve({ result: draft }) : Promise.resolve(false) };
}
export type SyncConflictEditor = ReturnType<typeof useSyncConflicts>;
