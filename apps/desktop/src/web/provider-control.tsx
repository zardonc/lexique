import { useEffect, useState } from 'react';
import { Button } from '../components/ui/button';
import type { SyncController } from '../use-sync';
import type { Locale } from '../content';
import type { CloudProvider } from './sync-types';

const labels = {
  en: { provider: 'Cloud provider', disconnect: 'Disconnect and keep learning', app: 'Desktop Application ID',
    mismatch: 'Application IDs differ. OneDrive isolates each application folder. Configure the BFF with the desktop Application ID and sign in again.',
    root: 'If desktop datasets are missing, compare the Application ID and account on both devices before creating a new library.' },
  zh: { provider: '网盘提供商', disconnect: '断开并保留学习数据', app: '桌面应用 ID',
    mismatch: '应用 ID 不同，OneDrive 会隔离各应用目录。请将 BFF 配置为桌面使用的应用 ID，然后重新登录。', root: '若未发现桌面数据集，请先核对两端应用 ID 与账号，再新建学习库。' },
  fr: { provider: 'Fournisseur cloud', disconnect: 'Déconnecter et garder les données', app: 'ID d’application du bureau',
    mismatch: 'Les ID diffèrent. OneDrive isole les dossiers par application. Configurez le BFF avec l’ID du bureau puis reconnectez-vous.',
    root: 'Si les jeux du bureau manquent, comparez l’ID d’application et le compte sur les deux appareils avant de créer une bibliothèque.' },
};
interface ProviderHint { readonly provider: CloudProvider; readonly client_id_hint: string; readonly login_enabled: boolean }
function useProviderHints() {
  const [hints, setHints] = useState<readonly ProviderHint[]>([]);
  useEffect(() => {
    let active = true;
    void fetch('/api/auth/providers', { credentials: 'same-origin', cache: 'no-store', redirect: 'error' }).then(async (response) => {
      if (!response.ok) return;
      const value = await response.json() as { providers?: unknown };
      if (active && Array.isArray(value.providers)) setHints(value.providers.filter((row): row is ProviderHint =>
        !!row && ['google_drive', 'onedrive'].includes(row.provider) && typeof row.client_id_hint === 'string' && /^[\w.…-]+$/u.test(row.client_id_hint) && typeof row.login_enabled === 'boolean'));
    }).catch(() => {});
    return () => { active = false; };
  }, []);
  return hints;
}
export function WebProviderControl({ sync, locale }: { readonly sync: SyncController; readonly locale: Locale }) {
  const text = labels[locale], hints = useProviderHints(), [application, setApplication] = useState('');
  const provider = sync.view?.provider ?? 'google_drive', hint = hints.find((row) => row.provider === provider)?.client_id_hint;
  return <div><label>{text.provider}<select aria-label={text.provider} value={provider} disabled={sync.busy || !!sync.view?.folder_id}
    onChange={(event) => { setApplication(''); void sync.run({ action: 'provider', provider: event.target.value as CloudProvider }); }}>
    <option value="google_drive">Google Drive</option><option value="onedrive">OneDrive</option></select></label>
    {hint && <p>{provider === 'onedrive' ? 'Application ID' : 'Client ID'}: {hint}</p>}
    {provider === 'onedrive' && <ApplicationCheck locale={locale} hint={hint} application={application} change={setApplication} />}
    <Button disabled={sync.busy} onClick={() => { void sync.run({ action: 'disconnect' }); }}>{text.disconnect}</Button></div>;
}
function ApplicationCheck({ locale, hint, application, change }: { readonly locale: Locale; readonly hint?: string; readonly application: string; readonly change: (value: string) => void }) {
  const text = labels[locale], valid = /^[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}$/iu.test(application);
  const mismatch = hint && valid && `${application.slice(0, 4)}…${application.slice(-8)}`.toLowerCase() !== hint.toLowerCase();
  return <><label>{text.app}<input aria-label={text.app} value={application} placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" onChange={(event) => change(event.target.value.trim())} /></label>
    {mismatch && <p role="alert">{text.mismatch}</p>}<p>{text.root}</p></>;
}
