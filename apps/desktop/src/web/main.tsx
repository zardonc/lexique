import { createRoot } from 'react-dom/client';
import { useState } from 'react';
import { WebApp } from './app';
import { WebRuntimeAdapter } from './runtime';
import '../styles.css';
import './web.css';

function Bootstrap() {
  const [status, setStatus] = useState('');
  const [host] = useState(() => new WebRuntimeAdapter(setStatus));
  return <WebApp host={host} databaseStatus={status} />;
}
createRoot(document.getElementById('root')!).render(<Bootstrap />);
