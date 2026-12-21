import { KitGlass } from './KitGlass.tsx';
import { cn } from '../lib/cn.ts';

/**
 * A status bar made like the Health ring: the groove is the kit's glass dish (a `data-glass-host`, drawn only in Liquid Glass) and the fill
 * is the tone colour with the shared gloss (`.bt-glassfill`, in the theme). Every Health bar goes through here, so they are one thing.
 * `fill` is the tone's background class (bg-good, bg-warn, bg-accent); `mark` draws a thin line at a fraction (0..1).
 */
export function GlassBar({ value, fill, className, mark, markTitle, duration = 700 }: { value: number; fill: string; className?: string; mark?: number; markTitle?: string; duration?: number }) {
  const w = Math.max(0, Math.min(100, value * 100));
  return (
    <div data-glass-host="" className={cn('bt-glassbar relative rounded-full bg-raised', className ?? 'mt-1 h-2.5')}>
      <KitGlass />
      <div className={cn('bt-glassfill relative h-full rounded-full transition-[width]', fill)} style={{ width: `${w}%`, transitionDuration: `${duration}ms`, ['--tint' as string]: `hsl(var(--${fill.replace('bg-', '')}))` }} />
      {mark !== undefined && mark > 0 && <div className="absolute inset-y-0 w-px bg-fg/70" style={{ left: `${Math.min(100, mark * 100)}%` }} title={markTitle} />}
    </div>
  );
}
