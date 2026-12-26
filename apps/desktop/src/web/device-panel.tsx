import { useEffect, useState } from 'react';
import { Button } from '../components/ui/button';
import { OverwriteFlow } from './overwrite-flow';
import type { Replacement, backupText } from './overwrite-flow';
import type { WebRuntimeAdapter } from './runtime';
import { pendingLogout } from './logout';

const text = {
  en: { clear: 'Protect data and clear this device', logout: 'Sign out and clear this device', temporary: 'Use temporary public-device mode',
    active: 'Temporary public-device mode is active', persistent: 'Request persistent storage',
    safari: 'On Safari, add Lexique to the Home Screen before signing in. Browser tabs and the Home Screen app can have separate storage. Sign in and synchronize in the app you will use.',
    warning: 'Temporary data is shared by open Lexique tabs. After the last tab closes, remaining data is deleted before a new session opens. Download a backup or finish syncing before leaving.' },
  zh: { clear: '保护数据并清空此设备', logout: '退出账号并清空此设备', temporary: '使用公共设备临时模式', active: '公共设备临时模式已启用',
    persistent: '申请持久存储', safari: 'Safari 请先将 Lexique 添加到主屏幕再登录。普通标签页与主屏幕应用可能使用独立存储，请在实际使用的应用中登录并同步。',
    warning: '已打开的 Lexique 标签页共享临时数据。最后一个标签页关闭后，残留数据会在新会话打开前隔离删除。离开前请下载备份或完成同步。' },
  fr: { clear: 'Protéger les données et vider cet appareil', logout: 'Se déconnecter et vider cet appareil', temporary: 'Utiliser le mode temporaire sur un appareil public',
    active: 'Mode temporaire sur appareil public actif', persistent: 'Demander le stockage persistant',
    safari: 'Sur Safari, ajoutez Lexique à l’écran d’accueil avant de vous connecter. Les onglets et l’application peuvent avoir des stockages séparés. Connectez-vous et synchronisez dans l’application que vous utiliserez.',
    warning: 'Les onglets Lexique ouverts partagent les données temporaires. Après la fermeture du dernier onglet, les données restantes sont supprimées avant une nouvelle session. Sauvegardez ou terminez la synchronisation avant de partir.' },
};
function RetryLogout({ host }: { readonly host: WebRuntimeAdapter }) {
  const [error, setError] = useState('');
  return <><Button onClick={() => {
    void host.finishLogout().then(() => window.location.reload()).catch((cause: unknown) => setError(String(cause)));
  }}>Retry server sign out</Button>{error && <p role="alert">{error}</p>}</>;
}
function DeviceCounts({ counts }: { readonly counts: Awaited<ReturnType<WebRuntimeAdapter['replacementCounts']>> | null }) {
  return counts && <p>Vocabulary / grammar / cards / categories: {counts.vocabulary} / {counts.grammar} / {counts.cards} / {counts.categories}. Pending operations: {counts.pending}</p>;
}
function AccountRecovery({ host, login, clear }: { readonly host: WebRuntimeAdapter; readonly login: string; readonly clear: { readonly label: string; readonly run: () => void } }) {
  if (pendingLogout()) return <><Button onClick={clear.run}>{clear.label}</Button><RetryLogout host={host} /></>;
  return <><Button onClick={clear.run}>{clear.label}</Button>
    {host.blocked.startsWith('Local data cleared') && <RetryLogout host={host} />}<a href={login}>Sign in to the original account</a></>;
}
export function WebDevicePanel({ host, locale, blocked = false }: { readonly host: WebRuntimeAdapter; readonly locale: keyof typeof backupText; readonly blocked?: boolean }) {
  const [replacement, setReplacement] = useState<Replacement | null>(null), [error, setError] = useState(''), [temporary, setTemporary] = useState(false);
  const label = text[locale];
  const [counts, setCounts] = useState<Awaited<ReturnType<WebRuntimeAdapter['replacementCounts']>> | null>(null);
  const [login, setLogin] = useState('/api/auth/google_drive/login');
  useEffect(() => { void host.authProvider().then((provider) => setLogin(`/api/auth/${provider}/login`)).catch(() => {}); }, [host]);
  useEffect(() => { void host.temporaryMode().then(setTemporary); }, [host]);
  useEffect(() => { if (blocked) void host.replacementCounts().then(setCounts).catch(() => {}); }, [host, blocked]);
  async function prepare(mode: 'clear' | 'logout' | 'temporary') {
    setError('');
    try { setReplacement({ counts: await host.replacementCounts(), run: async (revision) => { await host.clearDevice(revision, mode); window.location.reload(); } }); }
    catch (cause) { setError(String(cause)); }
  }
  return <section data-testid={blocked ? 'web-account-gate' : 'web-device'}>
    {blocked && <><p role="alert">{host.blocked || 'Device data is isolated. Close other tabs and reload to complete cleanup.'}</p>
      <DeviceCounts counts={counts} />
      <AccountRecovery host={host} login={login} clear={{ label: label.clear, run: () => { void prepare(pendingLogout() ? 'logout' : 'clear'); } }} /></>}
    {!blocked && <><Button onClick={() => { void prepare('logout'); }}>{label.logout}</Button>
      <Button onClick={() => { void prepare('temporary'); }}>{label.temporary}</Button>
      <Button onClick={() => { void host.requestPersistence().then(() => window.location.reload()).catch((cause: unknown) => setError(String(cause))); }}>{label.persistent}</Button>
      <p>{label.safari}</p>{temporary && <p>{label.active}. {label.warning}</p>}</>}
    {error && <p role="alert">{error}</p>}
    {replacement && <OverwriteFlow host={host} replacement={replacement} locale={locale} close={() => setReplacement(null)} />}
  </section>;
}
