import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import type { RuntimeAdapter } from './platform/runtime';
import type { ConjugationMode, ConjugationSpans, ConjugationTable } from './platform/conjugation';
import type { ConjugationText } from './conjugation-content';
import { Button } from './components/ui/button';

export function ColoringNotice({ table, mode, text }: {
  readonly table: ConjugationTable; readonly mode: ConjugationMode; readonly text: ConjugationText;
}) {
  if (mode === 'main') return null;
  if (table.cells.some((cell) => Object.values(cell.coloring).every((span) => span.ending === null))) return <p>{text.endingUnconfirmed}</p>;
  return null;
}

export function ColoringControls({ runtime, text, mode, onChange }: {
  readonly runtime: RuntimeAdapter; readonly text: ConjugationText; readonly mode: ConjugationMode;
  readonly onChange: (mode: ConjugationMode) => void;
}) {
  const [state, setState] = useState<'loading' | 'ready' | 'preview' | 'saving' | 'failed'>('loading');
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState('');
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let active = true;
    runtime.conjugationPreferences().then((value) => {
      if (!active) return;
      if (value) onChange(value.mode);
      setLoaded(true); setState(value ? 'ready' : 'preview');
    }).catch((reason: unknown) => { if (active) { setError(String(reason)); setState('failed'); } });
    return () => { active = false; };
  }, [runtime, attempt, onChange]);
  async function save(choice: ConjugationMode) {
    setState('saving'); setError('');
    try {
      const value = await runtime.conjugationPreferences({ mode: choice });
      onChange(value?.mode ?? choice); setState(value ? 'ready' : 'preview');
    } catch (reason) { setError(String(reason)); setState('failed'); }
  }
  return <section className="conjugation-coloring" aria-label={text.coloring}>
    <div className="conjugation-coloring-options"><span>{text.coloring}</span>
      <div className="segmented" role="group" aria-label={text.coloring}>{(['main', 'ending', 'verbal'] as const).map((choice) =>
      <Button key={choice} variant={mode === choice ? 'default' : 'ghost'} aria-pressed={mode === choice} disabled={!loaded || state === 'saving'}
        onClick={() => void save(choice)}>{text.modes[choice]}</Button>)}</div></div>
    <p aria-live="polite">{state === 'loading' || state === 'saving' ? text.preferencesLoading : state === 'preview' ? text.preferencesPreview : ''}</p>
    {error && <div role="alert">{text.preferencesFailed}: {error}{!loaded && <button type="button"
      onClick={() => { setError(''); setState('loading'); setAttempt((value) => value + 1); }}>{text.preferencesRetry}</button>}</div>}
  </section>;
}

function coloredRanges(spans: ConjugationSpans, mode: ConjugationMode) {
  if (mode === 'ending') return spans.ending ? [[...spans.ending, 'ending'] as const] : [];
  const ranges: [number, number, 'verbal' | 'ending'][] = [];
  const ending = spans.ending;
  for (const [start, end] of spans.verbal) {
    if (!ending || ending[0] < start || ending[1] > end) {
      ranges.push([start, end, 'verbal']); continue;
    }
    ranges.push([start, ending[0], 'verbal'], [...ending, 'ending'], [ending[1], end, 'verbal']);
  }
  return ranges.filter(([start, end]) => start < end);
}

export function ColoredExpression({ expression, spans, mode }: {
  readonly expression: string; readonly spans: ConjugationSpans | undefined; readonly mode: ConjugationMode;
}) {
  if (!spans || mode === 'main') return expression;
  const characters = [...expression], parts: ReactNode[] = [];
  let cursor = 0;
  for (const [start, end, part] of coloredRanges(spans, mode)) {
    parts.push(characters.slice(cursor, start).join(''));
    parts.push(<em className="conjugation-colored" data-mode={part} key={`${start}/${end}`}>{characters.slice(start, end).join('')}</em>);
    cursor = end;
  }
  parts.push(characters.slice(cursor).join(''));
  return parts;
}
