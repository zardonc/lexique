import { useEffect, useRef, useState } from 'react';
import { Button } from '../components/ui/button';
import type { WebRuntimeAdapter } from './runtime';

const labels = {
  en: { update: 'Update Lexique', wait: 'Save your changes and finish synchronizing before updating.', pending: 'A new version is ready.' },
  zh: { update: '更新 Lexique', wait: '请先保存修改并完成同步，再更新。', pending: '新版本已就绪。' },
  fr: { update: 'Mettre à jour Lexique', wait: 'Enregistrez vos modifications et terminez la synchronisation avant de mettre à jour.', pending: 'Une nouvelle version est prête.' },
};
export function WebUpdate({ host, dirty, pending, locale }: { readonly host: WebRuntimeAdapter; readonly dirty: boolean; readonly pending: number; readonly locale: keyof typeof labels }) {
  const [registration, setRegistration] = useState<ServiceWorkerRegistration | null>(null), [available, setAvailable] = useState(false), [error, setError] = useState('');
  const current = useRef({ dirty, pending }); current.current = { dirty, pending };
  const requested = useRef(false), label = labels[locale];
  useEffect(() => {
    if (!import.meta.env.PROD || !('serviceWorker' in navigator)) return;
    let live = true, registered: ServiceWorkerRegistration | undefined;
    const inspect = () => { if (live) setAvailable(Boolean(registered?.waiting)); };
    const found = () => { registered?.installing?.addEventListener('statechange', inspect); inspect(); };
    const controlled = () => {
      if (!requested.current) return;
      if (current.current.dirty || current.current.pending) { requested.current = false; setAvailable(true); return; }
      requested.current = false;
      window.location.reload();
    };
    const accepted = (event: MessageEvent) => {
      if (event.data?.type === 'LEXIQUE_UPDATE_ACCEPTED' && event.source === navigator.serviceWorker.controller) controlled();
    };
    navigator.serviceWorker.addEventListener('controllerchange', controlled);
    navigator.serviceWorker.addEventListener('message', accepted);
    void navigator.serviceWorker.register('/sw.js', { updateViaCache: 'none' }).then((value) => {
      registered = value; if (!live) return; setRegistration(value); inspect(); value.addEventListener('updatefound', found);
    }).catch((cause: unknown) => { if (live) setError(String(cause)); });
    return () => { live = false; registered?.removeEventListener('updatefound', found); navigator.serviceWorker.removeEventListener('controllerchange', controlled);
      navigator.serviceWorker.removeEventListener('message', accepted); };
  }, []);
  async function update() {
    setError('');
    try {
      if (dirty || await host.pendingCount()) { setError(label.wait); return; }
      requested.current = true;
      if (registration?.waiting) registration.waiting.postMessage({ type: 'LEXIQUE_ACTIVATE' }); else window.location.reload();
    } catch (cause) { setError(String(cause)); }
  }
  return <>{available && <section data-testid="web-update"><p>{label.pending}</p><Button disabled={dirty || pending > 0} onClick={() => { void update(); }}>{label.update}</Button>
    {(dirty || pending > 0) && <p>{label.wait}</p>}</section>}{error && <p role="alert">{error}</p>}</>;
}
