import type { ReactNode } from 'react';
import { cn } from '../../lib/utils';

export type StatusTone = 'neutral' | 'primary' | 'positive' | 'warning';

export function StatusBadge({ tone = 'neutral', className, children, ...props }: {
  readonly tone?: StatusTone;
  readonly className?: string;
  readonly children: ReactNode;
  readonly 'aria-live'?: 'polite' | 'off' | 'assertive';
}) {
  return <span className={cn('lx-status-badge', className)} data-tone={tone} {...props}>{children}</span>;
}
