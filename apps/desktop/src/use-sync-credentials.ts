import { useCallback, useEffect, useRef, useState } from 'react';
import type { SyncAction, SyncProvider } from './platform/sync';
import type { SyncController } from './use-sync';
import { isSyncConnected, resolveLoginMode, validateCredentialDraft } from './sync-credentials';
import type { CredentialErrorKey } from './sync-credentials';

export type PendingCredentialSwitch =
  | { readonly kind: 'save'; readonly clientId: string; readonly clientSecret: string; readonly loginAfter: boolean }
  | { readonly kind: 'reset' };

function needsInitialConfiguration(view: SyncController['view']): boolean {
  if (!view || view.cleanup_pending) return false;
  if (view.state === 'configuration_needed') return true;
  return !view.default_client_available && view.client_mode !== 'byo' && !isSyncConnected(view);
}

function buildClientAction(id: string | null, secret: string | null, provider: SyncProvider): SyncAction {
  if (provider === 'onedrive' && id !== null) return { action: 'client', client_id: id, client_secret: null };
  return id === null || secret === null
    ? { action: 'client', client_id: null, client_secret: null }
    : { action: 'client', client_id: id, client_secret: secret };
}

function useDraftLifecycle({ visible, advancedOpen, view, setAdvancedOpen, clearDraft, onHide }: {
  readonly visible: boolean; readonly advancedOpen: boolean; readonly view: SyncController['view'];
  readonly setAdvancedOpen: (open: boolean) => void; readonly clearDraft: () => void; readonly onHide: () => void;
}) {
  const previousMustConfigure = useRef(false);
  const previousConnected = useRef(false);
  const connected = isSyncConnected(view);
  const cleanupPending = Boolean(view?.cleanup_pending);
  const mustConfigure = needsInitialConfiguration(view);

  useEffect(() => {
    if (mustConfigure && !previousMustConfigure.current) setAdvancedOpen(true);
    previousMustConfigure.current = mustConfigure;
  }, [mustConfigure, setAdvancedOpen]);

  useEffect(() => {
    if (!visible || !advancedOpen) clearDraft();
    if (!visible) onHide();
  }, [visible, advancedOpen, clearDraft, onHide]);

  useEffect(() => {
    if (cleanupPending) {
      clearDraft();
      onHide();
    }
  }, [cleanupPending, clearDraft, onHide]);

  useEffect(() => {
    if (previousConnected.current && !connected) {
      clearDraft();
      onHide();
    }
    previousConnected.current = connected;
  }, [connected, clearDraft, onHide]);

  useEffect(() => () => clearDraft(), [clearDraft]);
  useEffect(() => { clearDraft(); onHide(); }, [view?.provider, clearDraft, onHide]);
}

interface CredentialSetters {
  readonly setAdvancedOpen: (open: boolean) => void;
  readonly setSecretVisible: (visible: boolean) => void;
  readonly setDraftError: (error: CredentialErrorKey | null) => void;
  readonly setPendingSwitch: (pending: PendingCredentialSwitch | null) => void;
}

function useApplyClient({ sync, clearDraft, setters }: {
  readonly sync: SyncController; readonly clearDraft: () => void; readonly setters: CredentialSetters;
}) {
  return useCallback(async (id: string | null, secret: string | null, loginAfter: boolean) => {
    setters.setSecretVisible(false);
    setters.setDraftError(null);
    const saved = await sync.run(buildClientAction(id, secret, sync.view?.provider ?? 'google_drive'));
    if (!saved) return false;
    clearDraft();
    if (loginAfter) await sync.run({ action: 'oauth_start' });
    return true;
  }, [sync, clearDraft, setters]);
}

function useCredentialActions({ sync, clientId, clientSecret, activeSession, applyClient, setters }: {
  readonly sync: SyncController; readonly clientId: string; readonly clientSecret: string;
  readonly activeSession: boolean;
  readonly applyClient: (id: string | null, secret: string | null, loginAfter: boolean) => Promise<boolean>;
  readonly setters: CredentialSetters;
}) {
  const startLogin = useCallback(async () => {
    if (!sync.view || sync.busy || sync.view.cleanup_pending) return;
    const resolution = resolveLoginMode(sync.view, { clientId, clientSecret });
    if (resolution.kind === 'invalid_draft' || resolution.kind === 'configuration_required') {
      setters.setAdvancedOpen(true); setters.setSecretVisible(false);
      setters.setDraftError(resolution.kind === 'invalid_draft' ? resolution.error : 'missing_client_id');
      return;
    }
    if (resolution.kind === 'custom_draft') {
      if (activeSession) {
        setters.setSecretVisible(false);
        setters.setPendingSwitch({ kind: 'save', clientId: resolution.clientId, clientSecret: resolution.clientSecret, loginAfter: true });
        return;
      }
      await applyClient(resolution.clientId, resolution.clientSecret, true); return;
    }
    setters.setDraftError(null);
    await sync.run({ action: 'oauth_start' });
  }, [sync, clientId, clientSecret, activeSession, applyClient, setters]);

  const requestSave = useCallback(async (loginAfter: boolean) => {
    if (!sync.view || sync.busy || sync.view.cleanup_pending) return;
    const checked = validateCredentialDraft({ clientId, clientSecret }, sync.view.provider);
    if (!checked.ok) { setters.setSecretVisible(false); setters.setDraftError(checked.error); return; }
    if (activeSession) {
      setters.setSecretVisible(false);
      setters.setPendingSwitch({ kind: 'save', clientId: checked.draft.clientId, clientSecret: checked.draft.clientSecret, loginAfter });
      return;
    }
    await applyClient(checked.draft.clientId, checked.draft.clientSecret, loginAfter);
  }, [sync.view, sync.busy, clientId, clientSecret, activeSession, applyClient, setters]);

  const requestReset = useCallback(async () => {
    if (!sync.view || sync.busy || sync.view.cleanup_pending) return;
    if (activeSession) { setters.setSecretVisible(false); setters.setPendingSwitch({ kind: 'reset' }); return; }
    await applyClient(null, null, false);
  }, [sync.view, sync.busy, activeSession, applyClient, setters]);

  return { startLogin, requestSave, requestReset };
}

export function useSyncCredentials({ sync, visible }: { readonly sync: SyncController; readonly visible: boolean }) {
  const [clientId, setClientId] = useState('');
  const [clientSecret, setClientSecret] = useState('');
  const [secretVisible, setSecretVisible] = useState(false);
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [draftError, setDraftError] = useState<CredentialErrorKey | null>(null);
  const [pendingSwitch, setPendingSwitch] = useState<PendingCredentialSwitch | null>(null);

  const clearDraft = useCallback(() => { setClientId(''); setClientSecret(''); setSecretVisible(false); setDraftError(null); }, []);
  const clearPending = useCallback(() => setPendingSwitch(null), []);
  const activeSession = isSyncConnected(sync.view);

  useDraftLifecycle({ visible, advancedOpen, view: sync.view, setAdvancedOpen, clearDraft, onHide: clearPending });
  const setters = useRef<CredentialSetters>({ setAdvancedOpen, setSecretVisible, setDraftError, setPendingSwitch }).current;
  const applyClient = useApplyClient({ sync, clearDraft, setters });
  const actions = useCredentialActions({ sync, clientId, clientSecret, activeSession, applyClient, setters });

  const confirmSwitch = useCallback(async () => {
    if (!pendingSwitch || sync.busy || sync.view?.cleanup_pending) return;
    const target = pendingSwitch;
    setPendingSwitch(null);
    if (target.kind === 'reset') await applyClient(null, null, false);
    else await applyClient(target.clientId, target.clientSecret, target.loginAfter);
  }, [pendingSwitch, sync.busy, sync.view?.cleanup_pending, applyClient]);

  return {
    clientId, clientSecret, secretVisible, advancedOpen, draftError, pendingSwitch, activeSession,
    setClientId: (value: string) => { setClientId(value); setDraftError(null); },
    setClientSecret: (value: string) => { setClientSecret(value); setDraftError(null); },
    setSecretVisible, setAdvancedOpen,
    startLogin: actions.startLogin, startSync: () => sync.run({ action: 'manual' }),
    requestSave: actions.requestSave, requestReset: actions.requestReset,
    confirmSwitch, cancelSwitch: clearPending,
  };
}
