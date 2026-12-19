import { useEffect, useRef, useState } from 'react';
import type { Locale } from './content';
import { messages } from './content';
import { DictionaryResults } from './dictionary';
import type { DictionaryView } from './conjugation-navigation';
import { lookupInputMessages } from './lookup-input-content';
import { dictionaryFailure, dictionaryQuery } from './platform/dictionary';
import type { DictionaryFailure, DictionaryLookup } from './platform/dictionary';
import type { RuntimeAdapter } from './platform/runtime';
import { selectionText, type SelectionEvent } from './platform/selection';
import { useOcrInput } from './use-ocr-input';
import { OcrCapture, OcrInput } from './ocr-input';
import { TranslationOutput, TranslationPanel, TranslationService, TranslationSpeech, useTranslation } from './translation-panel';
import { notebookMessages } from './notebook-content';
import { Button } from './components/ui/button';
import { useToast } from './components/ui/toast';
import { BookOpen, Copy, Eraser, X } from 'lucide-react';
import { conjugationMessages } from './conjugation-content';
import { dictionaryVerb } from './conjugation-navigation';
import { SpeechButton } from './speech-button';

function useInputLookup(runtime: RuntimeAdapter, selection?: SelectionEvent) {
  const [raw, setRaw] = useState('');
  const [key, setKey] = useState('');
  const [loading, setLoading] = useState(false);
  const [result, setResult] = useState<DictionaryLookup | null>();
  const [error, setError] = useState<DictionaryFailure>();
  const [failure, setFailure] = useState<Extract<SelectionEvent, { kind: 'failed' }>>();
  const request = useRef(0);
  function cancel() { request.current++; setLoading(false); }
  function edit(value: string) {
    cancel(); setResult(undefined); setError(undefined); setFailure(undefined);
    setRaw(selectionText.parse(value));
  }
  async function lookup(value: string) {
    const key = value.trim(), identity = ++request.current;
    if (!dictionaryQuery.safeParse(key).success) {
      setError({ code: 'invalid_query', message: '' }); setResult(undefined); setLoading(false); return;
    }
    setKey(key); setLoading(true); setResult(undefined); setError(undefined);
    try { const response = await runtime.lookupDictionary(key); if (request.current === identity) setResult(response); }
    catch (cause: unknown) { if (request.current === identity) setError(dictionaryFailure(cause)); }
    finally { if (request.current === identity) setLoading(false); }
  }
  useEffect(() => {
    if (!selection) return;
    cancel(); setResult(undefined); setError(undefined); setFailure(undefined);
    if (selection.kind === 'pending') setRaw('');
    else if (selection.kind === 'failed') setFailure(selection);
    else setRaw(selection.kind === 'captured' ? selection.text : '');
  }, [selection, runtime]);
  useEffect(() => () => { request.current++; }, []);
  return { raw, key, loading, result, error, failure, edit, lookup, cancel,
    open: loading || result !== undefined || !!error || !!failure,
    close: () => { cancel(); setResult(undefined); setError(undefined); setFailure(undefined); } };
}

function SelectionFailureNotice({ failure, text, onOpenScreenRecording }: {
  readonly failure?: Extract<SelectionEvent, { kind: 'failed' }>;
  readonly text: (typeof lookupInputMessages)[Locale];
  readonly onOpenScreenRecording: () => void;
}) {
  if (!failure) return null;
  return <>
    <p role="alert">{text[failure.code]} {failure.message}</p>
    {failure.code === 'screen_permission' && <div className="translation-lookup-actions">
      <Button variant="outline" onClick={onOpenScreenRecording}>{text.openScreenRecording}</Button>
    </div>}
  </>;
}

function InputResults({ input, locale, runtime, onDictionary, onConjugation, onOpenScreenRecording }: {
  readonly input: ReturnType<typeof useInputLookup>; readonly locale: Locale;
  readonly runtime: RuntimeAdapter;
  readonly onDictionary: (view: DictionaryView) => void;
  readonly onConjugation: (key: string) => void;
  readonly onOpenScreenRecording: () => void;
}) {
  const text = lookupInputMessages[locale], dictionaryText = messages[locale].dictionary;
  const { result, error, failure } = input;
  return <aside className="translation-lookup-card dictionary-original" aria-label={text.query}>
    <Button className="translation-card-close" variant="ghost" size="icon" aria-label={text.close} title={text.close} onClick={input.close}><X size={18} aria-hidden="true" /></Button>
    {input.loading && <p role="status">{dictionaryText.loading}</p>}
    <SelectionFailureNotice failure={failure} text={text} onOpenScreenRecording={onOpenScreenRecording} />
    {error && <p role="alert">{dictionaryText[error.code]} {error.message}</p>}
    {result === null && <p role="status">{dictionaryText.preview}</p>}
    {result && <>{result.entries[0] && <SpeechButton word={result.entries[0].key} runtime={runtime} text={notebookMessages[locale]} />}
      <DictionaryResults result={result} text={dictionaryText} runtime={runtime} compact />
      {result.entries[0] && <div className="translation-lookup-actions">
        <a href="#main-content" onClick={(event) => { event.preventDefault(); onDictionary({ result, ordinal: result.entries[0]!.ordinal, query: input.key }); }}>{text.full}</a>
        {result.entries.some(dictionaryVerb) && <Button variant="outline" onClick={() => onConjugation(input.key)}>{conjugationMessages[locale].dictionaryAction}</Button>}
      </div>}
    </>}
  </aside>;
}

function sourceLanguage(translation: ReturnType<typeof useTranslation>) {
  const language = translation.settings?.preferences.source_language;
  return language === 'auto' ? (!translation.busy && translation.complete && translation.result?.source !== 'auto' ? translation.result?.source : undefined) : language;
}

function SourceSpeech({ translation, raw, runtime, locale, visible }: { readonly translation: ReturnType<typeof useTranslation>; readonly raw: string; readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly visible: boolean }) {
  const ready = !translation.busy && (!translation.result || translation.complete);
  return visible && ready ? <TranslationSpeech key={`${translation.settings?.preferences.source_language}-${translation.busy}-${translation.saving}`} value={raw} language={sourceLanguage(translation)} runtime={runtime} locale={locale} /> : null;
}

function useQuerySelection(raw: string, selection?: SelectionEvent) {
  const [target, setTarget] = useState('');
  const [source, setSource] = useState('');
  useEffect(() => { setSource(''); setTarget(''); }, [raw, selection]);
  const selected = target || source || raw;
  return { selected, valid: dictionaryQuery.safeParse(selected.trim()).success,
    clear: () => { setTarget(''); setSource(''); },
    source: (node: HTMLTextAreaElement) => { setTarget(''); setSource(raw.slice(node.selectionStart, node.selectionEnd)); },
    target: (value: string) => { if (value) setSource(''); setTarget(value); }, setTarget };
}

function lookupDisabled(loading: boolean, capturing: boolean, valid: boolean) {
  return loading || capturing || !valid;
}

function SourceCopy({ raw, text }: { readonly raw: string; readonly text: (typeof lookupInputMessages)[Locale] }) {
  const notify = useToast();
  return <Button variant="ghost" size="icon" aria-label={text.copy} title={text.copy} disabled={!raw}
    onClick={() => void navigator.clipboard.writeText(raw).then(() => notify(text.copied)).catch(() => notify(text.copyFailed))}>
    <Copy size={18} aria-hidden="true" />
  </Button>;
}

export function LookupInputPanel({ runtime, locale, selection, onCancel, onDictionary, onConjugation, onSettings, onOcrSettings, visible }: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly selection?: SelectionEvent;
  readonly onCancel: () => void; readonly onDictionary: (view: DictionaryView) => void;
  readonly onSettings: () => void; readonly onOcrSettings: () => void; readonly visible: boolean;
  readonly onConjugation: (key: string) => void;
}) {
  const text = lookupInputMessages[locale];
  const input = useInputLookup(runtime, selection), field = useRef<HTMLTextAreaElement>(null);
  const translation = useTranslation(runtime, locale, { raw: input.raw, visible });
  useEffect(() => { if (!visible && translation.busy) translation.cancel(); }, [visible]);
  const query = useQuerySelection(input.raw, selection);
  function edit(value: string) { translation.cancel(); input.edit(value); }
  const ocr = useOcrInput(runtime, { selection, visible, edit });
  useEffect(() => { if (selection) translation.cancel(); }, [selection]);
  const raw = input.raw;
  const capturing = selection?.kind === 'pending';
  const selectedLanguage = translation.settings?.preferences.source_language;
  const resolvedSource = sourceLanguage(translation);
  useEffect(() => { query.setTarget(''); }, [translation.result, translation.busy, selectedLanguage]);
  return <div className="lookup-input">
    <header className="translation-heading">{visible && <h1 id="main-page-heading">{messages[locale].modules[5]}</h1>}<TranslationService translation={translation} locale={locale} onSettings={onSettings} /></header>
    <div className="translation-workspace" data-lookup={input.open}><div className="translation-editor">
    <TranslationPanel translation={translation} locale={locale} raw={raw}>
      <OcrCapture ocr={ocr} locale={locale} onCancel={onCancel} onStart={translation.cancel} />
      <Button variant="ghost" size="icon" aria-label={text.query} title={text.query} disabled={lookupDisabled(input.loading, capturing, query.valid)} onClick={() => void input.lookup(query.selected)}><BookOpen size={18} aria-hidden="true" /></Button>
      {(input.loading || capturing) && <Button variant="outline" onClick={() => { input.cancel(); onCancel(); }}>{text.cancel}</Button>}
    </TranslationPanel>
    <OcrInput ocr={ocr} locale={locale} onStart={translation.cancel} onOcrSettings={onOcrSettings} />
    <form className="translation-source" onSubmit={(event) => { event.preventDefault(); void input.lookup(query.selected); }}>
      <label className="sr-only" htmlFor="lookup-input-raw">{text.raw}</label>
      <textarea ref={field} id="lookup-input-raw" lang={resolvedSource} rows={4} value={raw} required
        autoCapitalize="none" autoCorrect="off" spellCheck={false}
        onSelect={(event) => query.source(event.currentTarget)}
        onChange={(event) => { query.clear(); ocr.stop(); if (selection && selection.kind !== 'image') onCancel(); edit(event.target.value); }} />
      <div className="translation-source-footer"><div className="translation-micro-actions"><SourceSpeech translation={translation} visible={visible} raw={raw} runtime={runtime} locale={locale} /><SourceCopy raw={raw} text={text} /></div>
        <div className="translation-source-tools"><Button variant="ghost" size="icon" aria-label={text.clear} title={text.clear} disabled={!raw} onClick={() => { query.clear(); ocr.cancel(); onCancel(); edit(''); }}><Eraser size={18} aria-hidden="true" /></Button>
          <span className="translation-count" aria-label={text.hint}>{[...raw].length.toLocaleString(locale)} / {(5000).toLocaleString(locale)}</span></div>
      </div>
      {raw && !query.valid && <p>{text.long}</p>}
    </form>
    {capturing && <p role="status">{text.capturing}</p>}
    <TranslationOutput translation={translation} locale={locale} runtime={runtime} onSelection={query.target} visible={visible} /></div>
    {input.open && <InputResults input={input} locale={locale} runtime={runtime} onDictionary={onDictionary} onConjugation={onConjugation} onOpenScreenRecording={ocr.openScreenRecordingSettings} />}</div>
  </div>;
}
