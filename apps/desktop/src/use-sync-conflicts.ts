import { useEffect, useRef, useState } from 'react';
import type { RuntimeAdapter } from './platform/runtime';
import type { ConflictValue, SyncConflict } from './platform/sync-protocol';
import type { SyncController } from './use-sync';
import { errorMessage } from './platform/vocabulary';
import type { SyncExample } from './sync-conflict-content';

export function canMergeSyncValue(value: ConflictValue | null) { return !!value && ['vocabulary', 'grammar', 'grammar_card'].includes(value.kind); }

export function useSyncConflicts(runtime: RuntimeAdapter, sync: SyncController) {
  const [items, setItems] = useState<readonly SyncConflict[]>([]), [selected, setSelected] = useState<SyncConflict | null>(null);
  const [draft, setDraft] = useState<ConflictValue | null>(null), [loading, setLoading] = useState(false), [error, setError] = useState('');
  const [retry, setRetry] = useState(0), [resolved, setResolved] = useState(false), [failed, setFailed] = useState(false);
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
  function clear() { active.current = null; setSelected(null); setDraft(null); setFailed(false); }
  function open(conflict: SyncConflict) { active.current = conflict; setSelected(conflict); setDraft(conflict.branch_a.value); setResolved(false); setFailed(false); }
  async function resolve(result: { readonly selected_op_id: string } | { readonly result: ConflictValue }) {
    const conflict = active.current;
    if (!conflict) return false;
    const response = await sync.run({ action: 'resolve', conflict_id: conflict.conflict_id, ...result });
    if (!response) { setFailed(true); return false; }
    clear(); setResolved(true); setRetry((value) => value + 1); return true;
  }
  const current = items.find((item) => item.conflict_id === selected?.conflict_id);
  const stale = !!selected && !loading && JSON.stringify(current) !== JSON.stringify(selected);
  const dirty = !!selected && JSON.stringify(draft) !== JSON.stringify(selected.branch_a.value);
  function addExample(example: SyncExample) {
    if (draft?.kind !== 'vocabulary' || draft.value.more_examples.length >= 100) return;
    setDraft({ ...draft, value: { ...draft.value, more_examples: [...draft.value.more_examples, example] } });
  }
  return { items, selected, draft, loading, error, resolved, failed, stale, dirty, canAddExamples: draft?.kind === 'vocabulary', busy: sync.busy, clear, open,
    change: (value: ConflictValue) => { setDraft(value); setFailed(false); }, addExample,
    reload: () => { clear(); setRetry((value) => value + 1); },
    selectBranch: (branch: SyncConflict['branch_a']) => resolve({ selected_op_id: branch.op_ids[0] }),
    save: () => !stale && canMergeSyncValue(draft) && draft ? resolve({ result: draft }) : Promise.resolve(false) };
}
export type SyncConflictEditor = ReturnType<typeof useSyncConflicts>;
