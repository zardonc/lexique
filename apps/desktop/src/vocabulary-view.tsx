import { ExampleSource } from './example-source';
import { VocabularySource } from './vocabulary-source';
import { useEffect, useMemo, useRef } from 'react';
import type { ReactNode } from 'react';
import { FrequencyBadge, FrequencyDetails, FrequencyState, useFrequency } from './frequency';
import type { NotebookText } from './notebook-content';
import { characterCount } from './platform/vocabulary';
import type { VocabularySnapshot } from './platform/vocabulary';
import type { Notebook } from './use-notebook';
import type { RuntimeAdapter } from './platform/runtime';
import { ReviewCards } from './review-cards';
import { ExampleSpeech } from './example-speech';
import { SpeechButton } from './speech-button';
import { CoreSenseContent, digestLabel } from './core-sense';
import { CategoryPicker } from './learning-categories';
import type { LearningCategories } from './learning-categories';
import { SavedNoteExport } from './note-export';
import { CefrRecordBadge } from './cefr';
import { useToast } from './components/ui/toast';

export function VocabularySummary({ snapshot, text, frequency, runtime }: { readonly snapshot: VocabularySnapshot; readonly text: NotebookText; readonly frequency?: ReactNode; readonly runtime?: RuntimeAdapter }) {
  return <section className="vocabulary-summary" aria-label={text.summary}>
    <h3><span lang="fr">{snapshot.headword}</span> {frequency} <CefrRecordBadge headword={snapshot.headword} digest={snapshot.digest} runtime={runtime} text={text.core} /></h3>
    {!snapshot.digest.length && <p>{text.interchange.missing}</p>}
    {snapshot.digest.map((entry, index) => entry.core ? <CoreSenseContent key={index} sense={entry.core} text={text.core} runtime={runtime} /> : <dl key={index}>
      <dt>{text.pronunciation}</dt><dd lang="fr" className="ipa">{entry.pronunciations.join(' · ') || text.missing}</dd>
      <dt>{text.grammar}</dt><dd>{entry.grammar.join(' · ') || text.missing}</dd>
      <dt>{text.translation}</dt><dd lang="zh">{entry.translation || text.missing}</dd>
    </dl>)}
  </section>;
}

function SavedVocabularySummary({ snapshot, text, runtime }: {
  readonly snapshot: VocabularySnapshot; readonly text: NotebookText; readonly runtime: RuntimeAdapter;
}) {
  const keys = useMemo(() => [snapshot.headword], [snapshot.headword]);
  const frequencies = useFrequency(runtime, keys);
  const frequency = frequencies.lookup?.entries.find((entry) => entry.key === snapshot.headword);
  return <><VocabularySummary snapshot={snapshot} text={text} runtime={runtime} frequency={<FrequencyBadge entry={frequency} text={text.frequency} />} />
    <FrequencyState state={frequencies} text={text.frequency} />
    {frequencies.lookup && frequency && <FrequencyDetails lookup={frequencies.lookup} entry={frequency} text={text.frequency} />}
  </>;
}

function SavedSource({ snapshot, text }: { readonly snapshot: VocabularySnapshot; readonly text: NotebookText }) {
  return <VocabularySource snapshot={snapshot} text={text} />;
}

function Conflict({ notebook, text, runtime }: { readonly notebook: Notebook; readonly text: NotebookText; readonly runtime: RuntimeAdapter }) {
  if (!notebook.conflict) return null;
  const entry = notebook.conflict.example_sense === null ? undefined : notebook.conflict.digest[notebook.conflict.example_sense];
  return <section role="alert" className="runtime-error" aria-label={text.conflict}>
    <h4>{text.conflict}</h4><p>{text.current}</p><pre>{notebook.conflict.notes || '∅'}</pre>
    <p>{text.exampleFr}</p><pre>{notebook.conflict.example_fr || '∅'}</pre>
    <p>{text.exampleZh}</p><pre>{notebook.conflict.example_zh || '∅'}</pre><ExampleSource source={notebook.conflict.example_source} text={text} runtime={runtime} />
    <p>{text.exampleSense}</p><pre lang={entry?.core ? 'zh' : undefined}>{notebook.conflict.example_sense === null ? text.exampleSenseUnspecified : digestLabel(entry, text.missing)}</pre>
    {notebook.conflict.more_examples.map((example, index) => <div key={index}><pre>{example.fr}{'\n'}{example.zh}</pre><ExampleSource source={example.source} text={text} runtime={runtime} /></div>)}
    <p>{text.discardWarning}</p><div className="actions">
      <button disabled={notebook.busy} onClick={notebook.adopt}>{text.adopt}</button>
      <button disabled={notebook.busy} onClick={notebook.back}>{text.back}</button>
    </div>
  </section>;
}

function SaveActions({ notebook, text, overLimit }: {
  readonly notebook: Notebook; readonly text: NotebookText; readonly overLimit: boolean;
}) {
  const notify = useToast();
  return <div className="actions"><button disabled={notebook.excerptPending || overLimit || notebook.meaningRequired || notebook.busy || !notebook.dirty}
    onClick={() => { void notebook.save().then((saved) => { if (saved) notify(text.saved); }); }}>{notebook.busy ? text.saving : text.save}</button>
    <span role="status">{notebook.dirty ? text.unsaved : ''}</span>
    {notebook.meaningRequired && <p role="alert" className="runtime-error">{text.exampleSenseRequired}</p>}</div>;
}

function exampleTooLong(editor: NonNullable<Notebook['editor']>) {
  return [editor.example_fr, editor.example_zh, ...editor.more_examples.flatMap((e) => [e.fr, e.zh])].some((value) => characterCount(value) > 20_000);
}

function OptionalExampleSpeech(props: Parameters<typeof ExampleSpeech>[0]) {
  return import.meta.env.MODE === 'web' ? null : <ExampleSpeech {...props} />;
}

function EditorReviewTools({ notebook, runtime, text, onReviewChanged }: { readonly notebook: Notebook; readonly runtime: RuntimeAdapter;
  readonly text: NotebookText; readonly onReviewChanged: () => void }) {
  if (import.meta.env.MODE === 'web') return null;
  return <><SavedNoteExport runtime={runtime} text={text.exportText} record={notebook.editor!.record} disabled={notebook.busy} />
    {notebook.editor!.record && <ReviewCards key={`${notebook.editor!.record.id}-${notebook.version}`} record={notebook.editor!.record}
      runtime={runtime} text={text} onChanged={onReviewChanged} />}</>;
}

function ExampleEditor({ notebook, text, runtime }: { readonly notebook: Notebook; readonly text: NotebookText; readonly runtime: RuntimeAdapter }) {
  const editor = notebook.editor!;
  const overLimit = exampleTooLong(editor);
  useEffect(() => { if (notebook.focusExample) document.getElementById(notebook.focusExample)?.focus(); }, [notebook.focusExample, notebook.excerptStatus]);
  return <><h4>{text.exampleUser}</h4>
    <label htmlFor="example-sense">{text.exampleSense}</label><select id="example-sense" disabled={notebook.busy} aria-invalid={notebook.meaningRequired} aria-describedby={notebook.meaningRequired ? 'example-sense-required' : undefined} value={editor.example_sense === null ? '' : String(editor.example_sense)} onChange={(event) => notebook.editSense(event.target.value === '' ? null : Number(event.target.value))}>
      <option value="">{text.exampleSenseUnspecified}</option>{editor.snapshot.digest.map((entry, index) => <option key={index} value={index} lang={entry.core ? 'zh' : undefined}>{digestLabel(entry, text.missing)}</option>)}
    </select>
    {notebook.meaningRequired && <p id="example-sense-required" className="runtime-error">{text.exampleSenseRequired}</p>}
    {editor.snapshot.import_source && editor.example_sense === null && <p role="status">{text.interchange.association}</p>}
    <ExampleSource source={editor.example_source} text={text} runtime={runtime} />
    <label htmlFor="example-fr">{text.exampleFr}</label><textarea id="example-fr" lang="fr" value={editor.example_fr} disabled={notebook.busy} rows={3} aria-invalid={characterCount(editor.example_fr) > 20_000} aria-describedby={overLimit ? 'example-limit' : undefined} onChange={(event) => notebook.editExample('example_fr', event.target.value)} />
    <OptionalExampleSpeech value={editor.example_fr} runtime={runtime} text={text} />
    <label htmlFor="example-zh">{text.exampleZh}</label><textarea id="example-zh" lang="zh" value={editor.example_zh} disabled={notebook.busy} rows={3} aria-invalid={characterCount(editor.example_zh) > 20_000} aria-describedby={overLimit ? 'example-limit' : undefined} onChange={(event) => notebook.editExample('example_zh', event.target.value)} />
    {editor.more_examples.map((example, index) => <fieldset key={index}><legend>{text.exampleUser} {index + 2}</legend>
      <ExampleSource source={example.source} text={text} runtime={runtime} />
      <label>{text.exampleSense}<select aria-label={`${text.exampleSense} ${index + 2}`} disabled={notebook.busy} value={example.sense ?? ''}
        onChange={(event) => notebook.editMore(editor.more_examples.map((item, at) => at === index ? { ...item, sense: event.target.value === '' ? undefined : Number(event.target.value) } : item))}>
        <option value="">{text.exampleSenseUnspecified}</option>{editor.snapshot.digest.map((entry, at) => <option key={at} value={at}>{digestLabel(entry, text.missing)}</option>)}
      </select></label>
      <label htmlFor={`example-fr-${index}`}>{text.exampleFr}</label><textarea id={`example-fr-${index}`} lang="fr" value={example.fr} disabled={notebook.busy} aria-invalid={characterCount(example.fr) > 20_000} aria-describedby={overLimit ? 'example-limit' : undefined} onChange={(event) => notebook.editMore(editor.more_examples.map((item, i) => i === index ? { ...item, fr: event.target.value } : item))} />
      <OptionalExampleSpeech value={example.fr} runtime={runtime} text={text} />
      <label htmlFor={`example-zh-${index}`}>{text.exampleZh}</label><textarea id={`example-zh-${index}`} lang="zh" value={example.zh} disabled={notebook.busy} aria-invalid={characterCount(example.zh) > 20_000} aria-describedby={overLimit ? 'example-limit' : undefined} onChange={(event) => notebook.editMore(editor.more_examples.map((item, i) => i === index ? { ...item, zh: event.target.value } : item))} />
      <button disabled={notebook.busy} onClick={() => notebook.editMore(editor.more_examples.filter((_, i) => i !== index))}>{text.removeExample}</button></fieldset>)}
    <button disabled={notebook.busy || editor.more_examples.length >= 100} onClick={() => notebook.editMore([...editor.more_examples, { fr: '', zh: '' }])}>{text.addExample}</button>
    {overLimit && <p id="example-limit" role="alert">{text.exampleLimit}</p>}</>;
}

function ExcerptEditor({ notebook, text, runtime }: { readonly notebook: Notebook; readonly text: NotebookText; readonly runtime: RuntimeAdapter }) {
  if (!notebook.excerpt) return null;
  return (<fieldset><legend>{text.excerpt}</legend>
      <ExampleSource source={notebook.excerpt.source} text={text} runtime={runtime} />
      <label htmlFor="excerpt-fr">{text.excerptFr}</label><textarea id="excerpt-fr" lang="fr" disabled={notebook.busy} value={notebook.excerpt.fr} onChange={(event) => notebook.editExcerpt('fr', event.target.value)} />
      {import.meta.env.MODE !== 'web' && <ExampleSpeech value={notebook.excerpt.fr} runtime={runtime} text={text} />}
      <label htmlFor="excerpt-zh">{text.excerptZh}</label><textarea id="excerpt-zh" lang="zh" disabled={notebook.busy} value={notebook.excerpt.zh} onChange={(event) => notebook.editExcerpt('zh', event.target.value)} />
      <button disabled={notebook.busy || (!notebook.excerpt.fr && !notebook.excerpt.zh)} onClick={notebook.transferExcerpt}>{text.transferExcerpt}</button>
      <button disabled={notebook.busy} onClick={notebook.cancelExcerpt}>{text.cancelExcerpt}</button>
      {notebook.excerptStatus && <p role="alert">{notebook.excerptStatus === 'duplicate' ? text.duplicateExcerpt : notebook.excerptStatus === 'capacity' ? text.capacityExcerpt : text.exampleLimit}</p>}
    </fieldset>);
}

export function VocabularyEditor({ notebook, text, viewExisting, runtime, onReviewChanged, categories }: {
  readonly notebook: Notebook; readonly text: NotebookText; readonly viewExisting: () => void; readonly runtime: RuntimeAdapter; readonly onReviewChanged: () => void;
  readonly categories: LearningCategories;
}) {
  const textarea = useRef<HTMLTextAreaElement>(null);
  const headword = notebook.editor?.snapshot.headword;
  useEffect(() => { textarea.current?.focus(); }, [headword]);
  if (!notebook.editor) return null;
  const { snapshot, notes } = notebook.editor;
  const exampleOverLimit = exampleTooLong(notebook.editor);
  const overLimit = characterCount(notes) > 20_000 || exampleOverLimit;
  return <section className="vocabulary-editor" aria-label={text.edit}>
    <SaveActions notebook={notebook} text={text} overLimit={overLimit} />
    {notebook.editor.record
      ? <SavedVocabularySummary snapshot={snapshot} text={text} runtime={runtime} /> : <VocabularySummary snapshot={snapshot} text={text} runtime={runtime} />}
    {import.meta.env.MODE !== 'web' && <SpeechButton key={snapshot.headword} word={snapshot.headword} runtime={runtime} text={text} />}
    <label htmlFor="personal-notes">{text.notes}</label>
    <textarea ref={textarea} id="personal-notes" value={notes} disabled={notebook.busy} rows={8} spellCheck={false}
      aria-invalid={characterCount(notes) > 20_000} aria-describedby="note-count" onChange={(event) => notebook.edit(event.target.value)} />
    <p id="note-count">{characterCount(notes).toLocaleString()} / 20,000 {text.count}</p>
    {characterCount(notes) > 20_000 && <p role="alert">{text.limit}</p>}
    <CategoryPicker state={categories} selected={notebook.editor.category_ids} disabled={notebook.busy} onChange={notebook.editCategories} text={text.notesText} />
    <ExcerptEditor notebook={notebook} text={text} runtime={runtime} />
    <ExampleEditor key={snapshot.headword} notebook={notebook} text={text} runtime={runtime} />
    {notebook.error && <p role="alert">{text.saveError}: {notebook.error}</p>}
    {notebook.audioError && <p role="alert">{text.listeningPending}: {notebook.audioError}</p>}
    <EditorReviewTools notebook={notebook} runtime={runtime} text={text} onReviewChanged={onReviewChanged} />
    {notebook.existing && <p role="status">{text.existing} <button onClick={viewExisting}>{text.view}</button></p>}
    <Conflict notebook={notebook} text={text} runtime={runtime} /><SavedSource snapshot={snapshot} text={text} />
  </section>;
}
