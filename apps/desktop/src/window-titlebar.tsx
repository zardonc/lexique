import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import { Minus, Square, Copy, X } from 'lucide-react';
import { messages, type Locale } from './content';
import type { RuntimeAdapter } from './platform/runtime';
import { Button } from './components/ui/button';

export function WindowTitlebar({ runtime, locale, children }: {
  readonly runtime: RuntimeAdapter; readonly locale: Locale; readonly children?: ReactNode;
}) {
  const controls = runtime.windowControls, text = messages[locale].window;
  const [maximized, setMaximized] = useState(false), [error, setError] = useState(''), [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!controls) return;
    let active = true, unlisten: (() => void) | undefined;
    const failed = (cause: unknown) => { if (active) setError(String(cause)); };
    const refresh = () => { void controls.isMaximized().then((value) => { if (active) setMaximized(value); }).catch(failed); };
    refresh();
    void controls.onResized(refresh).then((stop) => { if (active) unlisten = stop; else stop(); }).catch(failed);
    return () => { active = false; unlisten?.(); };
  }, [controls]);
  async function perform(action: 'minimize' | 'toggleMaximize' | 'close') {
    if (!controls || busy) return;
    setBusy(true); setError('');
    try {
      await controls[action]();
      if (action === 'toggleMaximize') setMaximized(await controls.isMaximized());
    } catch (cause) { setError(String(cause)); }
    finally { setBusy(false); }
  }
  const MaximizeIcon = maximized ? Copy : Square;
  return <><div className="window-titlebar" data-tauri-drag-region="">
    <div className="titlebar-brand" data-tauri-drag-region="">{children}<strong data-tauri-drag-region="">Lexique</strong></div>
    {controls && <div className="window-controls" role="group" aria-label={text.controls}>
      <Button variant="ghost" size="icon" disabled={busy} aria-label={text.minimize} title={text.minimize} onClick={() => { void perform('minimize'); }}><Minus size={16} aria-hidden="true" /></Button>
      <Button variant="ghost" size="icon" disabled={busy} aria-label={maximized ? text.restore : text.maximize} title={maximized ? text.restore : text.maximize} onClick={() => { void perform('toggleMaximize'); }}><MaximizeIcon size={14} aria-hidden="true" /></Button>
      <Button className="window-close" variant="ghost" size="icon" disabled={busy} aria-label={text.close} title={text.close} onClick={() => { void perform('close'); }}><X size={18} aria-hidden="true" /></Button>
    </div>}
  </div>{error && <p className="window-error" role="alert">{text.failed}: {error}</p>}</>;
}
