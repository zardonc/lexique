import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import type { Locale } from '../../content';
import { Button } from './button';
import { X } from 'lucide-react';

const ToastContext = createContext<((message: string) => void) | null>(null);
const labels = { zh: { title: '通知', close: '关闭' }, en: { title: 'Notifications', close: 'Close' }, fr: { title: 'Notifications', close: 'Fermer' } };

export function useToast() {
  const notify = useContext(ToastContext);
  if (!notify) throw new Error('Toast provider is required');
  return notify;
}

export function ToastProvider({ locale, children }: { readonly locale: Locale; readonly children: ReactNode }) {
  const [message, setMessage] = useState<{ readonly text: string } | null>(null);
  const popup = useRef<HTMLDivElement>(null), invoker = useRef<HTMLElement | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const native = 'showPopover' in HTMLElement.prototype;
  const notify = useCallback((text: string) => {
    invoker.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setMessage({ text });
  }, []);
  const close = useCallback(() => {
    if (popup.current?.contains(document.activeElement)) {
      if (invoker.current?.isConnected) invoker.current.focus();
      if (popup.current.contains(document.activeElement)) document.getElementById('main-content')?.focus();
    }
    setMessage(null);
  }, []);
  const pause = useCallback(() => window.clearTimeout(timer.current), []);
  const resume = useCallback(() => { pause(); timer.current = window.setTimeout(close, 4000); }, [pause, close]);
  useEffect(() => {
    const node = popup.current;
    if (!message || !node) return;
    if (native && !node.matches(':popover-open')) node.showPopover();
    if (!node.contains(document.activeElement)) resume();
    return () => { pause(); if (native && node.matches(':popover-open')) node.hidePopover(); };
  }, [message, native, pause, resume]);
  return <ToastContext.Provider value={notify}>{children}
    <div ref={popup} className="success-toast" popover={native ? 'manual' : undefined} hidden={!message} role="region" aria-label={labels[locale].title}
      onFocusCapture={pause} onBlurCapture={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) resume(); }}>
      <p role="status">{message?.text}</p>
      <Button variant="ghost" size="icon" aria-label={labels[locale].close} onClick={close}><X size={18} aria-hidden="true" /></Button>
    </div>
  </ToastContext.Provider>;
}
