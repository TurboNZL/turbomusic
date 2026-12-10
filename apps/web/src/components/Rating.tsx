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
      className={cn('box-border inline-flex shrink-0 items-center justify-center gap-0.5 overflow-hidden rounded-full border border-line bg-surface font-bold tabular-nums', color,
        size === 'sm' && 'h-6 w-[3.8rem] text-[10px]', size === 'md' && 'h-7 w-[4.4rem] text-xs', size === 'lg' && 'h-8 w-[5.2rem] text-sm')}>
      <Star size={size === 'sm' ? 10 : 12} fill="currentColor" className="opacity-60" />
      {/* the label is always centred; the count only takes room once there is one */}
      <span className="inline-flex h-full items-center justify-center text-center leading-none pt-[.12em]" style={{ minWidth: '3ch' }}>{label}</span>
      {comparisons > 0 && <span className={cn('inline-flex h-full items-center justify-center text-center font-mono font-normal leading-none pt-[.12em] text-muted', size === 'sm' ? 'w-3.5' : size === 'md' ? 'w-[1.15rem]' : 'w-6', countText.length >= 3 ? 'text-[7px]' : countText.length === 2 ? 'text-[8.5px]' : 'text-[10px]')}>{countText}</span>}
    </span>
  );
}
