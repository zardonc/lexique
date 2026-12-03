import { useState, type ReactNode } from 'react';
import { Info, X } from 'lucide-react';
import { Button } from './button';
import { Dialog, DialogContent, DialogTitle } from './dialog';

export function InformationDialog({ title, closeLabel, children }: {
  readonly title: string; readonly closeLabel: string; readonly children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  return <Dialog open={open} onOpenChange={setOpen}>
    <Button variant="ghost" size="icon" aria-label={title} title={title} onClick={() => setOpen(true)}>
      <Info size={18} aria-hidden="true" />
    </Button>
    <DialogContent className="information-dialog" aria-describedby={undefined}>
      <header><DialogTitle>{title}</DialogTitle>
        <Button variant="ghost" size="icon" aria-label={closeLabel} title={closeLabel} onClick={() => setOpen(false)}><X size={18} aria-hidden="true" /></Button>
      </header>
      {children}
    </DialogContent>
  </Dialog>;
}
