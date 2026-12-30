import { useEffect, useState } from 'react';
import { Volume2 } from 'lucide-react';
import { Button } from '../components/ui/button';
import { Answer } from '../review-cards';
import { ReviewRating } from '../review-rating';
import type { Locale } from '../content';
import type { ListeningRenderer } from '../review-queue';
import type { BrowserSpeech } from './speech';
import { speechLabels, useBrowserSpeech } from './speech-settings';

export function WebListeningCard({ speech, locale, card, record, text, runtime, progressRevision, onRated, onSkip }:
  Parameters<ListeningRenderer>[0] & { readonly speech: BrowserSpeech; readonly locale: Locale }) {
  const state = useBrowserSpeech(speech), labels = speechLabels[locale];
  const [revealed, setRevealed] = useState(false), [busy, setBusy] = useState(false);
  useEffect(() => () => speech.cancel(card.id), [speech, card.id]);
  if (!('headword' in record)) return null;
  return <section className="queue-review-card" data-kind="listening" aria-label={text.queueCard}>
    <p>{labels.source}: {speech.selected()?.name} ({speech.selected()?.lang})</p>
    <Button className="review-audio-control" aria-label={text.replay} title={text.replay} disabled={busy || !speech.canQueue()}
      onClick={() => speech.play(card.id, record.headword)}><Volume2 size={28} aria-hidden="true" /></Button>
    <Button variant="ghost" disabled={busy} onClick={() => speech.cancel(card.id)}>{labels.cancel}</Button>
    {state.card === card.id && state.phase !== 'idle' && <p role="status">{labels[state.phase]}</p>}
    {revealed && <><div className="review-answer"><h3 lang="fr">{record.headword}</h3><Answer record={record} text={text} runtime={runtime} /></div>
      <ReviewRating id={card.id} runtime={runtime} text={text} enabled={speech.canRate(card.id)} presentationRevision={progressRevision}
        onBusyChange={setBusy} onSuccess={() => { speech.cancel(card.id); onRated(); }} /></>}
    <div className="actions review-card-actions">{!revealed && <Button autoFocus onClick={() => setRevealed(true)}>{text.reveal}</Button>}
      <Button variant="ghost" disabled={busy} onClick={() => { speech.cancel(card.id); onSkip(); }}>{text.skip}</Button></div>
  </section>;
}
