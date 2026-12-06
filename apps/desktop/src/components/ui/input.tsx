import type { ComponentProps } from 'react';
import { cn } from '../../lib/utils';

export function Input({ className, type, ...props }: ComponentProps<'input'>) {
  return <input data-slot="input" type={type} className={cn('flex min-h-10 w-full min-w-0 rounded-md border border-border bg-surface px-3 py-2 text-sm disabled:opacity-50', className)} {...props} />;
}
