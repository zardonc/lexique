import { BookOpen, TableProperties, TextSelect } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Messages } from './content';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import type { ConjugationText } from './conjugation-content';

export function CommandBar({ text, conjugationText, conjugationPage, currentKey, approximate, selectionLabel, onLocal, onDictionary, onConjugation }: {
  readonly text: Messages; readonly selectionLabel: string; readonly onLocal: () => void;
  readonly conjugationText: ConjugationText; readonly conjugationPage: boolean; readonly currentKey?: string;
  readonly approximate: boolean;
  readonly onDictionary: (key: string) => void; readonly onConjugation: (key: string) => void;
}) {
  const [query, setQuery] = useState('');
  useEffect(() => { if (currentKey !== undefined) setQuery(currentKey); }, [currentKey]);
  return <form className="command-bar" onSubmit={(event) => { event.preventDefault(); if (query.trim() || conjugationPage) (conjugationPage ? onConjugation : onDictionary)(query); }}>
    <div className="command-capsule"><Input id={conjugationPage ? 'conjugation-key' : 'dictionary-key'} aria-label={conjugationPage ? conjugationText.label : text.dictionary.label} title={text.command} lang="fr" value={query} required maxLength={512}
      autoCapitalize="none" autoCorrect="off" spellCheck={false} placeholder={text.dictionary.label} onChange={(event) => setQuery(event.target.value)} />
      <Button className="command-lookup" type="button" size="icon" disabled={!query.trim()} aria-label={text.dictionary.search} title={text.commandLookup} onClick={() => onDictionary(query)}><BookOpen size={18} aria-hidden="true" /></Button>
      <Button className="command-conjugation" variant="outline" size="icon" aria-label={conjugationText.search} title={text.commandConjugation}
        disabled={!query.trim()} onClick={() => onConjugation(query)}><TableProperties size={18} aria-hidden="true" /></Button>
    </div>
    <Button className="selection-command" variant="ghost" size="icon" aria-label={selectionLabel} title={selectionLabel}
      onMouseDown={(event) => event.preventDefault()} onClick={onLocal}><TextSelect size={18} aria-hidden="true" /></Button>
    {approximate && <p className="approximate-result" role="status">{text.dictionary.approximate}</p>}
  </form>;
}
