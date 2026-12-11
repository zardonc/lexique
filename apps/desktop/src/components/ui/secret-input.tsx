import { Eye, EyeOff } from 'lucide-react';
import type { ComponentProps, FocusEvent } from 'react';
import { Input } from './input';
import { cn } from '../../lib/utils';

interface SecretInputProps extends Omit<ComponentProps<'input'>, 'type'> {
  readonly visible: boolean;
  readonly onVisibleChange: (visible: boolean) => void;
  readonly showLabel: string;
  readonly hideLabel: string;
}

export function SecretInput({ visible, onVisibleChange, showLabel, hideLabel, className, disabled, ...props }: SecretInputProps) {
  function handleBlur(event: FocusEvent<HTMLDivElement>) {
    if (!event.currentTarget.contains(event.relatedTarget)) onVisibleChange(false);
  }
  const toggleLabel = visible ? hideLabel : showLabel;
  return <div className={cn('lx-secret-field', className)} onBlur={handleBlur}>
    <Input {...props} type={visible ? 'text' : 'password'} autoComplete="new-password" autoCapitalize="none" spellCheck={false} disabled={disabled} />
    <button type="button" className="lx-secret-toggle" aria-label={toggleLabel} aria-pressed={visible} title={toggleLabel} disabled={disabled}
      onClick={() => onVisibleChange(!visible)}>
      {visible ? <EyeOff size={18} aria-hidden="true" /> : <Eye size={18} aria-hidden="true" />}
    </button>
  </div>;
}
