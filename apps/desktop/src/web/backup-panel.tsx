import { useState } from 'react';
import { Button } from '../components/ui/button';
import type { WebRuntimeAdapter } from './runtime';
import { backupText, downloadBackup, OverwriteFlow } from './overwrite-flow';
import type { Replacement } from './overwrite-flow';

export function WebBackupPanel({ host, locale }: { readonly host: WebRuntimeAdapter; readonly locale: keyof typeof backupText }) {
  const [replacement, setReplacement] = useState<Replacement | null>(null), [busy, setBusy] = useState(false), [error, setError] = useState(''), [status, setStatus] = useState('');
  const text = backupText[locale];
  async function download() {
    setBusy(true); setError('');
    try { await downloadBackup(host); } catch (cause) { setError(String(cause)); } finally { setBusy(false); }
  }
  async function prepare(file: File) {
    setBusy(true); setError(''); setStatus('');
    try { const snapshot = await host.prepareSnapshot(file), counts = await host.replacementCounts();
      const run = async (revision: number) => { await host.restoreSnapshot(snapshot, revision); setStatus(text.done); };
      if (counts.nonempty) setReplacement({ counts, run }); else await run(counts.revision); }
    catch (cause) { setError(String(cause)); } finally { setBusy(false); }
  }
  return <section><h2>{text.title}</h2><Button disabled={busy} onClick={() => { void download(); }}>{text.download}</Button>
    <label>{text.import}<input aria-label={text.import} type="file" accept=".json,.lexique-backup" disabled={busy || replacement !== null}
      onChange={(event) => { const file = event.target.files?.[0]; event.target.value = ''; if (file) void prepare(file); }} /></label>
    {replacement && <OverwriteFlow host={host} locale={locale} replacement={replacement} close={() => setReplacement(null)} />}
    {error && <p role="alert">{error}</p>}{status && <p role="status">{status}</p>}
  </section>;
}
