import type { ReactNode } from 'react';
import { Dialog, DialogContent, DialogTitle } from './dialog';

export function ImportPreviewDialog({ open, title, busy, onCancel, onClosed, children }: {
  readonly open: boolean; readonly title: string; readonly busy: boolean;
  readonly onCancel: () => void; readonly onClosed: () => void; readonly children: ReactNode;
}) {
  return <Dialog open={open} onOpenChange={(next) => { if (!next && !busy) onCancel(); }}>
    <DialogContent className="note-exchange-dialog" aria-describedby={undefined} onCloseAutoFocus={onClosed}>
      <DialogTitle className="sr-only">{title}</DialogTitle>{children}
    </DialogContent>
  </Dialog>;
}
