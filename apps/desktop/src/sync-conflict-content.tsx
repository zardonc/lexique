import { Button } from './components/ui/button';
import type { Locale } from './content';
import type { ConflictValue } from './platform/sync-protocol';
import type { z } from 'zod';
import type { syncExample } from './platform/sync-protocol';
import { syncDate, syncMessages } from './sync-content';

export type SyncExample = z.infer<typeof syncExample>;

export function SyncExampleContent({ example, locale, onAdd }: { readonly example: SyncExample; readonly locale: Locale; readonly onAdd?: (example: SyncExample) => void }) {
  const text = syncMessages[locale];
  return <div className="sync-example"><p lang="fr">{example.fr}</p><p lang="zh">{example.zh}</p>
    <small>{text.source}: {example.source?.dictionary ?? text.unknownSource}{example.source?.attribution && ` · ${example.source.attribution}`}
      {example.sense !== null && ` · ${text.sense} ${example.sense + 1}`}</small>
    {onAdd && <Button variant="outline" type="button" onClick={() => onAdd(example)}>{text.addExample}</Button>}
  </div>;
}

export function SyncCardContent({ value, locale }: { readonly value: Extract<ConflictValue, { kind: 'card_progress' }>['value']; readonly locale: Locale }) {
  const text = syncMessages[locale];
  return <dl><dt>{text.phase}</dt><dd>{text.phases[value.phase]}</dd><dt>{text.due}</dt><dd>{syncDate(value.due_at, locale, true)}</dd>
    <dt>{text.lastReview}</dt><dd>{syncDate(value.last_review_at, locale, true)}</dd></dl>;
}

export function SyncConflictContent({ value, locale, onExample }: { readonly value: ConflictValue; readonly locale: Locale; readonly onExample?: (example: SyncExample) => void }) {
  const text = syncMessages[locale];
  switch (value.kind) {
    case 'vocabulary': return <><h4 lang="fr">{value.value.headword}</h4>
      <ul>{value.value.digest.map((entry, index) => <li key={index}>{entry.core?.meaning_zh ?? entry.translation}</li>)}</ul><p className="sync-prose">{value.value.notes}</p>
      <SyncExampleContent example={{ fr: value.value.example_fr, zh: value.value.example_zh, source: value.value.example_source, sense: value.value.example_sense }} locale={locale} onAdd={onExample} />
      {value.value.more_examples.map((example, index) => <SyncExampleContent key={index} example={example} locale={locale} onAdd={onExample} />)}</>;
    case 'grammar': return <><h4>{value.value.title}</h4><p className="sync-prose">{value.value.body}</p></>;
    case 'grammar_card': return <><h4>{text.question}</h4><p className="sync-prose">{value.value.question}</p><h4>{text.answer}</h4><p className="sync-prose">{value.value.answer}</p></>;
    case 'category': return <><h4>{text.categoryName}</h4><p>{value.value.name}</p></>;
    case 'card_progress': return <SyncCardContent value={value.value} locale={locale} />;
    case 'deleted': return <p>{text.deleted}</p>;
  }
}
