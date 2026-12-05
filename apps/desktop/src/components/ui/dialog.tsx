import { useRef, type ComponentProps } from 'react';
import * as DialogPrimitive from '@radix-ui/react-dialog';
import { cn } from '../../lib/utils';

export const Dialog = DialogPrimitive.Root;
export const DialogTitle = DialogPrimitive.Title;
export const DialogDescription = DialogPrimitive.Description;

export function DialogContent({ className, children, onOpenAutoFocus, onCloseAutoFocus, ...props }: ComponentProps<typeof DialogPrimitive.Content>) {
  const invoker = useRef<HTMLElement | null>(null);
  return <DialogPrimitive.Portal container={document.querySelector('.app')}>
    <DialogPrimitive.Overlay className="lx-dialog-overlay" />
    <DialogPrimitive.Content className={cn('lx-dialog-content', className)}
      onInteractOutside={(event) => event.preventDefault()}
      onOpenAutoFocus={(event) => {
        invoker.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        onOpenAutoFocus?.(event);
      }}
      onCloseAutoFocus={(event) => {
        event.preventDefault();
        if (invoker.current?.isConnected) invoker.current.focus();
        onCloseAutoFocus?.(event);
      }} {...props}>{children}</DialogPrimitive.Content>
  </DialogPrimitive.Portal>;
}
