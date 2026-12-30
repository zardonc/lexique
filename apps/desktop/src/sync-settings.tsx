import { useEffect, useState } from 'react';
import { LogIn, RefreshCw, ShieldAlert } from 'lucide-react';
import { Button } from './components/ui/button';
import { CollapsibleSection } from './components/ui/collapsible-section';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from './components/ui/dialog';
import { Input } from './components/ui/input';
import { SecretInput } from './components/ui/secret-input';
import { StatusBadge, type StatusTone } from './components/ui/status-badge';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { SyncView, SyncProvider } from './platform/sync';
import { googleClientIdMaxLength, googleClientIdPattern, googleClientSecretMaxLength, googleClientSecretPattern, onedriveClientIdPattern } from './platform/sync';
import { providerSettingsMessages, providerSyncError, providerSyncText, providerSwitchHint, syncProviderNames, syncProviders } from './sync-provider-content';
import { syncDate, type SyncText } from './sync-content';
import { SyncConnectDialog } from './sync-connect';
import { isSyncConnected } from './sync-credentials';
import { requiresRejoin, rejoinText } from './replica-rejoin-content';
import { SyncMedia } from './sync-media';
import { ReplicaRoster } from './replica-roster';
import type { SyncController } from './use-sync';
import { type PendingCredentialSwitch, useSyncCredentials } from './use-sync-credentials';

function providerError(message: string, text: SyncText): string {
  const errors: Readonly<Record<string, string>> = { sync_provider_connected: text.providerSwitchConnected,
    sync_provider_cleanup_pending: text.providerCleanupPending, sync_provider_unavailable: text.providerUnavailable };
  return errors[message] ?? message;
}

function SyncProviderPicker({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const view = sync.view, text = providerSyncText(locale, view?.provider), settings = providerSettingsMessages[locale];
  if (!view) return null;
  const blocked = sync.busy || view.cleanup_pending || isSyncConnected(view) || view.state === 'authorizing';
  return <fieldset className="sync-provider-picker" aria-describedby="sync-provider-hint">
    <legend>{text.provider}</legend>
    <div className="sync-provider-options">{syncProviders.map((provider) => {
      const available = view.available_providers.includes(provider);
      return <label key={provider} className="sync-provider-option" data-selected={view.provider === provider} data-disabled={blocked || !available}>
        <input type="radio" name="sync-provider" value={provider} aria-label={syncProviderNames[provider]} checked={view.provider === provider}
          disabled={blocked || !available} onChange={() => { void sync.run({ action: 'provider', provider }); }} />
        <span>{syncProviderNames[provider]}{!available && <small>{settings.unavailable}</small>}</span>
      </label>;
    })}</div>
    <p id="sync-provider-hint" className="sync-hint">{settings.hint}</p>
    {(isSyncConnected(view) || view.state === 'authorizing') && <p className="sync-hint">{text.providerSwitchConnected}</p>}
    {view.cleanup_pending && <p className="sync-hint">{text.providerCleanupPending}</p>}
  </fieldset>;
}

function providerSettingsHeading(locale: Locale, view: SyncController['view']): string {
  const connection = providerSettingsMessages[locale].connection;
  return view ? `${syncProviderNames[view.provider]} · ${connection}` : connection;
}

type CredentialsHandle = ReturnType<typeof useSyncCredentials>;

const warningStates = new Set(['quarantined', 'upgrade_required', 'configuration_needed', 'reauthorization_needed', 'unavailable', 'replica_retired', 'membership_changed']);
const neutralStates = new Set(['disconnected', 'cancelled', 'offline']);

function statusTone(view: SyncView | null | undefined, hasError: boolean): StatusTone {
  if (view?.cleanup_pending) return 'warning';
  if (hasError || view === null) return 'warning';
  if (!view) return 'neutral';
  if (warningStates.has(view.state)) return 'warning';
  if (view.state === 'synced') return 'positive';
  if (neutralStates.has(view.state)) return 'neutral';
  return 'primary';
}

function credentialBadge(view: SyncView | null | undefined, text: SyncText): { readonly tone: StatusTone; readonly label: string } {
  if (view?.client_mode === 'byo') return { tone: 'primary', label: text.modeCustom };
  if (view && !view.default_client_available) return { tone: 'warning', label: text.modeMissing };
  return { tone: 'neutral', label: text.modeBuiltin };
}

function canChooseDataset(view: SyncController['view']) {
  if (view?.cleanup_pending) return false;
  return view?.state === 'needs_first_connect' || requiresRejoin(view?.state) || (view?.state === 'upgrade_required' && !view.folder_id);
}

function showDetailsCard(view: SyncView | null | undefined): boolean {
  if (!view) return false;
  return isSyncConnected(view) || view.pending > 0 || view.conflicts > 0 || view.replica_rotated
    || view.state === 'quarantined' || view.state === 'waiting_for_complete_batch';
}

function collectAlerts(view: SyncView | null | undefined, text: SyncText): readonly string[] {
  if (!view) return [];
  const hints: Partial<Record<SyncView['state'], string>> = {
    reauthorization_needed: text.authHint, configuration_needed: text.configHint, upgrade_required: text.upgradeHint,
  };
  const hint = view.cleanup_pending ? text.cleanupHint : hints[view.state];
  return [view.error, hint].filter((message): message is string => Boolean(message));
}

function syncStatusLabel(view: SyncView | null | undefined, hasError: boolean, text: SyncText): string {
  if (!view) return view === undefined && !hasError ? text.loading : text.states.unavailable;
  if (view.cleanup_pending) return text.cleanupPaused;
  if (hasError && view.state !== 'disconnected') return text.states.unavailable;
  return text.states[view.state];
}

function heroIntroText(view: SyncView | null | undefined, text: SyncText): string {
  if (view === null) return text.unavailable;
  if (!view) return '';
  if (view.client_mode === 'byo') return text.customActiveHint;
  if (!view.default_client_available) return text.defaultMissingHint;
  return text.defaultReadyHint;
}

function SyncAlerts({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = providerSyncText(locale, sync.view?.provider), alerts = collectAlerts(sync.view, text);
  return <>
    {sync.error && <p role="alert" className="sync-alert">{providerError(providerSyncError(sync.error, locale, sync.view?.provider), text)}<Button variant="outline" onClick={sync.retry}>{text.retry}</Button></p>}
    {alerts.map((message) => <p key={message} role="alert" className="sync-alert">{providerError(providerSyncError(message, locale, sync.view?.provider), text)}</p>)}
    {sync.view?.replica_rotated && <p className="sync-hint">{text.replicaHint}</p>}
  </>;
}

function HeroActions({ sync, credentials, locale, onDataset, onConflicts }: {
  readonly sync: SyncController; readonly credentials: CredentialsHandle; readonly locale: Locale;
  readonly onDataset: () => void; readonly onConflicts: () => void;
}) {
  const text = providerSyncText(locale, sync.view?.provider), view = sync.view;
  if (!view) return <div className="actions"><Button variant="default" disabled><LogIn size={16} aria-hidden="true" />{text.connect}</Button></div>;
  if (view.cleanup_pending) return <div className="actions">
    <Button variant="default" disabled={sync.busy} onClick={() => { void sync.run({ action: 'disconnect' }); }}><RefreshCw size={16} aria-hidden="true" />{text.retryCleanup}</Button>
    {view.conflicts > 0 && <Button variant="outline" onClick={onConflicts}><ShieldAlert size={16} aria-hidden="true" />{text.openConflicts} · {view.conflicts}</Button>}
  </div>;
  if (view.state === 'authorizing') {
    return <div className="actions"><Button variant="outline" disabled={sync.busy} onClick={() => { void sync.run({ action: 'oauth_cancel' }); }}>{text.cancel}</Button></div>;
  }
  return <ReadyHeroActions sync={sync} credentials={credentials} locale={locale} onDataset={onDataset} onConflicts={onConflicts} />;
}

function PrimaryHeroButton({ view, busy, credentials, text }: {
  readonly view: SyncView; readonly busy: boolean; readonly credentials: CredentialsHandle; readonly text: SyncText;
}) {
  const connected = isSyncConnected(view), reauth = view.state === 'reauthorization_needed' || (connected && view.state === 'unavailable');
  if (!connected || reauth) {
    return <Button variant="default" disabled={busy} onClick={() => { void credentials.startLogin(); }}><LogIn size={16} aria-hidden="true" />{reauth ? text.reconnect : text.connect}</Button>;
  }
  if (view.folder_id) {
    return <Button variant="default" disabled={busy || view.state === 'upgrade_required' || requiresRejoin(view.state)} onClick={() => { void credentials.startSync(); }}><RefreshCw size={16} aria-hidden="true" />{text.syncNow}</Button>;
  }
  return null;
}

function ReadyHeroActions({ sync, credentials, locale, onDataset, onConflicts }: {
  readonly sync: SyncController; readonly credentials: CredentialsHandle; readonly locale: Locale;
  readonly onDataset: () => void; readonly onConflicts: () => void;
}) {
  const text = providerSyncText(locale, sync.view?.provider), view = sync.view!, connected = isSyncConnected(view);
  return <div className="actions">
    <PrimaryHeroButton view={view} busy={sync.busy} credentials={credentials} text={text} />
    {canChooseDataset(view) && <Button variant="outline" disabled={sync.busy} onClick={onDataset}>{requiresRejoin(view.state) ? rejoinText[locale].title : text.firstTitle}</Button>}
    {view.conflicts > 0 && <Button variant="outline" onClick={onConflicts}><ShieldAlert size={16} aria-hidden="true" />{text.openConflicts} · {view.conflicts}</Button>}
    {connected && <Button variant="outline" disabled={sync.busy} onClick={() => { void sync.run({ action: 'disconnect' }); }}>{text.disconnect}</Button>}
    {!connected && view.client_mode === 'byo' && <Button variant="outline" disabled={sync.busy} onClick={() => { void credentials.requestReset(); }}>{text.restoreDefault}</Button>}
  </div>;
}

function SyncHeroCard({ sync, credentials, locale, onDataset, onConflicts }: {
  readonly sync: SyncController; readonly credentials: CredentialsHandle; readonly locale: Locale;
  readonly onDataset: () => void; readonly onConflicts: () => void;
}) {
  const text = providerSyncText(locale, sync.view?.provider), view = sync.view;
  const statusLabel = syncStatusLabel(view, Boolean(sync.error), text);
  const mode = credentialBadge(view, text), intro = isSyncConnected(view) || view?.cleanup_pending ? '' : heroIntroText(view, text);
  return <div className="sync-card sync-hero-card">
    <div className="sync-card-header">
      <div className="sync-badges">
        <StatusBadge tone={statusTone(view, Boolean(sync.error))} aria-live="polite">{statusLabel}</StatusBadge>
        {view && <StatusBadge tone={mode.tone}>{mode.label}</StatusBadge>}
      </div>
      {view?.account_email && <p className="sync-account-email">{view.account_email}</p>}
    </div>
    {intro && <p className="sync-hint">{intro}</p>}
    <HeroActions sync={sync} credentials={credentials} locale={locale} onDataset={onDataset} onConflicts={onConflicts} />
    <SyncAlerts sync={sync} locale={locale} />
  </div>;
}

function SyncDetailsCard({ runtime, sync, locale, onNewDataset }: {
  readonly runtime: RuntimeAdapter; readonly sync: SyncController; readonly locale: Locale; readonly onNewDataset: () => void;
}) {
  const text = providerSyncText(locale, sync.view?.provider), view = sync.view, intervals = [0, 5, 15, 30] as const;
  if (!view || !showDetailsCard(view)) return null;
  const connected = isSyncConnected(view);
  return <div className="sync-card sync-details-card">
    <dl className="sync-metadata">
      <dt>{text.email}</dt><dd>{view.account_email ?? text.none}</dd><dt>{text.folder}</dt><dd>{view.folder_name ?? text.none}</dd>
      <dt>{text.dataset}</dt><dd>{view.dataset_id.slice(0, 8)}</dd><dt>{text.lastSync}</dt><dd>{syncDate(view.last_sync_at, locale)}</dd>
      <dt>{text.pending}</dt><dd>{view.pending}</dd>
    </dl>
    <label>{text.interval}<select aria-label={text.interval} value={view.interval_minutes} disabled={sync.busy} onChange={(event) => {
      const minutes = intervals.find((value) => value === Number(event.target.value));
      if (minutes !== undefined) void sync.run({ action: 'interval', minutes });
    }}>{intervals.map((value) => <option key={value} value={value}>{value === 0 ? text.manual : `${value} ${text.minutes}`}</option>)}</select></label>
    {connected && <p className="sync-hint">{text.disconnectedHint}</p>}
    <SyncMedia runtime={runtime} sync={sync} locale={locale} onNewDataset={onNewDataset} />
  </div>;
}

function AdvancedFields({ credentials, disabled, text, provider }: {
  readonly credentials: CredentialsHandle; readonly disabled: boolean; readonly text: SyncText; readonly provider?: SyncProvider;
}) {
  return <>
    <label htmlFor="sync-client-id">{text.client}
      <Input id="sync-client-id" name="client_id" autoComplete="off" autoCapitalize="none" spellCheck={false} pattern={provider === 'onedrive' ? onedriveClientIdPattern : googleClientIdPattern}
        aria-describedby="sync-client-hint" value={credentials.clientId} maxLength={provider === 'onedrive' ? 36 : googleClientIdMaxLength} disabled={disabled}
        onChange={(event) => credentials.setClientId(event.target.value)} />
    </label>
    {provider !== 'onedrive' && <label htmlFor="sync-client-secret">{text.clientSecret}
      <SecretInput id="sync-client-secret" name="client_secret" visible={credentials.secretVisible} onVisibleChange={credentials.setSecretVisible}
        showLabel={text.showSecret} hideLabel={text.hideSecret} pattern={googleClientSecretPattern} aria-describedby="sync-client-hint"
        value={credentials.clientSecret} maxLength={googleClientSecretMaxLength} disabled={disabled}
        onChange={(event) => credentials.setClientSecret(event.target.value)} />
    </label>}
  </>;
}

function AdvancedActions({ activeSession, isCustom, disabled, credentials, text }: {
  readonly activeSession: boolean; readonly isCustom: boolean; readonly disabled: boolean;
  readonly credentials: CredentialsHandle; readonly text: SyncText;
}) {
  return <div className="actions">
    <Button type="submit" variant={activeSession ? 'outline' : 'default'} disabled={disabled}>{activeSession ? text.replaceCustom : text.loginWithCustom}</Button>
    {!activeSession && <Button type="button" variant="outline" disabled={disabled} onClick={() => { void credentials.requestSave(false); }}>{text.saveCustom}</Button>}
    {isCustom && <Button type="button" variant="outline" disabled={disabled} onClick={() => { void credentials.requestReset(); }}>{text.restoreDefault}</Button>}
  </div>;
}

function SyncAdvancedCard({ sync, credentials, locale }: {
  readonly sync: SyncController; readonly credentials: CredentialsHandle; readonly locale: Locale;
}) {
  const text = providerSyncText(locale, sync.view?.provider), view = sync.view;
  const disabled = !view || sync.busy || view.cleanup_pending;
  const activeSession = credentials.activeSession;
  const isCustom = view?.client_mode === 'byo';
  const badge = isCustom ? <StatusBadge tone="primary">{text.modeCustom}</StatusBadge> : undefined;
  return <CollapsibleSection className="sync-card sync-advanced-card" title={text.advanced} badge={badge}
    open={credentials.advancedOpen} onOpenChange={credentials.setAdvancedOpen}>
    <p id="sync-client-hint" className="sync-hint">{text.clientHint}</p>
    {isCustom && <p role="status" className="sync-hint">{text.clientSaved}</p>}
    <form aria-label={text.advanced} noValidate onSubmit={(event) => { event.preventDefault(); void credentials.requestSave(!activeSession); }}>
      <AdvancedFields credentials={credentials} disabled={disabled} text={text} provider={view?.provider} />
      {credentials.draftError && <p role="alert" className="sync-alert">{text.credentialErrors[credentials.draftError]}</p>}
      <AdvancedActions activeSession={activeSession} isCustom={isCustom} disabled={disabled} credentials={credentials} text={text} />
    </form>
  </CollapsibleSection>;
}

function CredentialSwitchDialog({ pending, locale, provider, busy, onConfirm, onCancel }: {
  readonly pending: PendingCredentialSwitch | null; readonly locale: Locale; readonly busy: boolean;
  readonly onConfirm: () => void; readonly onCancel: () => void;
  readonly provider?: SyncProvider;
}) {
  const text = providerSyncText(locale, provider);
  return <Dialog open={pending !== null} onOpenChange={(open) => { if (!open && !busy) onCancel(); }}>
    <DialogContent>
      <DialogTitle>{text.switchTitle}</DialogTitle>
      <DialogDescription>{pending?.kind === 'reset' ? text.switchResetBody : text.switchSaveBody}</DialogDescription>
      <div className="actions">
        <Button variant="default" disabled={busy} onClick={onConfirm}>{text.switchConfirm}</Button>
        <Button variant="outline" disabled={busy} onClick={onCancel}>{text.switchCancel}</Button>
      </div>
    </DialogContent>
  </Dialog>;
}

export function SyncSettings({ runtime, sync, locale, visible, onConflicts }: {
  readonly runtime: RuntimeAdapter; readonly sync: SyncController; readonly locale: Locale; readonly visible: boolean; readonly onConflicts: () => void;
}) {
  const text = providerSyncText(locale, sync.view?.provider), view = sync.view;
  const cleanupPending = Boolean(view?.cleanup_pending);
  const [dialog, setDialog] = useState<'connect' | 'repair' | null>(null);
  const credentials = useSyncCredentials({ sync, visible });
  useEffect(() => {
    if (view?.cleanup_pending) setDialog(null);
    else if (visible && view?.state === 'needs_first_connect') setDialog('connect');
  }, [visible, view?.state, view?.cleanup_pending]);
  return <section className="sync-settings" aria-labelledby="sync-settings-heading">
    <h3 id="sync-settings-heading">{text.title}</h3>
    <SyncProviderPicker sync={sync} locale={locale} />
    <p className="sync-hint">{providerSwitchHint(locale)}</p>
    <div className="sync-provider-settings" role="group" aria-labelledby="sync-provider-settings-heading">
      <h4 id="sync-provider-settings-heading">{providerSettingsHeading(locale, view)}</h4>
      <SyncHeroCard sync={sync} credentials={credentials} locale={locale} onDataset={() => setDialog('connect')} onConflicts={onConflicts} />
      <SyncAdvancedCard sync={sync} credentials={credentials} locale={locale} />
    </div>
    <SyncDetailsCard runtime={runtime} sync={sync} locale={locale} onNewDataset={() => setDialog('repair')} />
    <ReplicaRoster sync={sync} locale={locale} />
    <CredentialSwitchDialog pending={cleanupPending ? null : credentials.pendingSwitch} locale={locale} provider={view?.provider} busy={sync.busy}
      onConfirm={() => { void credentials.confirmSwitch(); }} onCancel={credentials.cancelSwitch} />
    {visible && dialog && !cleanupPending && <SyncConnectDialog key={dialog} runtime={runtime} sync={sync} locale={locale} repair={dialog === 'repair'} onClose={() => setDialog(null)} />}
  </section>;
}
