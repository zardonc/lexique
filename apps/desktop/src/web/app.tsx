import { useEffect, useState } from 'react';
import { notebookMessages } from '../notebook-content';
import { messages } from '../content';
import { NotebookPanel } from '../notebook';
import { VocabularyEditor } from '../vocabulary-view';
import { useNotebook } from '../use-notebook';
import { useGrammarNotebook } from '../use-grammar-notebook';
import { GrammarEditor } from '../grammar-editor';
import { ReviewQueuePanel } from '../review-queue';
import { ReviewSettingsPanel } from '../review-settings';
import { useLearningCategories } from '../learning-categories';
import { useInterfacePreferences } from '../use-interface-preferences';
import { ToastProvider } from '../components/ui/toast';
import { Button } from '../components/ui/button';
import { Dialog, DialogContent, DialogTitle } from '../components/ui/dialog';
import type { Notebook } from '../use-notebook';
import type { NotebookText } from '../notebook-content';
import type { ReviewCard, RuntimeAdapter } from '../platform/runtime';
import type { WebRuntimeAdapter } from './runtime';
import { WebBackupPanel } from './backup-panel';
import { WebSpeechSettings, WebSpeechStatus } from './speech-settings';
import { WebListeningCard } from './listening-card';
import { WebSyncPanel } from './sync-panel';
import { WebDevicePanel } from './device-panel';
import { WebUpdate } from './pwa';

const labels = {
  zh: { headword: '词头', create: '新建生词', storage: '浏览器存储', pending: '待同步操作',
    listening: '浏览器系统语音（本机设置，保留进度）', settings: '设置', notes: '笔记', review: '复习' },
  en: { headword: 'Headword', create: 'Create vocabulary', storage: 'Browser storage', pending: 'Pending operations',
    listening: 'Browser system speech (local setting, progress retained)', settings: 'Settings', notes: 'Notes', review: 'Review' },
  fr: { headword: 'Mot', create: 'Créer un mot', storage: 'Stockage du navigateur', pending: 'Opérations en attente',
    listening: 'Voix système du navigateur (réglage local, progression conservée)', settings: 'Paramètres', notes: 'Notes', review: 'Révisions' },
};

function WebCards({ runtime, notebook, text, listening, version }: { readonly runtime: RuntimeAdapter; readonly notebook: Notebook;
  readonly text: NotebookText; readonly listening: string; readonly version: number }) {
  const [cards, setCards] = useState<readonly ReviewCard[]>([]), [error, setError] = useState(''), [busy, setBusy] = useState(false);
  const id = notebook.editor?.record?.id;
  useEffect(() => {
    let live = true; setCards([]);
    if (id) void runtime.reviewCards(id).then((result) => { if (live) setCards(result ?? []); }).catch((cause: unknown) => { if (live) setError(String(cause)); });
    return () => { live = false; };
  }, [runtime, id, version]);
  if (!id) return null;
  async function add() {
    setBusy(true); setError('');
    try { setCards(await runtime.addReview(id!) ?? []); }
    catch (cause) { setError(String(cause)); }
    finally { setBusy(false); }
  }
  return <section data-testid="web-cards"><Button disabled={busy || notebook.dirty} onClick={() => { void add(); }}>{text.addReview}</Button>
    {cards.map((card) => <p key={card.id} data-kind={card.kind}>{card.kind === 'listening' ? `${text.listening}: ${listening}` : text.recognition}
      <span className="sr-only"> {card.kind}</span></p>)}{error && <p role="alert">{error}</p>}</section>;
}

function LeaveEditor({ notebook, text, pending, finish }: { readonly notebook: Pick<Notebook, 'busy' | 'save' | 'clear' | 'error'>; readonly text: NotebookText;
  readonly pending: (() => void) | null; readonly finish: (run: boolean) => void }) {
  return <Dialog open={pending !== null} onOpenChange={(open) => { if (!open) finish(false); }}><DialogContent>
    <DialogTitle>{text.unsaved}</DialogTitle><p>{text.discardWarning}</p><div className="actions">
      <Button disabled={notebook.busy} onClick={() => { void notebook.save().then((saved) => { if (saved) finish(true); }); }}>{text.save}</Button>
      <Button disabled={notebook.busy} onClick={() => { notebook.clear(); finish(true); }}>{text.notesText.cancel}</Button>
      <Button disabled={notebook.busy} onClick={() => finish(false)}>{text.back}</Button></div>
      {notebook.error && <p role="alert">{notebook.error}</p>}
    </DialogContent></Dialog>;
}

function LearningPage({ host, version, locale, onDirty }: { readonly host: WebRuntimeAdapter; readonly version: number; readonly locale: keyof typeof labels;
  readonly onDirty: (dirty: boolean) => void }) {
  const runtime = host.adapter, notebook = useNotebook(runtime), grammar = useGrammarNotebook(runtime);
  const categories = useLearningCategories(runtime, version + notebook.version + grammar.version);
  const [headword, setHeadword] = useState(''), [pending, setPending] = useState<(() => void) | null>(null);
  const [mutationVersion, setMutationVersion] = useState(0), text = notebookMessages[locale], label = labels[locale];
  useEffect(() => {
    const editor = notebook.editor, known = categories.categories;
    if (!editor || !known || editor.category_ids.every((id) => known.some((category) => category.id === id))) return;
    if (notebook.dirty) notebook.editCategories(editor.category_ids.filter((id) => known.some((category) => category.id === id)));
    else void notebook.refresh();
  }, [categories.categories, notebook.editor]);
  const dirty = notebook.dirty || grammar.dirty;
  useEffect(() => { onDirty(dirty || Boolean(headword.trim())); }, [dirty, headword, onDirty]);
  function prepare(action: () => void) { if (dirty) setPending(() => action); else action(); }
  function finish(run: boolean) { const action = pending; setPending(null); if (run) action?.(); }
  return <><div className="notebook-workspace" data-detail={Boolean(notebook.editor)}><div className="learning-list-pane">
    <form onSubmit={(event) => { event.preventDefault(); prepare(() => { grammar.clear(); notebook.createManual(headword); setHeadword(''); }); }}>
      <label>{label.headword}<input value={headword} onChange={(event) => setHeadword(event.target.value)} /></label>
      <Button disabled={!headword.trim()} type="submit">{label.create}</Button></form>
    <Button onClick={() => prepare(() => { notebook.clear(); grammar.create(); })}>{text.notesText.create}</Button>
    <NotebookPanel runtime={runtime} version={version + notebook.version + grammar.version + mutationVersion} text={text} categories={categories}
      active={notebook.editor?.record ?? grammar.editor?.record ?? null} dirty={dirty} onOpen={(record) => { prepare(() => {
        if ('headword' in record) { grammar.clear(); notebook.open(record); } else { notebook.clear(); grammar.open(record); }
      }); }}
      onMutation={(action) => { prepare(() => { void action().then((saved) => { if (saved) setMutationVersion((v) => v + 1); }); }); }}
      onScopeChange={prepare} onCreateGrammar={() => prepare(() => { notebook.clear(); grammar.create(); })} />
    </div><div className="notebook-detail"><VocabularyEditor notebook={notebook} runtime={runtime} text={text} categories={categories}
      viewExisting={() => { if (notebook.existing) notebook.open(notebook.existing); }} onReviewChanged={() => setMutationVersion((v) => v + 1)} />
      <GrammarEditor notebook={grammar} runtime={runtime} text={text} categories={categories} onChanged={() => setMutationVersion((v) => v + 1)} />
      <WebCards runtime={runtime} notebook={notebook} text={text} listening={label.listening} version={version} /></div></div>
      <LeaveEditor notebook={grammar.editor ? grammar : notebook} text={text} pending={pending} finish={finish} /></>;
}

export function WebApp({ host, databaseStatus }: { readonly host: WebRuntimeAdapter; readonly databaseStatus: string }) {
  const preferences = useInterfacePreferences(host.adapter), { locale, theme } = preferences.value;
  const [version, setVersion] = useState(0), [storage, setStorage] = useState(''), [pending, setPending] = useState(0), [page, setPage] = useState<'notes' | 'review' | 'settings'>('notes');
  const [error, setError] = useState('');
  const [dirty, setDirty] = useState(false);
  const [settingsDirty, setSettingsDirty] = useState(false);
  const [settingsDestination, setSettingsDestination] = useState<typeof page | null>(null);
  function navigate(destination: typeof page) {
    if (destination === page) return;
    if (page === 'settings' && settingsDirty) setSettingsDestination(destination);
    else setPage(destination);
  }
  function finishSettings(leave: boolean) {
    const destination = settingsDestination; setSettingsDestination(null);
    if (leave && destination) { setSettingsDirty(false); setPage(destination); }
  }
  useEffect(() => { let stop: (() => void) | undefined; void host.adapter.onReviewChanged(() => setVersion((v) => v + 1)).then((value) => { stop = value; }); return () => stop?.(); }, [host]);
  useEffect(() => {
    void host.storageStatus()
      .then((status) => (status === 'persistent' ? status : host.requestPersistence()))
      .then(setStorage)
      .catch((cause: unknown) => setError(String(cause)));
  }, [host]);
  useEffect(() => { void host.pendingCount().then(setPending).catch((cause: unknown) => setError(String(cause))); }, [host, version]);
  const text = messages[locale], label = labels[locale];
  return <div className="app web-app" data-theme={theme}><ToastProvider locale={locale}>
    <header className="app-header"><strong>Lexique</strong><label>{text.language}<select aria-label="Language" value={locale} disabled={preferences.disabled}
      onChange={(event) => { void preferences.choose({ ...preferences.value, locale: event.target.value as typeof locale }); }}>
      <option value="zh">中文</option><option value="en">English</option><option value="fr">Français</option></select></label></header>
    <nav className="web-navigation">{(['notes', 'review', 'settings'] as const).map((value) => <Button key={value} onClick={() => navigate(value)}>{label[value]}</Button>)}</nav>
    <WebUpdate host={host} dirty={dirty || settingsDirty} pending={pending} locale={locale} /><main id="main-content" className="workspace" tabIndex={-1}><h1>{label[page]}</h1>
      {page === 'settings' && <><WebDevicePanel host={host} locale={locale} /><WebSyncPanel host={host} locale={locale} /><WebSpeechSettings speech={host.speech} locale={locale} /><ReviewSettingsPanel onDirty={setSettingsDirty} navigation={{ pending: settingsDestination !== null, finish: finishSettings }} runtime={host.adapter} locale={locale} /><WebBackupPanel host={host} locale={locale} /><label>{text.theme}<select aria-label="Theme" value={theme} onChange={(event) => { void preferences.choose({ ...preferences.value, theme: event.target.value as typeof theme }); }}>
        <option value="neo_ink">Neo-Ink</option><option value="e_ink">E-Ink</option><option value="gray_eink">Grayscale E-Ink</option></select></label>
      </>}{page === 'review' && <ReviewQueuePanel runtime={host.adapter} locale={locale} text={notebookMessages[locale]}
        listening={(props) => <WebListeningCard key={props.card.id} {...props} speech={host.speech} locale={locale} />} />}
      <div hidden={page !== 'notes'}><LearningPage host={host} version={version} locale={locale} onDirty={setDirty} /></div>
      {page !== 'settings' && <WebSpeechStatus speech={host.speech} locale={locale} />}
      <p role="status" data-testid="web-storage">{label.storage}: {storage}</p><p role="status" data-testid="web-pending">{label.pending}: {pending}</p>
      {databaseStatus && <p role="alert">{databaseStatus}</p>}{(error || preferences.error) && <p role="alert">{error || preferences.error}</p>}
    </main></ToastProvider></div>;
}
