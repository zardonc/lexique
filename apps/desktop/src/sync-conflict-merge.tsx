import { Button } from './components/ui/button';
import type { Locale } from './content';
import type { ConflictValue } from './platform/sync-protocol';
import type { SyncExample } from './sync-conflict-content';
import { syncMessages } from './sync-content';
import { SyncExampleContent } from './sync-conflict-content';

function ExampleEditor({ example, locale, onChange, onRemove }: {
  readonly example: SyncExample; readonly locale: Locale; readonly onChange: (example: SyncExample) => void; readonly onRemove?: () => void;
}) {
  const text = syncMessages[locale];
  return <div className="sync-example-editor"><label>{text.exampleFr}<textarea aria-label={text.exampleFr} lang="fr" value={example.fr} maxLength={20_000} onChange={(event) => onChange({ ...example, fr: event.target.value })} /></label>
    <label>{text.exampleZh}<textarea aria-label={text.exampleZh} lang="zh" value={example.zh} maxLength={20_000} onChange={(event) => onChange({ ...example, zh: event.target.value })} /></label>
    <SyncExampleContent example={{ ...example, fr: '', zh: '' }} locale={locale} />
    {onRemove && <Button variant="outline" type="button" onClick={onRemove}>{text.removeExample}</Button>}
  </div>;
}

function VocabularyMerge({ draft, locale, onChange }: {
  readonly draft: Extract<ConflictValue, { kind: 'vocabulary' }>; readonly locale: Locale; readonly onChange: (value: ConflictValue) => void;
}) {
  const text = syncMessages[locale], value = draft.value;
  const update = (fields: Partial<typeof value>) => onChange({ ...draft, value: { ...value, ...fields } });
  function changeExample(index: number, example: SyncExample) { update({ more_examples: value.more_examples.map((old, ordinal) => ordinal === index ? example : old) }); }
  return <><label>{text.headword}<input lang="fr" required maxLength={200} value={value.headword} onChange={(event) => update({ headword: event.target.value })} /></label>
    <label>{text.notes}<textarea aria-label={text.notes} maxLength={20_000} value={value.notes} onChange={(event) => update({ notes: event.target.value })} /></label>
    <ExampleEditor locale={locale} example={{ fr: value.example_fr, zh: value.example_zh, source: value.example_source, sense: value.example_sense }} onChange={(example) => update({ example_fr: example.fr, example_zh: example.zh })} />
    <h4>{text.examples}</h4>{value.more_examples.map((example, index) => <ExampleEditor key={index} locale={locale} example={example} onChange={(next) => changeExample(index, next)} onRemove={() => update({ more_examples: value.more_examples.filter((_, ordinal) => ordinal !== index) })} />)}
    <Button variant="outline" type="button" disabled={value.more_examples.length >= 100} onClick={() => update({ more_examples: [...value.more_examples, { fr: '', zh: '', sense: null, source: null }] })}>{text.addExample}</Button>
  </>;
}

export function SyncConflictMerge({ draft, locale, onChange }: { readonly draft: ConflictValue; readonly locale: Locale; readonly onChange: (value: ConflictValue) => void }) {
  const text = syncMessages[locale];
  if (draft.kind === 'vocabulary') return <VocabularyMerge draft={draft} locale={locale} onChange={onChange} />;
  if (draft.kind === 'grammar') return <><label>{text.titleField}<input required maxLength={200} value={draft.value.title} onChange={(event) => onChange({ ...draft, value: { ...draft.value, title: event.target.value } })} /></label>
    <label>{text.body}<textarea aria-label={text.body} maxLength={20_000} value={draft.value.body} onChange={(event) => onChange({ ...draft, value: { ...draft.value, body: event.target.value } })} /></label></>;
  if (draft.kind === 'grammar_card') return <><label>{text.question}<textarea aria-label={text.question} required maxLength={20_000} value={draft.value.question} onChange={(event) => onChange({ ...draft, value: { ...draft.value, question: event.target.value } })} /></label>
    <label>{text.answer}<textarea aria-label={text.answer} required maxLength={20_000} value={draft.value.answer} onChange={(event) => onChange({ ...draft, value: { ...draft.value, answer: event.target.value } })} /></label></>;
  return null;
}
