import { useEffect, useState } from 'react';
import { Button } from '../components/ui/button';
import type { SyncController } from '../use-sync';
import type { Locale } from '../content';
import type { CloudProvider } from './sync-types';
import { providerHints } from './provider-catalog';
import type { ProviderHint } from './provider-catalog';

const labels = {
  en: { provider: 'Cloud provider', disconnect: 'Disconnect and keep learning', app: 'Desktop Application ID', unavailable: 'No available cloud provider',
    mismatch: 'Application IDs differ. OneDrive isolates each application folder. Configure the BFF with the desktop Application ID and sign in again.',
    root: 'If desktop datasets are missing, compare the Application ID and account on both devices before creating a new library.' },
  zh: { provider: '网盘提供商', disconnect: '断开并保留学习数据', app: '桌面应用 ID', unavailable: '暂无可用网盘',
    mismatch: '应用 ID 不同，OneDrive 会隔离各应用目录。请将 BFF 配置为桌面使用的应用 ID，然后重新登录。', root: '若未发现桌面数据集，请先核对两端应用 ID 与账号，再新建学习库。' },
  fr: { provider: 'Fournisseur cloud', disconnect: 'Déconnecter et garder les données', app: 'ID d’application du bureau', unavailable: 'Aucun fournisseur cloud disponible',
    mismatch: 'Les ID diffèrent. OneDrive isole les dossiers par application. Configurez le BFF avec l’ID du bureau puis reconnectez-vous.',
    root: 'Si les jeux du bureau manquent, comparez l’ID d’application et le compte sur les deux appareils avant de créer une bibliothèque.' },
};
function useProviderHints(available: string | undefined) {
  const [hints, setHints] = useState<readonly ProviderHint[]>([]);
  const [error, setError] = useState('');
  useEffect(() => {
    let active = true;
    void providerHints().then((rows) => { if (active) { setHints(rows); setError(''); } })
      .catch((cause: unknown) => { if (active) setError(String(cause)); });
    return () => { active = false; };
  }, [available]);
  return { hints, error };
}
export function WebProviderControl({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = labels[locale], { hints, error } = useProviderHints(sync.view?.available_providers.join(',')), [application, setApplication] = useState('');
  const provider = sync.view?.provider ?? 'google_drive', hint = hints.find((row) => row.provider === provider)?.client_id_hint;
  return <div><ProviderSelect sync={sync} locale={locale} hints={hints} change={(value) => { setApplication(''); void sync.run({ action: 'provider', provider: value }); }} />
    {error && <p role="alert">{error}</p>}
    {hint && <p>{provider === 'onedrive' ? 'Application ID' : 'Client ID'}: {hint}</p>}
    {provider === 'onedrive' && <ApplicationCheck locale={locale} hint={hint} application={application} change={setApplication} />}
    <Button disabled={sync.busy} onClick={() => { void sync.run({ action: 'disconnect' }); }}>{text.disconnect}</Button></div>;
}
function ProviderSelect({ sync, locale, hints, change }: {
  readonly sync: SyncController; readonly locale: Locale; readonly hints: readonly ProviderHint[]; readonly change: (value: CloudProvider) => void;
}) {
  const text = labels[locale], provider = sync.view?.provider ?? 'google_drive', known = hints.some((row) => row.provider === provider);
  return <label>{text.provider}<select aria-label={text.provider} value={known ? provider : ''}
    disabled={sync.busy || !!sync.view?.folder_id || !hints.some((row) => row.login_enabled)}
    onChange={(event) => { const selected = hints.find((row) => row.provider === event.target.value && row.login_enabled); if (selected) change(selected.provider); }}>
    {!known && <option value="" disabled>{text.unavailable}</option>}
    {hints.map((row) => <option key={row.provider} value={row.provider} disabled={!row.login_enabled}>{row.provider === 'onedrive' ? 'OneDrive' : 'Google Drive'}</option>)}
  </select></label>;
}
function ApplicationCheck({ locale, hint, application, change }: { readonly locale: Locale; readonly hint?: string; readonly application: string; readonly change: (value: string) => void }) {
  const text = labels[locale], valid = /^[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}$/iu.test(application);
  const mismatch = hint && valid && `${application.slice(0, 4)}…${application.slice(-8)}`.toLowerCase() !== hint.toLowerCase();
  return <><label>{text.app}<input aria-label={text.app} value={application} placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" onChange={(event) => change(event.target.value.trim())} /></label>
    {mismatch && <p role="alert">{text.mismatch}</p>}<p>{text.root}</p></>;
}
