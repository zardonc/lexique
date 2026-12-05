import type { ComponentProps } from 'react';
import { cva } from 'class-variance-authority';
import type { VariantProps } from 'class-variance-authority';
import { cn } from '../../lib/utils';

const buttonVariants = cva(
  'lx-button inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-md text-sm font-medium disabled:opacity-50',
  {
    variants: {
      variant: {
        default: 'border border-primary bg-primary text-primary-foreground',
        outline: 'border border-border bg-surface text-foreground hover:bg-accent',
        ghost: 'border border-transparent bg-transparent text-muted hover:bg-accent hover:text-accent-foreground',
      },
      size: { default: 'min-h-10 px-4 py-2', icon: 'h-10 w-10 p-0' },
    },
    defaultVariants: { variant: 'default', size: 'default' },
  },
);

export function Button({ className, variant, size, type = 'button', ...props }: ComponentProps<'button'> & VariantProps<typeof buttonVariants>) {
  return <button data-slot="button" type={type} className={cn(buttonVariants({ variant, size }), className)} {...props} />;
}
