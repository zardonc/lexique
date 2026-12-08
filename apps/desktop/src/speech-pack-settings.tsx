import { useEffect, useState } from 'react';
import { Button } from './components/ui/button';
import type { Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import type { SpeechPackStatus } from './platform/speech';

const messages = {
  en: { title: 'Offline speech pack', ready: 'Installed — offline speech is available.', missing: 'Not installed. Import the speech ZIP for this platform or download it.', download: 'Download and install', local: 'Import local ZIP', busy: 'Checking and installing speech pack…', preview: 'Install speech resources in the desktop app.', unavailable: 'Online installation needs a build with a verified pack checksum. Downloads become available after the speech assets release is published.' },
  zh: { title: '离线语音包', ready: '已安装，可使用离线语音。', missing: '尚未安装。请导入本平台的语音 ZIP 或下载。', download: '下载并安装', local: '导入本地 ZIP', busy: '正在校验并安装语音包…', preview: '请在桌面应用中安装语音资源。', unavailable: '在线安装需要带有已核验资源校验和的构建。语音资源 Release 发布后才能下载。' },
  fr: { title: 'Pack vocal hors ligne', ready: 'Installé — la voix hors ligne est disponible.', missing: 'Non installé. Importez le ZIP vocal de votre plateforme ou téléchargez-le.', download: 'Télécharger et installer', local: 'Importer un ZIP local', busy: 'Vérification et installation du pack vocal…', preview: 'Installez les ressources dans l’application de bureau.', unavailable: 'L’installation en ligne nécessite une version avec une somme de contrôle vérifiée. Le téléchargement sera disponible après la publication des ressources vocales.' },
} as const;

export function SpeechPackSettings({ runtime, locale }: { readonly runtime: RuntimeAdapter; readonly locale: Locale }) {
  const text = messages[locale];
  const [pack, setPack] = useState<SpeechPackStatus | null>(null);
  const [busy, setBusy] = useState(false), [error, setError] = useState('');
  useEffect(() => {
    let active = true;
    runtime.speechPackStatus().then(value => { if (active) setPack(value); })
      .catch((reason: unknown) => { if (active) setError(String(reason)); });
    return () => { active = false; };
  }, [runtime]);
  async function install(online: boolean) {
    setBusy(true); setError('');
    try { setPack(await runtime.installSpeechPack(online)); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <section aria-labelledby="speech-pack-title">
    <h4 id="speech-pack-title">{text.title}</h4>
    <p role="status">{busy ? text.busy : pack ? pack.installed ? text.ready : text.missing : text.preview}</p>
    {pack && !pack.installed && <><div className="actions">
      <Button disabled={busy || !pack.download_available} onClick={() => void install(true)}>{text.download}</Button>
      <Button variant="outline" disabled={busy || !pack.download_available} onClick={() => void install(false)}>{text.local}</Button>
    </div><p>{text.unavailable}</p></>}
    {error && <p role="alert">{error}</p>}
  </section>;
}
