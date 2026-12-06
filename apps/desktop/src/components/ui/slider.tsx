import type { ComponentProps } from 'react';
import * as SliderPrimitive from '@radix-ui/react-slider';
import { cn } from '../../lib/utils';

export function Slider({ className, 'aria-label': label, 'aria-labelledby': labelledBy, 'aria-describedby': describedBy,
  'aria-valuetext': valueText, ...props }: ComponentProps<typeof SliderPrimitive.Root>) {
  return <SliderPrimitive.Root className={cn('lx-slider', className)} {...props}>
    <SliderPrimitive.Track className="lx-slider-track"><SliderPrimitive.Range className="lx-slider-range" /></SliderPrimitive.Track>
    <SliderPrimitive.Thumb className="lx-slider-thumb" aria-label={label} aria-labelledby={labelledBy}
      aria-describedby={describedBy} aria-valuetext={valueText} />
  </SliderPrimitive.Root>;
}
