import { createRoot } from 'react-dom/client';
import { useEffect, useState } from 'react';
import { WebApp } from './app';
import { WebRuntimeAdapter } from './runtime';
import { WebDevicePanel } from './device-panel';
import { observeStaticCache } from './static-cache';
import '../styles.css';
import './web.css';

function Bootstrap() {
  const [status, setStatus] = useState('');
  const [syncStatus, setSyncStatus] = useState('');
  const [host] = useState(() => new WebRuntimeAdapter(setStatus, setSyncStatus));
  const [ready, setReady] = useState(false);
  useEffect(() => { if (import.meta.env.PROD && 'serviceWorker' in navigator) return observeStaticCache(); }, []);
  useEffect(() => {
    void host.initialize().then(() => { setReady(true); return host.startAutomatic(); }).catch((cause: unknown) => setStatus(String(cause)));
    return () => { void host.close().catch(() => {}); };
  }, [host]);
  if (host.blocked && (!ready || !host.schemaBlocked)) return <WebDevicePanel host={host} locale="en" blocked />;
  if (!ready) return <><p role={status ? 'alert' : 'status'}>{status || 'Opening local learning data…'}</p>
    <label>Language<select aria-label="Language" disabled defaultValue="en"><option value="en">English</option></select></label></>;
  return <WebApp host={host} databaseStatus={status || syncStatus} />;
}
createRoot(document.getElementById('root')!).render(<Bootstrap />);
