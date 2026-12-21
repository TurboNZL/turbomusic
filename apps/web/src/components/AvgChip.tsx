import { Star } from 'lucide-react';
import { cn } from '../lib/cn.ts';

/** An average rating drawn like a song's rating badge (round chip, star, colour by band), with "avg" in front so it is not mistaken for a song's rating. */
export function AvgChip({ value, size = 'md', className }: { value: number | null; size?: 'sm' | 'md' | 'lg'; className?: string }) {
  const none = value == null || value < 0.001;
  const color = none ? 'text-muted' : value! >= 7 ? 'text-good' : value! >= 4 ? 'text-warn' : 'text-bad';
  return (
    <span title={none ? 'No average yet' : `Average rating ${value!.toFixed(2)}`} className={cn('inline-flex items-center gap-1 rounded-full border border-line bg-surface font-bold tabular-nums', color,
      size === 'sm' && 'h-6 px-2 text-[10px]', size === 'md' && 'h-7 px-2.5 text-xs', size === 'lg' && 'h-9 px-3.5 text-lg', className)}>
      <span className="bt-chip-text text-[0.7em] font-semibold uppercase tracking-wide text-muted">avg</span>
      <Star size={size === 'lg' ? 16 : size === 'sm' ? 10 : 12} fill="currentColor" className="opacity-60" style={{ translate: '0 -0.85px' }} /><span className="bt-chip-text" style={{ translate: '0 -0.85px' }}>{none ? '?' : value!.toFixed(1)}</span>
    </span>
  );
}
