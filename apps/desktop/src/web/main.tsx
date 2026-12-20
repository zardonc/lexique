import { createRoot } from 'react-dom/client';
import { useEffect, useState } from 'react';
import { WebApp } from './app';
import { WebRuntimeAdapter } from './runtime';
import { WebDevicePanel } from './device-panel';
import '../styles.css';
import './web.css';

function Bootstrap() {
  const [status, setStatus] = useState('');
  const [host] = useState(() => new WebRuntimeAdapter(setStatus));
  const [ready, setReady] = useState(false);
  useEffect(() => {
    void host.initialize().then(() => { setReady(true); return host.startAutomatic(); }).catch((cause: unknown) => setStatus(String(cause)));
    return () => { void host.close().catch(() => {}); };
  }, [host]);
  if (host.blocked || (!ready && status)) return <WebDevicePanel host={host} locale="en" blocked />;
  if (!ready) return <p role="status">Opening local learning data…</p>;
  return <WebApp host={host} databaseStatus={status} />;
}
createRoot(document.getElementById('root')!).render(<Bootstrap />);
