import { ExampleSource } from './example-source';
import { VocabularySource } from './vocabulary-source';
import { useCallback, useEffect, useRef, useState } from 'react';
import type { NotebookText } from './notebook-content';
import type { ReviewCard, RuntimeAdapter } from './platform/runtime';
import { errorMessage } from './platform/vocabulary';
import type { VocabularyRecord } from './platform/vocabulary';
import { ReviewRating } from './review-rating';
import { useQueueAudioReplacement } from './use-queue-audio-replacement';
import { speechPlaybackRate } from './platform/speech';
import { ExampleSpeech } from './example-speech';
import type { SpeechAudio } from './platform/speech';
import { CoreSenseContent, digestLabel } from './core-sense';
import type { ReviewRecord } from './platform/notes';
import { GrammarReviewCard } from './grammar-review';
import { Button } from './components/ui/button';
import { Dialog, DialogContent, DialogTitle } from './components/ui/dialog';
import { Volume2 } from 'lucide-react';

function ExampleSense({ record, text }: { readonly record: VocabularyRecord; readonly text: NotebookText }) {
  const entry = record.example_sense === null ? undefined : record.digest[record.example_sense];
  const meaning = record.example_sense === null ? text.exampleSenseUnspecified : digestLabel(entry, text.missing);
  return <p>{text.exampleSense}：{entry?.core ? <span lang="zh">{meaning}</span> : meaning}</p>;
}

function Examples({ record, text, runtime }: { readonly record: VocabularyRecord; readonly text: NotebookText; readonly runtime: RuntimeAdapter }) {
  const [expanded, setExpanded] = useState(false);
  const examples = [{ fr: record.example_fr, zh: record.example_zh, source: record.example_source }, ...record.more_examples]
    .filter((example) => example.fr.trim() || example.zh.trim());
  const [first, ...rest] = examples;
  return <>
    {first && <section aria-label={text.exampleUser}><p>{text.exampleUser}</p>
      {first.fr.trim() && <p lang="fr">{first.fr}</p>}<ExampleSpeech value={first.fr} runtime={runtime} text={text} />{first.zh.trim() && <p lang="zh">{first.zh}</p>}<ExampleSource source={first.source} text={text} runtime={runtime} /></section>}
    {(!first?.fr.trim() || !first?.zh.trim()) && <p>{text.exampleMissing}</p>}
    {rest.length > 0 && <details onToggle={(event) => setExpanded(event.currentTarget.open)}><summary>{text.moreExamples}</summary>{expanded && rest.map((example, index) => <section key={index}>
      <p lang="fr">{example.fr}</p><ExampleSpeech value={example.fr} runtime={runtime} text={text} /><p lang="zh">{example.zh}</p><ExampleSource source={example.source} text={text} runtime={runtime} />
      {example.sense !== undefined && <p>{text.exampleSense}：{digestLabel(record.digest[example.sense], text.missing)}</p>}
      {(!example.fr.trim() || !example.zh.trim()) && <p>{text.exampleMissing}</p>}</section>)}</details>}
  </>;
}

export function Answer({ record, text, runtime }: { readonly record: VocabularyRecord; readonly text: NotebookText; readonly runtime: RuntimeAdapter }) {
  return <>
    {!record.digest.length && <p>{text.interchange.missing}</p>}
    {record.digest.some((entry) => entry.core) ? record.digest.map((entry, index) => entry.core
      ? <CoreSenseContent key={index} sense={entry.core} text={text.core} runtime={runtime} /> : <p key={index}>{entry.translation || text.missing}</p>)
      : <p>{record.digest.map((entry) => entry.translation || text.missing).join(' · ')}</p>}
    <ExampleSense record={record} text={text} />
    <Examples record={record} text={text} runtime={runtime} />
    <details><summary>{text.more}</summary><p>{record.notes || text.missing}</p>
      <VocabularySource snapshot={record} text={text} /></details>
  </>;
}

function MachineVoiceNotice({ audio, text }: { readonly audio: SpeechAudio; readonly text: NotebookText }) {
  return <p>{text.machineVoice}{audio.voice === null && <> · {text.approximateSpeed}</>}</p>;
}

interface QueueReviewProps {
  readonly record: ReviewRecord; readonly text: NotebookText; readonly runtime: RuntimeAdapter;
  readonly card: ReviewCard; readonly audio: SpeechAudio | null; readonly onRated: () => void; readonly onSkip: () => void;
  readonly enabled?: boolean; readonly progressRevision: number;
}

export function QueueReviewCard(props: QueueReviewProps) {
  return 'title' in props.record ? <GrammarReviewCard {...props} record={props.record} enabled={props.enabled ?? true} />
    : <VocabularyQueueReviewCard {...props} record={props.record} />;
}

function VocabularyQueueReviewCard({ record, text, runtime, card, audio, onRated, onSkip, enabled = true, progressRevision }: {
  readonly record: VocabularyRecord; readonly text: NotebookText; readonly runtime: RuntimeAdapter;
  readonly card: ReviewCard; readonly audio: SpeechAudio | null; readonly onRated: () => void; readonly onSkip: () => void;
  readonly enabled?: boolean;
  readonly progressRevision: number;
}) {
  const [revealed, setRevealed] = useState(false);
  const [busy, setBusy] = useState(false);
  const replacement = useQueueAudioReplacement(record.id, runtime);
  const listeningAudio = replacement.audio ?? audio;
  const { player, played, error, play, cancel, mediaError } = useListeningAudio({ audio: listeningAudio, runtime, autoPlay: true });
  return <section className="queue-review-card" data-kind={card.kind} aria-label={text.queueCard}>
    {listeningAudio ? <><MachineVoiceNotice audio={listeningAudio} text={text} /><audio ref={player} onError={() => mediaError(text.playbackError)} />
      <Button className="review-audio-control" aria-label={text.replay} title={text.replay} disabled={replacement.busy} onClick={() => { void play(); }}><Volume2 size={28} aria-hidden="true" /></Button></> : <h3 lang="fr">{record.headword}</h3>}
    <QueuePlaybackRecovery text={text} error={error} replacement={replacement} cancel={cancel} />
    {revealed && <><div className="review-answer">{listeningAudio && <h3 lang="fr">{record.headword}</h3>}<Answer record={record} text={text} runtime={runtime} /></div>
      <ReviewRating id={card.id} runtime={runtime} text={text} enabled={enabled && (!listeningAudio || (played && !replacement.busy))} presentationRevision={progressRevision} onBusyChange={setBusy} onSuccess={onRated} /></>}
    <div className="actions review-card-actions">{!revealed && <Button autoFocus onClick={() => setRevealed(true)}>{text.reveal}</Button>}
      <Button variant="ghost" disabled={busy} onClick={onSkip}>{text.skip}</Button></div>
  </section>;
}

function QueuePlaybackRecovery({ text, error, replacement, cancel }: {
  readonly text: NotebookText; readonly error: string;
  readonly replacement: ReturnType<typeof useQueueAudioReplacement>; readonly cancel: () => void;
}) {
  return <>{error && <p role="alert">{text.playbackError}: {error}</p>}
    {replacement.error && <p role="alert">{text.playbackError}: {replacement.error}</p>}
    {(error || replacement.error || replacement.busy) && <button disabled={replacement.busy}
      onClick={() => { cancel(); void replacement.regenerate(); }}>{text.regenerateSpeech}</button>}</>;
}

export function RecognitionCard({ record, text, runtime, card, onRated, onSkip }: { readonly record: VocabularyRecord; readonly text: NotebookText; readonly runtime: RuntimeAdapter; readonly card: ReviewCard; readonly onRated?: () => void; readonly onSkip?: () => void }) {
  const [revealed, setRevealed] = useState(false);
  const [ratingBusy, setRatingBusy] = useState(false);
  const [open, setOpen] = useState(false);
  return <Dialog open={open} onOpenChange={(next) => { if (!ratingBusy) { setOpen(next); setRevealed(false); } }}>
    <div className="actions"><button onClick={() => { setRevealed(false); setOpen(true); }}>{text.openRecognition}</button></div>
    <DialogContent className="review-card" aria-describedby={undefined}><DialogTitle className="sr-only">{text.recognition}</DialogTitle>
      <section aria-label={text.recognition}>
        <h3 lang="fr">{record.headword}</h3>
        {revealed && <div className="review-answer"><Answer record={record} text={text} runtime={runtime} /></div>}
        {revealed && <ReviewRating id={card.id} runtime={runtime} text={text} enabled onBusyChange={setRatingBusy} onSuccess={() => { setOpen(false); setRevealed(false); onRated?.(); }} />}
        <div className="actions">
          {!revealed && <button onClick={() => setRevealed(true)}>{text.reveal}</button>}
          <button disabled={ratingBusy} onClick={() => { setOpen(false); setRevealed(false); }}>{text.closeCard}</button>
          {onSkip && <button disabled={ratingBusy} onClick={() => { setOpen(false); setRevealed(false); onSkip(); }}>{text.skip}</button>}
        </div>
      </section>
    </DialogContent>
  </Dialog>;
}

function useListeningAudio({ audio, runtime, autoPlay, onPlayback }: {
  readonly audio: SpeechAudio | null; readonly runtime: RuntimeAdapter; readonly autoPlay: boolean;
  readonly onPlayback?: (failed: boolean) => void;
}) {
  const [open, setOpen] = useState(false), modalOpen = useRef(false);
  const player = useRef<HTMLAudioElement>(null);
  const playback = useRef(0);
  const failedPlayback = useRef(-1);
  const onPlaybackRef = useRef<(failed: boolean) => void>(() => {});
  const [url, setUrl] = useState('');
  const [error, setError] = useState('');
  const [played, setPlayed] = useState(false);
  useEffect(() => { onPlaybackRef.current = onPlayback ?? (() => {}); }, [onPlayback]);
  const cancel = useCallback(() => { playback.current += 1; player.current?.pause(); }, []);
  const current = useCallback((request: number) => request === playback.current && (autoPlay || modalOpen.current), [autoPlay]);
  const play = useCallback(async () => {
    const request = ++playback.current;
    setPlayed(false); setError('');
    try {
      const preferences = await runtime.speechPreferences();
      if (!current(request)) return;
      if (!preferences || !player.current) throw new Error('Speech preferences unavailable');
      player.current.preservesPitch = true;
      player.current.playbackRate = speechPlaybackRate(preferences.wpm, audio?.voice ?? null);
      player.current.currentTime = 0;
      await player.current.play();
      if (current(request) && failedPlayback.current !== request) { setPlayed(true); onPlaybackRef.current(false); }
    } catch (cause) {
      if (current(request)) {
        setError(errorMessage(cause)); onPlaybackRef.current(true);
      }
    }
  }, [runtime, current, audio?.voice]);
  useEffect(() => {
    if (!audio) return;
    const objectUrl = URL.createObjectURL(new Blob([new Uint8Array(audio.bytes).buffer], { type: 'audio/ogg; codecs=opus' }));
    setUrl(objectUrl);
    if (autoPlay && player.current) { player.current.src = objectUrl; void play(); }
    return () => { cancel(); URL.revokeObjectURL(objectUrl); };
  }, [audio, autoPlay, cancel, play]);
  function mediaError(message: string) {
    if (!autoPlay && !modalOpen.current) return;
    failedPlayback.current = playback.current;
    setPlayed(false); setError((previous) => previous || message); onPlaybackRef.current(true);
  }
  function show() { modalOpen.current = true; setOpen(true); }
  function close() { cancel(); modalOpen.current = false; setOpen(false); }
  return { open, show, player, url, error, played, play, close, cancel, mediaError };
}

export function ListeningCard({ record, text, runtime, audio, onPlayback, card, onRated, onSkip }: {
  readonly record: VocabularyRecord; readonly text: NotebookText; readonly runtime: RuntimeAdapter; readonly audio: SpeechAudio;
  readonly card: ReviewCard;
  readonly onPlayback: (failed: boolean) => void;
  readonly onRated?: () => void;
  readonly onSkip?: () => void;
}) {
  const [ratingBusy, setRatingBusy] = useState(false);
  const { open, show, player, url, error, played, play, close, mediaError } = useListeningAudio({ audio, runtime, autoPlay: false, onPlayback });
  const [revealed, setRevealed] = useState(false);
  return <Dialog open={open} onOpenChange={(next) => { if (!next && !ratingBusy) { close(); setRevealed(false); } }}>
    <audio ref={player} src={url} onError={() => mediaError(text.playbackError)} />
    <div className="actions"><button disabled={!url} onClick={() => {
      setRevealed(false); show(); void play();
    }}>{text.openListening}</button></div>
    <DialogContent className="review-card" aria-describedby={undefined}><DialogTitle className="sr-only">{text.listening}</DialogTitle>
      <section aria-label={text.listening}>
        <MachineVoiceNotice audio={audio} text={text} />
        {error && <p role="alert">{text.playbackError}: {error}</p>}
        {revealed && <div className="review-answer"><h3 lang="fr">{record.headword}</h3><Answer record={record} text={text} runtime={runtime} /></div>}
        {revealed && <ReviewRating id={card.id} runtime={runtime} text={text} enabled={played} onBusyChange={setRatingBusy} onSuccess={() => { close(); onRated?.(); }} />}
        <div className="actions"><Button className="review-audio-control" variant="ghost" size="icon" aria-label={text.replay} title={text.replay}
          onClick={() => { void play(); }}><Volume2 size={18} aria-hidden="true" /></Button>
          {!revealed && <button onClick={() => setRevealed(true)}>{text.reveal}</button>}
          <button disabled={ratingBusy} onClick={() => { close(); onSkip?.(); }}>{text.skip}</button></div>
      </section>
    </DialogContent>
  </Dialog>;
}

function usePause({ id, runtime, text, setError, setBusy }: { readonly id: number; readonly runtime: RuntimeAdapter; readonly text: NotebookText; readonly setError: (value: string) => void; readonly setBusy: (value: boolean) => void }) {
  const [paused, setPaused] = useState<boolean | null>(null);
  useEffect(() => {
    let active = true;
    setPaused(null);
    void runtime.reviewPause(id).then((value) => { if (active) setPaused(value); })
      .catch((cause: unknown) => { if (active) setError(errorMessage(cause)); });
    return () => { active = false; };
  }, [id, runtime, setError]);
  async function changePause(value: boolean) {
    setBusy(true); setError('');
    try {
      const result = await runtime.reviewPause(id, value);
      if (result === null) throw new Error(text.preview);
      setPaused(result);
    } catch (cause) { setError(errorMessage(cause)); }
    finally { setBusy(false); }
  }
  return { paused, changePause };
}

function useReviewCards({ id, runtime, text, onChanged }: {
  readonly id: number; readonly runtime: RuntimeAdapter; readonly text: NotebookText; readonly onChanged: () => void;
}) {
  const [cards, setCards] = useState<readonly ReviewCard[]>([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(true);
  const [audio, setAudio] = useState<SpeechAudio | null>(null);
  const [playbackFailed, setPlaybackFailed] = useState(false);
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, [id]);
  const { paused, changePause } = usePause({ id, runtime, text, setError, setBusy });
  useEffect(() => {
    let active = true;
    setAudio(null);
    setPlaybackFailed(false);
    setCards([]);
    setError('');
    setLoading(true);
    void runtime.reviewCards(id).then(async (result) => {
      if (active && result) setCards(result);
      if (result?.some((card) => card.kind === 'listening')) {
        const cached = await runtime.cachedSpeech(id);
        if (active) setAudio(cached);
      }
    }).catch((cause: unknown) => { if (active) setError(errorMessage(cause)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [id, runtime]);
  async function add() {
    setBusy(true); setError('');
    try {
      const result = await runtime.addReview(id);
      if (!result) throw new Error('Native review storage unavailable');
      if (!mounted.current) return;
      setCards(result);
      onChanged();
      if (!audio || playbackFailed) {
        const generated = await runtime.generateSpeech(id, playbackFailed);
        if (!generated) throw new Error('Native speech unavailable');
        if (!mounted.current) return;
        setAudio(generated);
        setPlaybackFailed(false);
      }
    } catch (cause) { if (mounted.current) setError(errorMessage(cause)); }
    finally { if (mounted.current) setBusy(false); }
  }
  return { cards, error, busy, loading, audio, playbackFailed, setPlaybackFailed, paused, add, changePause };
}

export function ReviewCards({ record, runtime, text, onChanged }: {
  readonly record: VocabularyRecord; readonly runtime: RuntimeAdapter; readonly text: NotebookText; readonly onChanged: () => void;
}) {
  const { cards, error, busy, loading, audio, setPlaybackFailed, paused, add, changePause } = useReviewCards({ id: record.id, runtime, text, onChanged });
  return <section>
    <div className="actions"><button disabled={busy || loading} onClick={() => { void add(); }}>{text.addReview}</button></div>
    {cards.length > 0 && paused !== null && <div className="actions"><button disabled={busy} onClick={() => void changePause(!paused)}>{paused ? text.resume : text.pause}</button></div>}
    {paused && <p role="status">{text.paused}</p>}
    {error && <p role="alert">{text.reviewError}: {error}</p>}
    {paused !== null && cards.filter((card) => card.kind === 'recognition').map((card) => <RecognitionCard key={`${card.id}-${paused}`} card={card} record={record} text={text} runtime={runtime} onRated={onChanged} />)}
    {paused !== null && cards.filter((card) => card.kind === 'listening').map((card) => <div key={`${card.id}-${paused}`}><p>{audio ? text.listeningReady : text.listeningPending}</p>
      {audio && <ListeningCard card={card} record={record} text={text} runtime={runtime} audio={audio} onPlayback={setPlaybackFailed} onRated={onChanged} />}</div>)}
  </section>;
}
