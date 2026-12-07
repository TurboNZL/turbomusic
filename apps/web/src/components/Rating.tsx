import { Star } from 'lucide-react';
import type { Track } from '../lib/derive.ts';
import { cn } from '../lib/cn.ts';
import { usePendingThumbs } from '../lib/pendingThumbs.ts';

/** Same behaviour as the original: '?' until rated, #rank for 10-star tracks, colour by band. */
export function Rating({ track, size = 'md' }: { track: Track; size?: 'sm' | 'md' | 'lg' }) {
  const pending = usePendingThumbs((s) => s.n[track.id] ?? 0); // thumbs pressed but not saved yet still count as comparisons
  const comparisons = track.comparisons + pending;
  const r = track.effectiveRating;
  const countText = comparisons > 999 ? '1k+' : String(comparisons); // the count shrinks as it grows so the chip never changes size
  const unrated = r < 0.001;
  const label = unrated && comparisons < 3 ? '?' : track.tenStarRank ? `#${track.tenStarRank}` : r.toFixed(1);
  const color = unrated ? 'text-muted' : track.tenStarRank ? 'text-top' : r >= 7 ? 'text-good' : r >= 4 ? 'text-warn' : 'text-bad';
  return (
    <span title={`${comparisons} comparisons · score ${Math.round(track.elo)}${track.thumbs ? ` · ${track.thumbs > 0 ? '+' : ''}${track.thumbs} thumbs` : ''}`}
      className={cn('inline-flex shrink-0 items-center justify-center gap-1 rounded-full border border-line bg-surface font-bold tabular-nums', color,
        size === 'sm' && 'h-6 w-[3.6rem] text-[10px]', size === 'md' && 'h-7 w-[4.4rem] text-xs', size === 'lg' && 'h-8 w-[5.2rem] text-sm')}>
      <Star size={size === 'sm' ? 10 : 12} fill="currentColor" className="opacity-60" />
      {label}
      {comparisons > 0 && <span className={cn('font-mono font-normal leading-none text-muted', countText.length >= 3 ? 'text-[7px]' : countText.length === 2 ? 'text-[8.5px]' : 'text-[10px]')}>{countText}</span>}
    </span>
  );
}
