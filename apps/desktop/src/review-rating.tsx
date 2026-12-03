import { useEffect, useRef, useState } from 'react';
import { Button } from './components/ui/button';
import type { NotebookText } from './notebook-content';
import { RatingRejected } from './platform/runtime';
import type { RateRequest, Rating, ReviewAvailability, RuntimeAdapter } from './platform/runtime';
import { errorMessage } from './platform/vocabulary';
import { subscribeReviewEvents } from './review-events';
import { pendingRatingKey, pendingReviewRevision, readPendingRating, removePendingReview } from './pending-review-requests';

const ratings: readonly Rating[] = ['again', 'hard', 'good', 'easy'];

function RatingChoices({ text, disabled, onRate }: {
  readonly text: NotebookText; readonly disabled: boolean; readonly onRate: (rating: Rating) => void;
}) {
  const controls = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (disabled) return;
    const dialog = controls.current?.closest('[role="dialog"]');
    function rate(event: KeyboardEvent) {
      if (event.repeat || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey || !(event.target instanceof HTMLElement)
        || event.target.closest('input, textarea, select, [contenteditable="true"]')) return;
      if (event.target.closest('[role="dialog"]') !== dialog) return;
      const index = ['1', '2', '3', '4'].indexOf(event.key);
      if (index < 0) return;
      event.preventDefault(); onRate(ratings[index]);
    }
    document.addEventListener('keydown', rate);
    return () => document.removeEventListener('keydown', rate);
  }, [disabled, onRate]);
  return <div className="review-rating" ref={controls}><p>{text.ratingHint}</p><p className="rating-key-hint">{text.ratingKeys}</p>
    <div className="rating-choices">{ratings.map((rating, index) =>
      <Button variant="outline" key={rating} data-rating={rating} aria-keyshortcuts={String(index + 1)} disabled={disabled} onClick={() => onRate(rating)}>
        <kbd aria-hidden="true">{index + 1}</kbd>{text.ratings[index]}</Button>)}</div></div>;
}

function useAvailabilityTimer({ id, runtime, availability, setAvailability, setError, presentationRevision }: {
  readonly id: number; readonly runtime: RuntimeAdapter; readonly availability: ReviewAvailability | null;
  readonly setAvailability: (value: ReviewAvailability | null) => void; readonly setError: (value: string) => void;
  readonly presentationRevision?: number;
}) {
  useEffect(() => {
    if (!availability?.available_at) return;
    let active = true;
    const delay = Math.max(1000, Math.min(2_147_483_647, availability.available_at * 1000 - Date.now() + 1000));
    const timer = window.setTimeout(() => { if (document.visibilityState === 'hidden') return; void runtime.reviewAvailability(id, presentationRevision).then((value) => { if (active) { setAvailability(value); setError(''); } }).catch((cause: unknown) => { if (active) setError(errorMessage(cause)); }); }, delay);
    return () => { active = false; window.clearTimeout(timer); };
  }, [availability, id, runtime, setAvailability, setError, presentationRevision]);
}

function useAvailabilityEvents({ id, runtime, setAvailability, setError, presentationRevision }: {
  readonly id: number; readonly runtime: RuntimeAdapter; readonly setAvailability: (value: ReviewAvailability | null) => void; readonly setError: (value: string) => void;
  readonly presentationRevision?: number;
}) {
  useEffect(() => {
    let active = true, running = false, pending = false;
    async function read() {
      if (!active || document.visibilityState === 'hidden') return;
      if (running) { pending = true; return; }
      running = true;
      try { const value = await runtime.reviewAvailability(id, presentationRevision); if (active) setAvailability(value); }
      catch (cause) { if (active) setError(errorMessage(cause)); }
      finally { running = false; if (pending) { pending = false; void read(); } }
    }
    const resume = () => { void read(); };
    const stop = subscribeReviewEvents(runtime, { changed: resume, resumed: resume, failed: (cause) => setError(errorMessage(cause)) });
    return () => { active = false; stop(); };
  }, [id, runtime, setAvailability, setError, presentationRevision]);
}

function useReviewRating({ id, runtime, text, onSuccess, onBusyChange, presentationRevision }: {
  readonly id: number; readonly runtime: RuntimeAdapter; readonly text: NotebookText; readonly onSuccess: () => void; readonly onBusyChange: (busy: boolean) => void;
  readonly presentationRevision?: number;
}) {
  const [availability, setAvailability] = useState<ReviewAvailability | null>(null);
  const [pending, setPending] = useState<RateRequest | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [blocked, setBlocked] = useState(false);
  const submitting = useRef(false);
  const key = pendingRatingKey(id);
  useEffect(() => {
    let active = true;
    try {
      const request = readPendingRating(id);
      if (request) setPending(request);
    } catch (cause) { setBlocked(true); setError(errorMessage(cause)); }
    void runtime.reviewAvailability(id, presentationRevision).then((value) => { if (active) setAvailability(value); })
      .catch((cause: unknown) => { if (active) setError(errorMessage(cause)); });
    return () => { active = false; };
  }, [id, key, runtime, presentationRevision]);
  useAvailabilityTimer({ id, runtime, availability, setAvailability, setError, presentationRevision });
  useAvailabilityEvents({ id, runtime, setAvailability, setError, presentationRevision });
  async function submit(request: RateRequest) {
    if (submitting.current) return;
    submitting.current = true;
    const revision = pendingReviewRevision();
    setBusy(true); onBusyChange(true); setError('');
    try {
      localStorage.setItem(key, JSON.stringify(request));
      setPending(request);
      const result = await runtime.rateReview(request, presentationRevision);
      if (!result) throw new Error(text.ratingUnavailable);
      if (!removePendingReview(key, revision)) return;
      setPending(null); onSuccess();
    } catch (cause) {
      const message = errorMessage(cause);
      if (cause instanceof RatingRejected) {
        if (!removePendingReview(key, revision)) return;
        setPending(null); setAvailability(null);
        try { setAvailability(await runtime.reviewAvailability(id, presentationRevision)); }
        catch (readError) { setError(`${text.availability[cause.code]}: ${errorMessage(readError)}`); return; }
        setError(`${text.availability[cause.code]}: ${message}`);
      } else setError(message);
    }
    finally { submitting.current = false; setBusy(false); onBusyChange(false); }
  }
  async function refresh() { setError(''); try { setAvailability(await runtime.reviewAvailability(id, presentationRevision)); } catch (cause) { setError(errorMessage(cause)); } }
  return { availability, pending, error, busy: busy || blocked, submit, refresh };
}

export function ReviewRating({ id, runtime, text, enabled, onSuccess, onBusyChange, presentationRevision }: {
  readonly id: number; readonly runtime: RuntimeAdapter; readonly text: NotebookText;
  readonly enabled: boolean; readonly onSuccess: () => void; readonly onBusyChange: (busy: boolean) => void;
  readonly presentationRevision?: number;
}) {
  const { availability, pending, error, busy, submit, refresh } = useReviewRating({ id, runtime, text, onSuccess, onBusyChange, presentationRevision });
  return <RatingBody id={id} text={text} enabled={enabled} availability={availability} pending={pending} error={error} busy={busy} submit={submit} refresh={refresh} presentationRevision={presentationRevision} />;
}

function AvailabilityError({ error, text, pending, busy, availability, refresh }: {
  readonly error: string; readonly text: NotebookText; readonly pending: RateRequest | null; readonly busy: boolean;
  readonly availability: ReviewAvailability | null; readonly refresh: () => Promise<void>;
}) {
  if (!error) return null;
  const retry = !pending && !busy && (!availability || availability.reason);
  return <><p role="alert">{text.reviewError}: {error}</p>{retry && <button onClick={() => { void refresh(); }}>{text.retry}</button>}</>;
}

function presentationChanged(availability: ReviewAvailability | null, revision: number | undefined) {
  return availability !== null && revision !== undefined && revision !== availability.progress.revision;
}

function PresentationConflict({ pending, stale, text }: { readonly pending: RateRequest | null; readonly stale: boolean; readonly text: NotebookText }) {
  return !pending && stale ? <p role="status">{text.availability.conflict}</p> : null;
}

function RatingBody({ id, text, enabled, availability, pending, error, busy, submit, refresh, presentationRevision }: {
  readonly id: number; readonly text: NotebookText; readonly enabled: boolean; readonly availability: ReviewAvailability | null;
  readonly pending: RateRequest | null; readonly error: string; readonly busy: boolean; readonly submit: (request: RateRequest) => Promise<void>;
  readonly refresh: () => Promise<void>;
  readonly presentationRevision?: number;
}) {
  const stale = presentationChanged(availability, presentationRevision);
  let controls;
  if (pending) controls = <button disabled={busy || !enabled} onClick={() => { void submit(pending); }}>{text.retry}</button>;
  else if (availability?.reason) controls = <p>{text.availability[availability.reason]}{availability.available_at != null && `: ${new Date(availability.available_at * 1000).toLocaleString()}`}</p>;
  else controls = <RatingChoices text={text} disabled={!enabled || busy || !availability || stale} onRate={(rating) => {
    if (!availability) return;
    void submit({ operation: crypto.randomUUID(), card_id: id, expected_revision: presentationRevision ?? availability.progress.revision,
      rating, timezone: Intl.DateTimeFormat().resolvedOptions().timeZone });
  }} />;
  return <>
    <AvailabilityError error={error} text={text} pending={pending} busy={busy} availability={availability} refresh={refresh} />
    <PresentationConflict pending={pending} stale={stale} text={text} />
    {controls}
  </>;
}
