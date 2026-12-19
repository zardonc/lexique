import { ExampleSpeechGroup } from './example-speech';
import { useEffect, useState } from 'react';
import { messages } from './content';
import type { Messages } from './content';
import { Navigation } from './navigation';
import { DictionaryPanel, RecordOriginal } from './dictionary';
import { RuntimeStatusPanel } from './runtime-status';
import type { RuntimeAdapter } from './platform/runtime';
import { useNotebook } from './use-notebook';
import { NotebookPanel } from './notebook';
import { VocabularyEditor } from './vocabulary-view';
import { notebookMessages } from './notebook-content';
import { LeaveDialog, useLeaveGuard } from './leave-guard';
import { ReviewQueuePanel } from './review-queue';
import { useBatchReview } from './use-batch-review';
import { BatchProgress } from './batch-progress';
import { ConjugationPanel } from './conjugation';
import { useLookupNavigation } from './conjugation-navigation';
import { LookupInputPanel } from './lookup-input';
import { useSelectionInput } from './use-selection-input';
import { lookupInputMessages } from './lookup-input-content';
import { useInterfacePreferences } from './use-interface-preferences';
import { BackupSettings } from './backup-settings';
import { StartupFeedback, StartupScreen, useStartup } from './startup';
import type { StartupStatus } from './platform/backup';
import { RestoreScreen, useFormalRestore } from './backup-restore';
import type { FormalRestore } from './backup-restore';
import { useGrammarNotebook } from './use-grammar-notebook';
import { GrammarEditor } from './grammar-editor';
import { Button } from './components/ui/button';
import { useLearningCategories } from './learning-categories';
import type { NotebookMutation } from './learning-categories';
import { errorMessage } from './platform/vocabulary';
import { SettingsShell } from './settings-shell';
import { CommandBar } from './command-bar';
import { ToastProvider, useToast } from './components/ui/toast';
import { PanelLeftClose, PanelLeftOpen } from 'lucide-react';
import { conjugationMessages } from './conjugation-content';
import { WindowTitlebar } from './window-titlebar';
import { useSync } from './use-sync';
import { useSyncConflicts } from './use-sync-conflicts';
import { SyncSettings } from './sync-settings';
import { SyncSidebar } from './sync-sidebar';
import { SyncConflicts } from './sync-conflicts';
import { syncMessages } from './sync-content';

const languageTags = { zh: 'zh-CN', en: 'en', fr: 'fr' } as const;

interface HeaderProps {
  readonly text: Messages;
  readonly preferences: ReturnType<typeof useInterfacePreferences>;
  readonly onLocal: () => void;
  readonly selectionError: string;
  readonly navigation: ReturnType<typeof useLookupNavigation>;
}

function displayedApproximate(navigation: HeaderProps['navigation']): boolean {
  if (navigation.page === 0) return navigation.dictionaryApproximate;
  return navigation.page === 1 && navigation.conjugation.result?.match_kind === 'approximate' && navigation.conjugation.result.tables.length > 0;
}

function Header({ text, preferences, onLocal, selectionError, navigation }: HeaderProps) {
  const notify = useToast();
  const conjugationText = conjugationMessages[preferences.value.locale];
  const currentKey = navigation.page === 1 ? navigation.conjugation.key : navigation.page === 0
    ? navigation.dictionaryRequest?.key ?? navigation.dictionaryKey : undefined;
  useEffect(() => { if (preferences.state === 'saved') notify(preferences.text.saved); }, [preferences.state, preferences.text.saved, notify]);
  return <header className="topbar"><CommandBar text={text} conjugationText={conjugationText} conjugationPage={navigation.page === 1} currentKey={currentKey} selectionLabel={lookupInputMessages[preferences.value.locale].local}
    approximate={displayedApproximate(navigation)}
    onLocal={onLocal} onDictionary={navigation.searchDictionary} onConjugation={navigation.searchConjugation} />
    <div className="interface-preferences-state" id="interface-preferences-state">
    <p aria-live="polite">{preferences.message}</p>
    {preferences.error && <div role="alert">{preferences.text.failed}: {preferences.error}
      <button disabled={preferences.busy} onClick={preferences.retry}>{preferences.text.retry}</button></div>}
  </div>{selectionError && <p role="alert">{selectionError}</p>}</header>;
}

export function App({ runtime }: { readonly runtime: RuntimeAdapter }) {
  const startup = useStartup(runtime), restore = useFormalRestore(runtime, startup);
  if (restore.active) return <RestoreScreen runtime={runtime} restore={restore} startup={startup} />;
  return startup.status?.state === 'ready' && !startup.error && !startup.pending ? <LearningApp runtime={runtime} startup={startup.status} restore={restore} /> : <StartupScreen runtime={runtime} startup={startup} restore={restore} />;
}

function useLearningState(runtime: RuntimeAdapter) {
  const preferences = useInterfacePreferences(runtime);
  const { locale, theme } = preferences.value;
  const [collapsed, setCollapsed] = useState(() => matchMedia('(max-width: 820px)').matches), [backupPaused, setBackupPaused] = useState(false);
  useEffect(() => {
    const compact = matchMedia('(max-width: 820px)'), collapse = () => { if (compact.matches) setCollapsed(true); };
    compact.addEventListener('change', collapse); return () => compact.removeEventListener('change', collapse);
  }, []);
  const [notesBusy, setNotesBusy] = useState(false), [categoryVersion, setCategoryVersion] = useState(0), [mutationError, setMutationError] = useState('');
  const batch = useBatchReview(runtime);
  const sync = useSync(runtime, batch.reset);
  const syncConflicts = useSyncConflicts(runtime, sync);
  const [settingsGroup, setSettingsGroup] = useState('interface');
  const [reviewVersion, setReviewVersion] = useState(0);
  const reviewChanged = () => setReviewVersion((value) => value + 1);
  const text = messages[locale], notebookText = notebookMessages[locale];
  const notebook = useNotebook(runtime);
  const grammar = useGrammarNotebook(runtime), categories = useLearningCategories(runtime, categoryVersion);
  const clearEditors = () => { notebook.clear(); grammar.clear(); syncConflicts.clear(); };
  const editor = { ...(syncConflicts.selected ? syncConflicts : grammar.editor ? grammar : notebook), busy: notebook.busy || grammar.busy || sync.busy, clear: clearEditors };
  const guard = useLeaveGuard(runtime, editor, batch.working || notesBusy);
  const scopeChange = (action: () => void) => guard.request(() => { clearEditors(); action(); });
  const navigation = useLookupNavigation(scopeChange);
  const mutate: NotebookMutation = (action) => {
    const refreshEditor = !editor.dirty;
    guard.request(() => {
      setNotesBusy(true); setMutationError('');
      void action().then(async (changed) => {
        if (!changed) return;
        setCategoryVersion((value) => value + 1); reviewChanged();
        if (refreshEditor) await Promise.all([notebook.refresh(), grammar.refresh()]);
      }).catch((cause: unknown) => setMutationError(errorMessage(cause))).finally(() => setNotesBusy(false));
    });
  };
  const page = navigation.page;
  const selection = useSelectionInput(runtime, { page, locale }, navigation.openInput);
  useEffect(() => {
    if (sync.version === 0) return;
    setCategoryVersion((value) => value + 1); reviewChanged();
    if (!editor.dirty) void Promise.all([notebook.refresh(), grammar.refresh()]);
  }, [sync.version]);
  useEffect(() => { document.documentElement.lang = languageTags[locale]; }, [locale]);
  return { preferences, locale, theme, collapsed, backupPaused, notesBusy, mutationError, reviewVersion, reviewChanged, text, notebookText,
    notebook, grammar, categories, editor, guard, navigation, page, selection, mutate, scopeChange, batch, setBackupPaused,
    sync, syncConflicts, settingsGroup, setSettingsGroup,
    openSyncSettings: () => scopeChange(() => { setSettingsGroup('sync'); navigation.changePage(7); }),
    toggleCollapsed: () => setCollapsed((value) => !value) };
}

function NotebookPage({ runtime, state, onDetail }: { readonly runtime: RuntimeAdapter; readonly state: ReturnType<typeof useLearningState>; readonly onDetail: () => void }) {
  const { notebook, grammar, categories, mutate, scopeChange, reviewVersion, notebookText, batch } = state;
  return <NotebookPanel runtime={runtime} version={notebook.version + grammar.version + reviewVersion} text={notebookText} batch={batch}
    categories={categories} onMutation={mutate} onScopeChange={scopeChange} active={grammar.editor?.record ?? notebook.editor?.record ?? null} dirty={state.editor.dirty}
    onCreateGrammar={() => scopeChange(() => { grammar.create(); onDetail(); })}
    onOpen={(record) => scopeChange(() => { if ('title' in record) grammar.open(record); else notebook.open(record); onDetail(); })} />;
}

function LearningPage({ runtime, state, onDetail }: { readonly runtime: RuntimeAdapter; readonly state: ReturnType<typeof useLearningState>; readonly onDetail: () => void }) {
  const notify = useToast();
  const { page, locale, text, notebookText, notebook, grammar, navigation, scopeChange, guard } = state;
  if (page === 0) return <DictionaryPanel runtime={runtime} text={text.dictionary} notebookText={notebookText} version={notebook.version}
    preserveExcerpt={notebook.preservesExcerpt} locale={locale} initial={navigation.dictionary} request={navigation.dictionaryRequest} onConjugation={navigation.openConjugation}
    onExcerpt={(result, record) => { const start = () => { grammar.clear(); notebook.beginExcerpt(result, record); }; if (notebook.editor?.snapshot.headword === result.entries[0]?.key && !notebook.excerpt && !notebook.busy) start(); else guard.request(start); }} onCollect={(result) => scopeChange(() => { notebook.collect(result); notify(notebookText.draftReady); })}
    onOpen={(record) => scopeChange(() => notebook.open(record))} beforeSearch={navigation.beforeSearch} onQuery={navigation.setDictionaryKey} onApproximate={navigation.setDictionaryApproximate} />;
  if (page === 1) return <ConjugationPanel runtime={runtime} locale={locale} initial={navigation.conjugation} request={navigation.conjugationRequest} onChange={navigation.setConjugation} onDictionary={navigation.openDictionary} />;
  if (page === 2) return <NotebookPage runtime={runtime} state={state} onDetail={onDetail} />;
  if (page === 3) return <ReviewQueuePanel runtime={runtime} locale={locale} text={notebookText} />;
  if (page === 5) return null;
  if (page === 7) return null;
  if (page === 8) return <SyncConflicts runtime={runtime} editor={state.syncConflicts} sync={state.sync} locale={locale} beforeChange={guard.request} />;
  return <div className="empty-state"><p>{text.pending[page]}</p></div>;
}

function EditorPanels({ runtime, state }: { readonly runtime: RuntimeAdapter; readonly state: ReturnType<typeof useLearningState> }) {
  const { notebook, grammar, categories, notebookText, reviewChanged, scopeChange, page, text, guard, mutationError } = state;
  return <><VocabularyEditor notebook={notebook} categories={categories} text={notebookText} runtime={runtime} onReviewChanged={reviewChanged} viewExisting={() => {
    if (notebook.existing) { const record = notebook.existing; scopeChange(() => notebook.open(record)); }
  }} />
    <GrammarEditor notebook={grammar} categories={categories} runtime={runtime} text={notebookText} onChanged={reviewChanged} />
    {page === 2 && notebook.editor?.snapshot.reference && <RecordOriginal reference={notebook.editor.snapshot.reference}
      runtime={runtime} text={text.dictionary} title={notebookText.original} />}
    {guard.error && <p role="alert">{notebookText.closeError}: {guard.error}</p>}
    {mutationError && <p role="alert">{notebookText.notesText.categoryError}: {mutationError}</p>}</>;
}

function LearningPanels({ runtime, state }: { readonly runtime: RuntimeAdapter; readonly state: ReturnType<typeof useLearningState> }) {
  const { page, scopeChange, notebookText } = state;
  const [showList, setShowList] = useState(false);
  const hasEditor = Boolean(state.notebook.editor || state.grammar.editor);
  useEffect(() => {
    if (page !== 2) return;
    document.querySelector<HTMLElement>(showList ? '.notes-tabs [aria-selected="true"]' : '.notebook-detail #personal-notes, .notebook-detail #grammar-title')?.focus();
  }, [showList]);
  return <div className={page === 2 ? 'notebook-workspace' : undefined} data-detail={hasEditor && !showList}>
        <div className="learning-list-pane"><div key={page} className="lx-enter"><LearningPage runtime={runtime} state={state} onDetail={() => setShowList(false)} /></div>
          {page === 2 && hasEditor && <Button className="notebook-open-detail" variant="outline" onClick={() => setShowList(false)}>{notebookText.edit}</Button>}
        </div>
        <div className="notebook-detail">
          {hasEditor && <div className="notebook-editor-toolbar">
            {page === 2 && <Button className="notebook-back" variant="outline" onClick={() => setShowList(true)}>{notebookText.backToList}</Button>}
            <Button variant="ghost" disabled={state.editor.busy} onClick={() => scopeChange(() => {})}>{notebookText.notesText.cancel}</Button>
          </div>}
          <EditorPanels runtime={runtime} state={state} />
        </div>
      </div>;
}

function LearningContent({ runtime, state, restore }: {
  readonly runtime: RuntimeAdapter; readonly state: ReturnType<typeof useLearningState>; readonly restore: FormalRestore;
}) {
  const { page, locale, text, preferences, backupPaused, notesBusy, scopeChange, batch, navigation, selection, notebookText } = state;
  const [inputOpened, setInputOpened] = useState(false);
  const { settingsGroup, setSettingsGroup } = state;
  useEffect(() => { if (page === 5) setInputOpened(true); }, [page]);
  return <section className="page-content" aria-labelledby="main-page-heading">
    <SettingsShell runtime={runtime} locale={locale} text={text} preferences={preferences} visible={page === 7} disabled={backupPaused || notesBusy}
      group={settingsGroup} onGroup={setSettingsGroup} sync={<SyncSettings runtime={runtime} sync={state.sync} locale={locale} visible={page === 7 && settingsGroup === 'sync'} onConflicts={() => navigation.changePage(8)} />}
      backup={<BackupSettings runtime={runtime} locale={locale} beforeStart={scopeChange} onPause={state.setBackupPaused} onResolved={batch.confirmPending} visible={page === 7 && settingsGroup === 'backup'} restore={restore} />} />
    <fieldset className="backup-controls" disabled={backupPaused || notesBusy}>
      <LearningPanels runtime={runtime} state={state} />
      {inputOpened && <div hidden={page !== 5}><LookupInputPanel runtime={runtime} locale={locale} selection={selection.input} onCancel={selection.cancel} onDictionary={navigation.openDictionaryResult}
        onConjugation={navigation.searchConjugation}
        onSettings={() => { setSettingsGroup('services'); navigation.changePage(7); }}
        onOcrSettings={() => { setSettingsGroup('ocr'); navigation.changePage(7); }} visible={page === 5} /></div>}
      <BatchProgress batch={batch} text={notebookText} />
    </fieldset>
  </section>;
}

function LearningApp({ runtime, startup, restore }: { readonly runtime: RuntimeAdapter; readonly startup: StartupStatus; readonly restore: FormalRestore }) {
  const state = useLearningState(runtime);
  const { preferences, locale, theme, collapsed, backupPaused, notesBusy, text, notebookText, editor, guard, navigation, page, selection } = state;
  const ToggleIcon = collapsed ? PanelLeftOpen : PanelLeftClose;
  return <ExampleSpeechGroup><div className="app" data-theme={theme} data-collapsed={collapsed}>
    <ToastProvider locale={locale}>
    <a className="skip-link" href="#main-content">{text.skip}</a>
    <div className="app-header"><WindowTitlebar runtime={runtime} locale={locale}>
      <Button className="nav-toggle" variant="ghost" size="icon" disabled={backupPaused || notesBusy} aria-label={collapsed ? text.expand : text.collapse} aria-expanded={!collapsed} onClick={state.toggleCollapsed}><ToggleIcon size={18} aria-hidden="true" /></Button>
    </WindowTitlebar><fieldset className="backup-controls" disabled={backupPaused || notesBusy}><Header text={text} preferences={preferences} navigation={navigation} onLocal={selection.local} selectionError={selection.error} /></fieldset></div>
    <Navigation text={text} selected={page} collapsed={collapsed} disabled={backupPaused || notesBusy} onSelect={navigation.changePage}
      footer={<SyncSidebar sync={state.sync} locale={locale} localeReady={!preferences.disabled} disabled={backupPaused || notesBusy} onSettings={state.openSyncSettings} onConflicts={() => navigation.changePage(8)} />} />
    <div className="workspace">
      <main id="main-content" tabIndex={-1}>
        {page !== 5 && <h1 id="main-page-heading">{page === 8 ? syncMessages[locale].conflicts : text.modules[page]}</h1>}<StartupFeedback runtime={runtime} status={startup} locale={locale} />
        <LearningContent runtime={runtime} state={state} restore={restore} /><RuntimeStatusPanel runtime={runtime} text={text} />
      </main>
    </div>
    <LeaveDialog guard={guard} notebook={editor} text={notebookText} />
    </ToastProvider>
  </div></ExampleSpeechGroup>;
}
