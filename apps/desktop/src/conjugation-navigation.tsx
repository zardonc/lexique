import { useEffect, useState } from 'react';
import type { Locale } from './content';
import { messages } from './content';
import { conjugationMessages } from './conjugation-content';
import { expressionMatches } from './platform/conjugation';
import type { ConjugationLookup } from './platform/conjugation';
import { dictionaryFailure } from './platform/dictionary';
import type { DictionaryFailure, DictionaryLookup } from './platform/dictionary';
import type { RuntimeAdapter } from './platform/runtime';
import { Button } from './components/ui/button';
import { dictionaryHtmlText } from './dictionary-html';

export interface ConjugationView {
  readonly key: string;
  readonly selected: string;
  readonly result?: ConjugationLookup | null;
  readonly dictionaryKey?: string;
  readonly dictionaryId?: string;
}
export interface DictionaryView {
  readonly result: DictionaryLookup;
  readonly ordinal: number;
  readonly query?: string;
  readonly conjugation?: ConjugationView;
}

export function useLookupNavigation(beforeLeave: (action: () => void) => void) {
  const [page, setPage] = useState(0);
  const [conjugation, setConjugation] = useState<ConjugationView>({ key: '', selected: '' });
  const [dictionary, setDictionary] = useState<DictionaryView>();
  const [dictionaryKey, setDictionaryKey] = useState('');
  const [dictionaryApproximate, setDictionaryApproximate] = useState(false);
  const [dictionaryRequest, setDictionaryRequest] = useState<{ readonly key: string }>();
  const [conjugationRequest, setConjugationRequest] = useState<{ readonly key: string }>();
  function open(next: number, update?: () => void) { beforeLeave(() => { if (next !== page) setDictionaryApproximate(false); setDictionary(undefined); setDictionaryRequest(undefined); setConjugationRequest(undefined); update?.(); setPage(next); }); }
  return { page, conjugation, dictionary, dictionaryKey, setDictionaryKey, dictionaryApproximate, setDictionaryApproximate, dictionaryRequest, conjugationRequest, setConjugation,
    searchDictionary: (key: string) => open(0, () => setDictionaryRequest({ key })),
    searchConjugation: (key: string) => open(1, () => { setConjugation({ key, selected: '' }); setConjugationRequest({ key }); }),
    changePage: (next: number) => open(next),
    beforeSearch: (action: () => void) => beforeLeave(() => { setDictionary(undefined); setDictionaryRequest(undefined); action(); }),
    openConjugation: (view: ConjugationView) => open(1, () => setConjugation(view)),
    openDictionary: (view: DictionaryView) => open(0, () => {
      const context = { ...conjugation, dictionaryId: view.result.dictionary_id ?? 'builtin-core', dictionaryKey: view.result.entries.find((entry) => entry.ordinal === view.ordinal)?.key };
      setConjugation(context); setDictionary({ ...view, conjugation: context });
    }),
    openDictionaryResult: (view: DictionaryView) => open(0, () => setDictionary(view)),
    openInput: (action: () => void) => open(5, action),
  };
}

function correspondingConjugation(previous: ConjugationView | undefined, dictionaryKey: string, dictionaryId?: string) {
  return previous?.result && expressionMatches(previous.selected, { query: dictionaryKey, match_kind: 'exact' })
    && (previous.dictionaryId ?? 'builtin-core') === (dictionaryId ?? 'builtin-core') ? previous : undefined;
}

export function DictionaryConjugation({ runtime, locale, dictionaryKey, dictionaryId, previous, posUnknown, onOpen }: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly dictionaryKey: string;
  readonly previous?: ConjugationView;
  readonly dictionaryId?: string;
  readonly posUnknown?: boolean;
  readonly onOpen: (view: ConjugationView) => void;
}) {
  const text = conjugationMessages[locale];
  const context = correspondingConjugation(previous, dictionaryKey, dictionaryId);
  const query = context?.result?.query ?? dictionaryKey;
  const [result, setResult] = useState<ConjugationLookup | null>();
  const [error, setError] = useState<DictionaryFailure>();
  useEffect(() => {
    let cancelled = false;
    setResult(undefined); setError(undefined);
    void runtime.lookupConjugation(query).then((value) => { if (!cancelled) setResult(value); })
      .catch((cause: unknown) => { if (!cancelled) setError(dictionaryFailure(cause)); });
    return () => { cancelled = true; };
  }, [runtime, query]);
  if (error) return <p role="alert">{text[error.code]} {error.message}</p>;
  if (result === undefined) return <p>{text.loading}</p>;
  if (result === null) return <p>{text.linksPreview}</p>;
  const candidates = result.tables.filter((table) => expressionMatches(table.lemma, { query: dictionaryKey, match_kind: 'exact' }));
  return <div className="conjugation-link">
    {posUnknown && <p>{text.dictionaryPosUnknown}</p>}
    {candidates.length === 0 && <p>{text.conjugationUnavailable}</p>}
    {candidates.length > 0 && <Button variant="outline" aria-label={`${text.dictionaryAction}: ${dictionaryKey}`} onClick={() => onOpen({
      key: context?.key ?? result.query, result, selected: candidates.length === 1 ? candidates[0].lemma : '', dictionaryKey, dictionaryId,
    })}>{text.dictionaryAction}</Button>}
  </div>;
}

function dictionaryKeys(lemma: string, preferred?: string) {
  return preferred && expressionMatches(preferred, { query: lemma, match_kind: 'exact' }) ? [preferred]
    : [...new Set([lemma, lemma.replaceAll('’', "'"), lemma.replaceAll("'", '’')])];
}

export function dictionaryVerb(entry: DictionaryLookup['entries'][number]) {
  return entry.core_senses?.length ? entry.core_senses.some((sense) => sense.pos === 'AUX' || sense.pos === 'VER')
    : entry.grammar.includes('v');
}

function dictionaryEntries(result: DictionaryLookup, lemma: string) {
  return result.entries.filter((entry) => expressionMatches(entry.key, { query: lemma, match_kind: 'exact' })
    && (dictionaryVerb(entry) || (entry.html !== undefined && entry.grammar.length === 0)));
}

function dictionaryPreview(entry: DictionaryLookup['entries'][number]) {
  if (entry.core_senses?.length) return entry.core_senses.slice(0, 2).map((sense) => `${sense.pos} · ${sense.meaning_zh}`).join(' / ');
  if (entry.html !== undefined) return dictionaryHtmlText(entry.html);
  return entry.senses.slice(0, 2).flatMap((sense) => [...sense.translations, ...sense.definitions]).join(' / ');
}

export function ConjugationDictionary({ runtime, locale, lemma, dictionaryKey, dictionaryId, onOpen }: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly lemma: string; readonly dictionaryKey?: string;
  readonly onOpen: (view: DictionaryView) => void;
  readonly dictionaryId?: string;
}) {
  const text = conjugationMessages[locale], dictionaryText = messages[locale].dictionary;
  const [results, setResults] = useState<readonly DictionaryLookup[] | null>();
  const [error, setError] = useState<DictionaryFailure>();
  useEffect(() => {
    let cancelled = false;
    setResults(undefined); setError(undefined);
    const keys = dictionaryKeys(lemma, dictionaryKey);
    void Promise.all(keys.map((key) => runtime.lookupDictionary(key, dictionaryId, 'exact-only')))
      .then((values) => { if (!cancelled) setResults(values.includes(null) ? null : values.filter((value) => value !== null)); })
      .catch((cause: unknown) => { if (!cancelled) setError(dictionaryFailure(cause)); });
    return () => { cancelled = true; };
  }, [runtime, lemma, dictionaryKey, dictionaryId]);
  if (error) return <p role="alert">{dictionaryText[error.code]} {error.message}</p>;
  if (results === undefined) return <p>{text.loading}</p>;
  if (results === null) return <p>{text.linksPreview}</p>;
  const candidates = [...new Map(results.flatMap((result) => dictionaryEntries(result, lemma)
    .map((entry) => [JSON.stringify([result.dictionary_id, entry.key, entry.ordinal]), { result, entry }] as const))).values()];
  return <div className="dictionary-link">
    {candidates.length === 0 && <p>{text.dictionaryUnavailable}</p>}
    {candidates.length > 1 && <p>{text.chooseDictionary}</p>}
    {candidates.some(({ entry }) => !dictionaryVerb(entry)) && <p>{text.dictionaryPosUnknown}</p>}
    {candidates.map(({ result, entry }) => <Button variant="outline" key={JSON.stringify([result.dictionary_id, entry.key, entry.ordinal])}
      aria-label={`${text.openDictionary}: ${entry.key}${candidates.length > 1 ? ` · ${dictionaryPreview(entry)}` : ''}`} onClick={() => onOpen({ result, ordinal: entry.ordinal })}>
      <span>{text.openDictionary}: <strong lang="fr">{entry.key}</strong></span>
      <span className="dictionary-link-ipa" lang="und">{(entry.core_senses?.length ? [entry.core_senses[0].ipa] : entry.pronunciations).join(' · ')}</span>
      <span className="dictionary-link-summary" lang={entry.core_senses?.length ? 'zh' : undefined}>{dictionaryPreview(entry)}</span>
    </Button>)}
  </div>;
}

interface LemmaLink { readonly lemma: string; readonly key: string; readonly unknownPos: boolean }
interface LemmaTargets { readonly links: readonly LemmaLink[]; readonly errors: readonly DictionaryFailure[] }
interface LemmaState extends LemmaTargets { readonly conjugation: ConjugationLookup | null; readonly hasMatches: boolean }

async function lemmaTargets(runtime: RuntimeAdapter, lemma: string, id: string): Promise<LemmaTargets> {
  const targets = await Promise.all(dictionaryKeys(lemma).map(async (key): Promise<LemmaTargets> => {
    try {
      const result = await runtime.lookupDictionary(key, id, 'exact-only');
      return { links: result ? dictionaryEntries(result, lemma).map((entry) => ({ lemma, key: entry.key, unknownPos: !dictionaryVerb(entry) })) : [], errors: [] };
    } catch (cause) { const error = dictionaryFailure(cause); return { links: [], errors: [{ ...error, message: `${key}: ${error.message}` }] }; }
  }));
  return { links: [...new Map(targets.flatMap((target) => target.links).map((link) => [link.key, link])).values()], errors: targets.flatMap((target) => target.errors) };
}

async function loadLemmas(runtime: RuntimeAdapter, conjugation: ConjugationLookup | null, id: string): Promise<LemmaState> {
  const matches = conjugation?.tables.filter((table) => !expressionMatches(table.lemma, { query: conjugation.query, match_kind: 'exact' })) ?? [];
  const targets = await Promise.all(matches.map((table) => lemmaTargets(runtime, table.lemma, id)));
  return { conjugation, hasMatches: matches.length > 0, links: targets.flatMap((target) => target.links).sort((a, b) => a.key.localeCompare(b.key, 'fr')),
    errors: targets.flatMap((target) => target.errors) };
}

export function DictionaryLemmas({ runtime, locale, query, dictionaryId, sourceVersion, onChoose }: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly query: string; readonly dictionaryId: string; readonly sourceVersion: string;
  readonly onChoose: (key: string, view: ConjugationView) => void;
}) {
  const text = conjugationMessages[locale], dictionaryText = messages[locale].dictionary;
  const [state, setState] = useState<LemmaState>(), [retry, setRetry] = useState(0);
  useEffect(() => {
    let cancelled = false;
    setState(undefined);
    void runtime.lookupConjugation(query).then(async (conjugation) => {
      if (cancelled) return;
      const value = await loadLemmas(runtime, conjugation, dictionaryId);
      if (!cancelled) setState(value);
    })
      .catch((cause: unknown) => { if (!cancelled) setState({ conjugation: null, hasMatches: false, links: [], errors: [dictionaryFailure(cause)] }); });
    return () => { cancelled = true; };
  }, [runtime, query, dictionaryId, sourceVersion, retry]);
  if (!state) return <p role="status">{text.lemmasLoading}</p>;
  if (!state.hasMatches && !state.errors.length) return null;
  return <section className="dictionary-lemmas" aria-label={text.lemmas}><h3>{text.lemmas}</h3>
    {state.errors.length > 0 && <div role="alert">{state.errors.map((error, index) => <p key={index}>{dictionaryText[error.code]} {error.message}</p>)}
      <button onClick={() => setRetry((value) => value + 1)}>{dictionaryText.retry}</button></div>}
    {state.hasMatches && !state.links.length && <p>{text.lemmaUnavailable}</p>}
    {state.links.length > 0 && <p>{text.chooseLemma}</p>}
    {state.links.some((link) => link.unknownPos) && <p>{text.dictionaryPosUnknown}</p>}
    {state.links.map((link) => <button type="button" key={`${link.lemma}:${link.key}`} onClick={() => onChoose(link.key, {
      key: query, result: state.conjugation, selected: link.lemma, dictionaryKey: link.key, dictionaryId,
    })}>{text.lookupLemma}<span lang="fr">{link.key}</span></button>)}
  </section>;
}
