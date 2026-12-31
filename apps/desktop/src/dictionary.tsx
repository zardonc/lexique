import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';
import type { Locale, Messages } from './content';
import { dictionaryFailure } from './platform/dictionary';
import type { DictionaryFailure, DictionaryLookup, DictionarySense, DictionaryCatalog } from './platform/dictionary';
import type { RuntimeAdapter } from './platform/runtime';
import type { NotebookText } from './notebook-content';
import { errorMessage, snapshotFromLookup } from './platform/vocabulary';
import type { VocabularyRecord, VocabularySnapshot } from './platform/vocabulary';
import { SpeechButton } from './speech-button';
import { DictionaryConjugation, DictionaryLemmas, dictionaryVerb } from './conjugation-navigation';
import type { ConjugationView, DictionaryView } from './conjugation-navigation';
import { DictionaryHtml } from './dictionary-html';
import { useDictionaryTabs } from './use-dictionary-tabs';
import { expressionMatches } from './platform/conjugation';
import { CoreSenseContent } from './core-sense';
import { Bookmark, TextSelect } from 'lucide-react';
import { Button } from './components/ui/button';
import { InformationDialog } from './components/ui/information-dialog';
import { FrequencyBadge, FrequencyDetails, FrequencyState, useFrequency } from './frequency';
import { CefrRecordBadge } from './cefr';
import { RecentLookups, useRecentLookups } from './recent-lookups';

interface DictionaryNavigation {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly previous?: ConjugationView;
  readonly onOpen: (view: ConjugationView) => void;
}

function Senses({ senses }: { readonly senses: readonly DictionarySense[] }) {
  return <ol className="dictionary-senses">{senses.map((sense, index) => <li key={index}>
    {sense.translations.map((translation, item) => <p key={`t${item}`} lang="zh">{translation}</p>)}
    {sense.definitions.map((definition, item) => <p key={`d${item}`} lang="fr">{definition}</p>)}
    {sense.senses.length > 0 && <Senses senses={sense.senses} />}
  </li>)}</ol>;
}

function linkedVerb(entry: DictionaryLookup['entries'][number], result: DictionaryLookup, previous?: ConjugationView) {
  if (dictionaryVerb(entry)) return true;
  return entry.html !== undefined && (previous?.dictionaryId ?? 'builtin') === (result.dictionary_id ?? 'builtin')
    && (previous?.result?.tables.some((table) => table.lemma === previous.selected && expressionMatches(table.lemma, { query: entry.key, match_kind: 'exact' })) ?? false);
}

function DictionaryGrammar({ entry, compact }: { readonly entry: DictionaryLookup['entries'][number]; readonly compact: boolean }) {
  const core = compact ? entry.core_senses?.[0] : undefined;
  return <p className="dictionary-grammar"><span className="ipa">{core?.ipa ?? entry.pronunciations.join(' · ')}</span> {core?.pos ?? entry.grammar.join(' · ')}</p>;
}

export function DictionaryResults({ result, text, runtime, navigation, metadata = true, title, compact = false }: {
  readonly result: DictionaryLookup; readonly text: Messages['dictionary'];
  readonly runtime?: RuntimeAdapter;
  readonly navigation?: DictionaryNavigation; readonly metadata?: boolean;
  readonly title?: string;
  readonly compact?: boolean;
}) {
  return <>
    {compact && result.match_kind === 'approximate' && <p role="status">{text.approximate}</p>}
    {result.entries.map((entry) => <article className="dictionary-entry" key={entry.ordinal} data-ordinal={entry.ordinal}>
      <h3 lang="fr" tabIndex={-1}>{entry.key}</h3>
      <DictionaryGrammar entry={entry} compact={compact} />
      {entry.core_senses?.length ? entry.core_senses.map((sense) => <CoreSenseContent key={sense.sense_id} sense={sense} content={result.core_content?.find((content) => content.sense_id === sense.sense_id)} text={text.core} runtime={runtime ?? navigation?.runtime} compact={compact} />)
        : entry.html === undefined ? <Senses senses={entry.senses} /> : <DictionaryHtml html={entry.html} title={result.source.title} />}
    </article>)}
    {title && <h3>{title}</h3>}
    <p role="status">{result.entries.length === 0 ? text.noMatch : `${text.records}: ${result.entries.length}`}</p>
    {metadata && <DictionaryMetadata result={result} text={text} navigation={navigation} />}
  </>;
}

function DictionaryMetadata({ result, text, navigation }: {
  readonly result: DictionaryLookup; readonly text: Messages['dictionary']; readonly navigation?: DictionaryNavigation;
}) {
  return <><footer className="dictionary-source">
      <p>{text.source}: {result.source.title} · {result.source.version}</p>
      <InformationDialog title={`${text.source}: ${result.source.title}`} closeLabel={text.close}>
        <p>{result.source.attribution ?? text.unknown} · {result.source.license ?? text.unknown}</p>
        <p>{result.source.source_url ?? text.unknown}</p><p>{result.source.license_url ?? text.unknown}</p>
      </InformationDialog>
    </footer>
    {navigation && result.entries.filter((entry) => linkedVerb(entry, result, navigation.previous))
      .filter((entry, index, entries) => entries.findIndex((candidate) => candidate.key === entry.key) === index).map((entry) =>
      <section key={entry.ordinal} className="dictionary-conjugation" data-ordinal={entry.ordinal}>
      <p lang="fr">{entry.key} · {entry.grammar.join(' · ')}</p>
      <DictionaryConjugation runtime={navigation.runtime} locale={navigation.locale}
        dictionaryKey={entry.key} dictionaryId={result.dictionary_id} previous={navigation.previous} posUnknown={!dictionaryVerb(entry)} onOpen={navigation.onOpen} /></section>)}
  </>;
}

function Collection({ result, runtime, text, version, onCollect, onOpen, onExcerpt, children, aside, recent }: {
  readonly result: DictionaryLookup; readonly runtime: RuntimeAdapter; readonly text: NotebookText;
  readonly version: number; readonly onCollect: (result: DictionaryLookup) => void;
  readonly onOpen: (record: VocabularyRecord) => void; readonly onExcerpt: (result: DictionaryLookup, record: VocabularyRecord | null) => void;
  readonly children: ReactNode; readonly aside: ReactNode; readonly recent: ReactNode;
}) {
  const [record, setRecord] = useState<VocabularyRecord | null>();
  const [error, setError] = useState('');
  const [retry, setRetry] = useState(0);
  const headword = result.entries[0]?.key;
  const keys = useMemo(() => headword ? [headword] : [], [headword]);
  const digest = useMemo(() => result.entries.length ? snapshotFromLookup(result).digest : [], [result]);
  const frequency = useFrequency(runtime, keys);
  const frequencyEntry = frequency.lookup?.entries.find((entry) => entry.key === headword);
  useEffect(() => {
    let cancelled = false;
    setRecord(undefined); setError('');
    if (headword) void runtime.findVocabulary(headword).then((value) => {
      if (!cancelled) setRecord(value);
    }).catch((cause: unknown) => { if (!cancelled) setError(errorMessage(cause)); });
    return () => { cancelled = true; };
  }, [runtime, headword, version, retry]);
  if (!headword) return <div className="lookup-layout"><div className="lookup-reading">{children}</div><aside className="lookup-aside">{aside}{recent}</aside></div>;
  return <div className="lookup-layout"><div className="lookup-reading">
    <div className="lookup-actions"><SpeechButton key={headword} word={headword} runtime={runtime} text={text} />
      {!record && <Button variant="ghost" size="icon" aria-label={text.collect} title={text.collect} disabled={record === undefined} onClick={() => onCollect(result)}><Bookmark size={18} aria-hidden="true" /></Button>}
      <Button variant="ghost" size="icon" aria-label={text.excerpt} title={text.excerpt} disabled={record === undefined || !!error} onClick={() => onExcerpt(result, record ?? null)}><TextSelect size={18} aria-hidden="true" /></Button>
      <FrequencyBadge entry={frequencyEntry} text={text.frequency} />
      <CefrRecordBadge headword={headword} digest={digest} runtime={runtime} text={text.core} />
    </div><FrequencyState state={frequency} text={text.frequency} />
    {children}
    {frequency.lookup && frequencyEntry && <FrequencyDetails lookup={frequency.lookup} entry={frequencyEntry} text={text.frequency} />}</div>
    <aside className="lookup-aside">{aside}
    {error ? <p role="alert">{text.readError}: {error} <Button variant="outline" onClick={() => setRetry((value) => value + 1)}>{text.retry}</Button></p>
      : record ? <p role="status">{text.existing} <Button variant="outline" onClick={() => onOpen(record)}>{text.view}</Button></p>
        : null}{recent}</aside></div>;
}

export function RecordOriginal({ reference, runtime, text, title }: {
  readonly reference: NonNullable<VocabularySnapshot['reference']>; readonly runtime: RuntimeAdapter; readonly text: Messages['dictionary']; readonly title: string;
}) {
  const [result, setResult] = useState<DictionaryLookup | null>();
  const [error, setError] = useState<DictionaryFailure>();
  useEffect(() => {
    let cancelled = false;
    setResult(undefined); setError(undefined);
    void runtime.lookupDictionary(reference.lookup_key, reference.dictionary_id ?? 'builtin', 'exact-only').then((value) => { if (!cancelled) setResult(value); })
      .catch((cause: unknown) => { if (!cancelled) setError(dictionaryFailure(cause)); });
    return () => { cancelled = true; };
  }, [runtime, reference.lookup_key, reference.dictionary_id]);
  return <section className="dictionary-original" aria-label={title}><h3>{title}</h3>
    {error && <p role="alert">{text[error.code]} {error.message}</p>}
    {result === undefined && !error && <p role="status">{text.loading}</p>}
    {result === null && <p role="status">{text.preview}</p>}
    {result && <>{result.sha256 !== reference.sha256 && <p role="status">{text.changedSource}</p>}<DictionaryResults result={result} text={text} runtime={runtime} /></>}
  </section>;
}

function tabKey(event: KeyboardEvent<HTMLDivElement>, catalog: DictionaryCatalog, onSelect: (id: string) => void) {
  if (event.altKey || event.ctrlKey || event.metaKey) return;
  let index = catalog.findIndex((item) => `dictionary-tab-${item.id}` === (event.target as HTMLElement).id);
  if (index < 0) return;
  switch (event.key) {
    case 'ArrowRight': index = (index + 1) % catalog.length; break;
    case 'ArrowLeft': index = (index + catalog.length - 1) % catalog.length; break;
    case 'Home': index = 0; break;
    case 'End': index = catalog.length - 1; break;
    default: return;
  }
  event.preventDefault();
  const id = catalog[index].id;
  document.getElementById(`dictionary-tab-${id}`)?.focus(); onSelect(id);
}

function DictionaryTabStatus({ tabs, text, onSelect, children }: {
  readonly tabs: ReturnType<typeof useDictionaryTabs>; readonly text: Messages['dictionary']; readonly onSelect: (id: string) => void;
  readonly children: ReactNode;
}) {
  const list = useRef<HTMLDivElement>(null), indicator = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = list.current, selected = element?.querySelector<HTMLButtonElement>('[aria-selected="true"]');
    if (!element || !selected) return;
    const update = () => { if (indicator.current) indicator.current.style.transform = `translateX(${selected.offsetLeft}px) scaleX(${selected.offsetWidth})`; };
    update();
    const observer = new ResizeObserver(update);
    observer.observe(element); observer.observe(selected);
    return () => observer.disconnect();
  }, [tabs.query, tabs.selected, tabs.catalog]);
  return <>
    {tabs.catalogError && <p role="alert">{text[tabs.catalogError.code]} {tabs.catalogError.message} <button onClick={tabs.reload}>{text.retry}</button></p>}
    {tabs.query && <div ref={list} className="dictionary-tabs" role="tablist" aria-label={text.tabs} onKeyDown={(event) => tabKey(event, tabs.catalog, onSelect)}>
      <span ref={indicator} className="tab-indicator" aria-hidden="true" />{tabs.catalog.map((item) => <button type="button" role="tab"
      id={`dictionary-tab-${item.id}`} aria-controls="dictionary-body" aria-selected={tabs.selected === item.id} key={item.id}
      tabIndex={tabs.selected === item.id ? 0 : -1} data-error={!!tabs.visits[item.id]?.error} onClick={() => onSelect(item.id)}>{item.title}</button>)}</div>}
    {tabs.query && <div id="dictionary-body" role="tabpanel" tabIndex={0} aria-labelledby={`dictionary-tab-${tabs.selected}`}>
      {Object.values(tabs.visits).some((visit) => visit.error) && <p role="status">{text.failedSources}</p>}
    {tabs.loading && <><p role="status">{text.loading}</p><button type="button" onClick={tabs.cancel}>{text.cancel}</button></>}
    {tabs.result === null && <p role="status">{text.preview}</p>}
    {tabs.error && <div className="runtime-error" role="alert"><p>{text[tabs.error.code]}</p><details>
      <summary>{text.details}</summary><p>{tabs.error.message}</p></details><button onClick={() => { void tabs.select(tabs.selected, true); }}>{text.retry}</button></div>}
      {children}</div>}
  </>;
}

export function DictionaryPanel({ runtime, text, notebookText, version, onCollect, onOpen, onExcerpt, beforeSearch, preserveExcerpt, locale, initial, request, onConjugation, onQuery, onApproximate }: {
  readonly runtime: RuntimeAdapter; readonly text: Messages['dictionary'];
  readonly notebookText: NotebookText; readonly version: number;
  readonly onCollect: (result: DictionaryLookup) => void; readonly onOpen: (record: VocabularyRecord) => void; readonly onExcerpt: (result: DictionaryLookup, record: VocabularyRecord | null) => void;
  readonly beforeSearch: (action: () => void) => void; readonly preserveExcerpt: boolean;
  readonly locale: Locale; readonly initial?: DictionaryView; readonly onConjugation: (view: ConjugationView) => void;
  readonly request?: { readonly key: string };
  readonly onQuery: (key: string) => void;
  readonly onApproximate: (value: boolean) => void;
}) {
  const tabs = useDictionaryTabs(runtime, initial);
  useEffect(() => { onQuery(tabs.query); }, [tabs.query, onQuery]);
  const { result } = tabs;
  useEffect(() => { onApproximate(!!result?.entries.length && result.match_kind === 'approximate'); }, [result, onApproximate]);
  useEffect(() => () => onApproximate(false), [onApproximate]);
  const history = useRecentLookups(runtime, result);
  const [previous, setPrevious] = useState(() => initial?.conjugation);
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => { if (initial) panel.current?.querySelector<HTMLHeadingElement>(`[data-ordinal="${initial.ordinal}"] h3`)?.focus(); }, [initial]);
  useEffect(() => {
    if (!request || tabs.catalogLoading || tabs.catalogError) return;
    setPrevious(undefined); void tabs.search(request.key);
  }, [request, tabs.catalogLoading, tabs.catalogError]);
  const recent = <RecentLookups history={history} locale={locale} onSelect={(headword) => beforeSearch(() => {
    setPrevious(undefined); void tabs.search(headword);
  })} />;
  const empty = <div className="lookup-layout"><div className="lookup-reading" /><aside className="lookup-aside">{recent}</aside></div>;
  return <div className="dictionary" ref={panel}>
    {!tabs.query && empty}
    <DictionaryTabStatus tabs={tabs} text={text} onSelect={(id) => { const select = () => { void tabs.select(id); }; if (preserveExcerpt) select(); else beforeSearch(select); }}>
    {result && <>
      {result.match_kind === 'approximate' && result.approximate_candidates.length > 1 && <div className="dictionary-candidates" role="group" aria-label={text.candidates}>
        {result.approximate_candidates.map((key) => <Button variant="outline" key={key} lang="fr" aria-pressed={result.entries[0]?.key === key}
          onClick={() => beforeSearch(() => { void tabs.chooseCandidate(key); })}>{key}</Button>)}
      </div>}
      <DictionaryLemmas runtime={runtime} locale={locale} query={tabs.query} dictionaryId={tabs.selected} sourceVersion={result.sha256}
        onChoose={(headword, view) => beforeSearch(() => { setPrevious(view); void tabs.search(headword, tabs.selected); })} />
      <Collection key={`${tabs.query}:${tabs.selected}:${result.entries[0]?.key ?? ''}`} result={result} runtime={runtime} text={notebookText} version={version}
      onCollect={onCollect} onOpen={onOpen} onExcerpt={onExcerpt} recent={recent}
      aside={<DictionaryMetadata result={result} text={text} navigation={{ runtime, locale, previous, onOpen: onConjugation }} />}>
      <section className="dictionary-original" aria-label={notebookText.original}>
        <DictionaryResults result={result} text={text} title={notebookText.original} metadata={false} runtime={runtime} />
      </section></Collection></>}
    {!result && empty}
    </DictionaryTabStatus>
  </div>;
}
