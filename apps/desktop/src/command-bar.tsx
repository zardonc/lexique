import { BookOpen, SpellCheck, TextSelect } from 'lucide-react';
import { useState } from 'react';
import type { Messages } from './content';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';

export function CommandBar({ text, selectionLabel, onLocal, onDictionary, onConjugation }: {
  readonly text: Messages; readonly selectionLabel: string; readonly onLocal: () => void;
  readonly onDictionary: (key: string) => void; readonly onConjugation: (key: string) => void;
}) {
  const [query, setQuery] = useState('');
  return <form className="command-bar" onSubmit={(event) => { event.preventDefault(); if (query.trim()) onDictionary(query.trim()); }}>
    <div className="command-capsule"><Input aria-label={text.command} lang="fr" value={query} required maxLength={512}
      autoCapitalize="none" autoCorrect="off" spellCheck={false} placeholder={text.dictionary.label} onChange={(event) => setQuery(event.target.value)} />
      <Button className="command-lookup" type="submit" size="icon" disabled={!query.trim()} aria-label={text.commandLookup} title={text.dictionary.search}><BookOpen size={18} aria-hidden="true" /></Button>
      <Button className="command-conjugation" variant="outline" aria-label={text.commandConjugation} title={text.commandConjugation}
        disabled={!query.trim()} onClick={() => onConjugation(query.trim())}><SpellCheck size={18} aria-hidden="true" /><span>{text.modules[1]}</span></Button>
    </div>
    <Button className="selection-command" variant="ghost" size="icon" aria-label={selectionLabel} title={selectionLabel}
      onMouseDown={(event) => event.preventDefault()} onClick={onLocal}><TextSelect size={18} aria-hidden="true" /></Button>
  </form>;
}
