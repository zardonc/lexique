import { useId, type ReactNode } from 'react';
import { ChevronDown } from 'lucide-react';
import { cn } from '../../lib/utils';

interface CollapsibleSectionProps {
  readonly title: string;
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  readonly badge?: ReactNode;
  readonly className?: string;
  readonly children: ReactNode;
}

export function CollapsibleSection({ title, open, onOpenChange, badge, className, children }: CollapsibleSectionProps) {
  const bodyId = useId();
  return <section className={cn('lx-collapsible', className)} data-open={open}>
    <button type="button" className="lx-collapsible-trigger" aria-expanded={open} aria-controls={bodyId} onClick={() => onOpenChange(!open)}>
      <span className="lx-collapsible-title">{title}</span>
      <span className="lx-collapsible-meta">
        {badge}
        <ChevronDown size={18} className="lx-collapsible-chevron" aria-hidden="true" />
      </span>
    </button>
    <div id={bodyId} className="lx-collapsible-body" hidden={!open}>
      {children}
    </div>
  </section>;
}
