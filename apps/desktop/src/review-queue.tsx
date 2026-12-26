import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import { useReviewQueue } from './use-review-queue';
import { ReviewScopeSelector, useReviewScope } from './use-review-scope';
import type { Locale } from './content';
import type { SpeechAudio } from './platform/speech';
import type { NotebookText } from './notebook-content';
import type { QueueView, RuntimeAdapter } from './platform/runtime';
import { UndoRejected } from './platform/review-data';
import { errorMessage } from './platform/vocabulary';
import { QueueReviewCard } from './review-cards';
import { pendingReviewRevision, pendingUndoKey, readPendingUndo, removePendingReview } from './pending-review-requests';

const messages = {
  zh: { loading: '正在读取复习队列', preview: '浏览器预览无法读取复习队列。', done: '本轮完成', chooseScope: '请选择复习范围', emptyScope: '此范围内没有已加入复习的生词', waiting: '尚未到期', quota: '今日额度已用完', verifying: '听音待校验', error: '队列读取失败', retry: '刷新队列', undo: '撤销最近评分', undoError: '撤销失败', rebuilt: '旧版评分已撤销，队列顺序可能变化。', counts: (count: number) => `待复习：${count} 张` },
  en: { loading: 'Loading review queue', preview: 'Review queue is unavailable in browser preview.', done: 'Review complete', chooseScope: 'Choose a review scope', emptyScope: 'No enrolled vocabulary in this scope', waiting: 'Not due yet', quota: 'Daily limit reached', verifying: 'Audio awaiting verification', error: 'Could not load review queue', retry: 'Refresh queue', undo: 'Undo last rating', undoError: 'Could not undo rating', rebuilt: 'Earlier rating undone. The queue order may change.', counts: (count: number) => `Cards remaining: ${count}` },
  fr: { loading: 'Chargement de la file', preview: 'La file est indisponible dans l’aperçu web.', done: 'Révision terminée', chooseScope: 'Choisissez un périmètre', emptyScope: 'Aucun vocabulaire inscrit dans ce périmètre', waiting: 'Pas encore à réviser', quota: 'Limite quotidienne atteinte', verifying: 'Audio en attente de vérification', error: 'Lecture de la file impossible', retry: 'Actualiser la file', undo: 'Annuler la dernière évaluation', undoError: 'Annulation impossible', rebuilt: 'Ancienne évaluation annulée. L’ordre de la file peut changer.', counts: (count: number) => `Cartes restantes : ${count}` },
} as const;

export type ListeningRenderer = (props: Parameters<typeof QueueReviewCard>[0]) => ReactNode;


function QueueCard({ view, audio, runtime, text, refresh, skip, listening }: { readonly view: QueueView; readonly audio: SpeechAudio | null; readonly runtime: RuntimeAdapter; readonly text: NotebookText; readonly refresh: () => Promise<void>; readonly skip: (id: number) => void; readonly listening?: ListeningRenderer }) {
  const card = view.queue.cards[0];
  const record = view.record;
  if (!card || !record) return null;
  if (card.kind === 'listening' && listening) return listening({ card, record, runtime, text, progressRevision: view.window[0].progress.revision,
    audio: null, onRated: () => { void refresh(); }, onSkip: () => skip(card.id) });
  if (card.kind === 'listening' && !audio) return null;
  return <QueueReviewCard key={card.id} card={card} record={record} runtime={runtime} text={text} progressRevision={view.window[0].progress.revision} audio={card.kind === 'listening' ? audio : null} onRated={() => { void refresh(); }} onSkip={() => skip(card.id)} />;
}

function emptyMessage(view: QueueView, labels: (typeof messages)[Locale], text: NotebookText) {
  const reasons = { needs_selection: labels.chooseScope, empty_scope: labels.emptyScope, paused: text.availability.paused,
    quota: labels.quota, clock: text.availability.clock, deferred: text.availability.deferred, due: labels.waiting };
  if (view.queue.reason) return reasons[view.queue.reason];
  if (view.audio_error) return labels.error;
  if (view.summary.audio_pending_count > 0) return text.listeningPending;
  if (view.summary.verification_pending) return labels.verifying;
  return labels.done;
}

function showVerificationNotice(view: QueueView) {
  return view.summary.verification_pending && Boolean(view.queue.cards.length > 0 || view.summary.audio_pending_count > 0 || view.queue.reason || view.audio_error);
}

function ReadyQueue({ view, audio, runtime, text, refresh, labels, skip, listening }: { readonly view: QueueView; readonly audio: SpeechAudio | null; readonly runtime: RuntimeAdapter; readonly text: NotebookText; readonly refresh: () => Promise<void>; readonly labels: (typeof messages)[Locale]; readonly skip: (id: number) => void; readonly listening?: ListeningRenderer }) {
  return <>{view.audio_error && <p role="alert">{text.playbackError}: {view.audio_error}</p>}
    {view.summary.unknown_legacy && <p role="status">{text.unknownLegacyRepair}</p>}
    {showVerificationNotice(view) && <p role="status">{labels.verifying}</p>}
    {view.queue.cards.length > 0 && <p role="status">{labels.counts(view.summary.admitted_count)}</p>}
    {view.queue.cards.length > 0 && view.summary.admitted_count === 0 && view.queue.reason && <p role="status">{emptyMessage(view, labels, text)}</p>}
    {view.queue.cards.length ? <QueueCard view={view} audio={audio} runtime={runtime} text={text} refresh={refresh} skip={skip} listening={listening} /> :
      <p role="status">{emptyMessage(view, labels, text)}
        {view.queue.available_at != null && `: ${new Date(view.queue.available_at * 1000).toLocaleString()}`}</p>}</>;
}

export function ReviewQueuePanel({ runtime, locale, text, listening }: { readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly text: NotebookText; readonly listening?: ListeningRenderer }) {
  const labels = messages[locale];
  const [rebuilt, setRebuilt] = useState(false);
  const [ratingVersion, setRatingVersion] = useState(0);
  const [completed, setCompleted] = useState(false);
  const scope = useReviewScope(runtime);
  const { view, audio, status, error, refresh, next, retry, skip } = useReviewQueue(runtime, text.listeningPending, { ...scope, browserListening: Boolean(listening) });
  useEffect(() => { if (!scope.pending) setCompleted(false); }, [scope.pending]);
  async function rated() { setCompleted(true); setRatingVersion((version) => version + 1); await next(); if (await scope.applyPending()) setCompleted(false); }
  async function skipped(id: number) { if (scope.busy) return; setCompleted(true); skip(id); if (await scope.applyPending()) setCompleted(false); }
  return <section className="review-workspace" aria-label={labels.loading}>
    <div className="review-scope-bar"><ReviewScopeSelector state={scope} locale={locale} hasCard={!completed && Boolean(view?.queue.cards.length)} /></div>
    <div className="review-stage">
    {status === 'loading' && <p role="status">{labels.loading}</p>}
    {status === 'preview' && <p>{labels.preview}</p>}
    {error && <p role="alert">{labels.error}: {error}</p>}
    {view && !scope.busy && !completed && <ReadyQueue view={view} audio={audio} runtime={runtime} text={text} refresh={rated} labels={labels} skip={(id) => { void skipped(id); }} listening={listening} />}
    {rebuilt && <p role="status">{labels.rebuilt}</p>}
    </div>
    <QueueActions status={status} view={view} runtime={runtime} text={text} labels={labels} refresh={refresh} retry={retry} setRebuilt={setRebuilt} ratingVersion={ratingVersion} />
  </section>;
}

function QueueActions({ status, view, runtime, text, labels, refresh, retry, setRebuilt, ratingVersion }: {
  readonly status: string; readonly view: QueueView | null; readonly runtime: RuntimeAdapter; readonly text: NotebookText;
  readonly labels: (typeof messages)[Locale]; readonly refresh: () => Promise<void>; readonly setRebuilt: (value: boolean) => void;
  readonly retry: () => void;
  readonly ratingVersion: number;
}) {
  return <div className="actions">{status !== 'preview' && status !== 'loading' && <UndoRating runtime={runtime} labels={labels} refresh={refresh} onRebuilt={setRebuilt} ratingVersion={ratingVersion} />}
    {(status === 'error' || view?.audio_error) && <button onClick={retry}>{text.retry}</button>}
    {view?.audio_pending && view.audio_vocabulary_id !== null && <MissingAudio runtime={runtime} text={text} id={view.audio_vocabulary_id} />}</div>;
}

function MissingAudio({ runtime, text, id }: { readonly runtime: RuntimeAdapter; readonly text: NotebookText; readonly id: number }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  async function retry() {
    setBusy(true); setError('');
    try { if (await runtime.retryMissingSpeech(id) === null) throw new Error(text.preview); }
    catch (cause) { setError(errorMessage(cause)); }
    finally { setBusy(false); }
  }
  return <>{error && <p role="alert">{error}</p>}<button disabled={busy} onClick={() => { void retry(); }}>{text.retry} · {text.listeningPending}</button></>;
}

function UndoRating({ runtime, labels, refresh, onRebuilt, ratingVersion }: { readonly runtime: RuntimeAdapter; readonly labels: (typeof messages)[Locale]; readonly refresh: () => Promise<void>; readonly onRebuilt: (value: boolean) => void; readonly ratingVersion: number }) {
  const [target, setTarget] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);
  useEffect(() => {
    let active = true;
    try { setPending(localStorage.getItem(pendingUndoKey) !== null); }
    catch (cause) { setError(errorMessage(cause)); }
    void runtime.undoTarget().then((value) => { if (active) setTarget(value); }).catch((cause: unknown) => { if (active) setError(errorMessage(cause)); });
    return () => { active = false; };
  }, [runtime, ratingVersion]);
  async function clearRejected(revision: number) {
    try { if (!removePendingReview(pendingUndoKey, revision)) return; setPending(false); setTarget(await runtime.undoTarget()); }
    catch (cause) { setError(errorMessage(cause)); }
  }
  async function undo() {
    const revision = pendingReviewRevision();
    setBusy(true); setError('');
    try {
      const key = pendingUndoKey;
      const pending = readPendingUndo(target);
      localStorage.setItem(key, JSON.stringify(pending));
      setPending(true);
      const result = await runtime.undoReview(pending.operation, pending.ratingOperation);
      if (!result) throw new Error('Native undo unavailable');
      if (!removePendingReview(key, revision)) return;
      onRebuilt(result.queue_rebuilt);
      setPending(false);
      setTarget(null);
      await refresh();
    } catch (cause) {
      setError(errorMessage(cause));
      if (cause instanceof UndoRejected) await clearRejected(revision);
    }
    finally { setBusy(false); }
  }
  return <>{error && <p role="alert">{labels.undoError}: {error}</p>}<button disabled={busy || (!target && !pending)} onClick={() => { void undo(); }}>{labels.undo}</button></>;
}
