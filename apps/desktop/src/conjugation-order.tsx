import { useEffect, useState } from 'react';
import type { RuntimeAdapter } from './platform/runtime';
import { defaultConjugationOrder } from './platform/conjugation';
import type { ConjugationOrder, ConjugationTense } from './platform/conjugation';
import { conjugationTitles } from './conjugation-table';
import type { ConjugationText } from './conjugation-content';
import { Button } from './components/ui/button';
import { ArrowUp, ArrowDown, RotateCcw } from 'lucide-react';

type OrderState = 'loading' | 'ready' | 'preview' | 'saving' | 'saved' | 'failed';
function orderFeedback(state: OrderState, text: ConjugationText): string {
  return { loading: text.orderLoading, saving: text.orderLoading, preview: text.orderPreview,
    saved: text.orderSaved, ready: '', failed: '' }[state];
}

export function OrderControls({ runtime, text, order, onChange }: {
  readonly runtime: RuntimeAdapter; readonly text: ConjugationText; readonly order: ConjugationOrder;
  readonly onChange: (order: ConjugationOrder) => void;
}) {
  const [state, setState] = useState<OrderState>('loading');
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState('');
  const [attempt, setAttempt] = useState(0);
  const saving = state === 'saving', disabled = !loaded || saving;
  useEffect(() => {
    let active = true;
    runtime.conjugationBlockOrder().then((value) => {
      if (!active) return;
      if (value) onChange(value);
      setLoaded(true); setState(value ? 'ready' : 'preview');
    }).catch((reason: unknown) => { if (active) { setError(String(reason)); setState('failed'); } });
    return () => { active = false; };
  }, [runtime, attempt, onChange]);
  async function save(next: ConjugationOrder) {
    if (!loaded || state === 'saving') return;
    setState('saving'); setError('');
    try {
      const value = await runtime.conjugationBlockOrder(next);
      onChange(value ?? next); setState(value ? 'saved' : 'preview');
    } catch (reason) { setError(String(reason)); setState('failed'); }
  }
  function move(selected: ConjugationTense, direction: -1 | 1) {
    const index = order.indexOf(selected);
    if (index + direction < 0 || index + direction >= order.length) return;
    const next = [...order]; next.splice(index, 1); next.splice(index + direction, 0, selected);
    void save(next);
  }
  return <section className="conjugation-order" aria-label={text.blockOrder} aria-busy={saving}>
    <details><summary>{text.blockOrder}</summary><div className="conjugation-order-panel">
      <Button variant="outline" disabled={!loaded} aria-disabled={disabled} onClick={() => void save(defaultConjugationOrder)}><RotateCcw size={16} aria-hidden="true" />{text.resetOrder}</Button>
      <ol aria-label={text.blockOrder}>{order.map((code, position) => <li key={code} data-order-tense={code}>
        <span lang="fr">{conjugationTitles[code]}</span><div className="actions">
          <Button variant="ghost" size="icon" aria-label={`${text.moveEarlier}: ${conjugationTitles[code]}`} disabled={!loaded || position === 0} aria-disabled={disabled || position === 0} onClick={() => move(code, -1)}><ArrowUp size={16} aria-hidden="true" /></Button>
          <Button variant="ghost" size="icon" aria-label={`${text.moveLater}: ${conjugationTitles[code]}`} disabled={!loaded || position === order.length - 1} aria-disabled={disabled || position === order.length - 1} onClick={() => move(code, 1)}><ArrowDown size={16} aria-hidden="true" /></Button>
        </div></li>)}</ol>
    </div></details>
    <p aria-live="polite">{orderFeedback(state, text)}</p>
    {error && <div role="alert">{text.orderFailed}: {error}{!loaded && <button type="button"
      onClick={() => { setError(''); setState('loading'); setAttempt((value) => value + 1); }}>{text.orderRetry}</button>}</div>}
  </section>;
}
