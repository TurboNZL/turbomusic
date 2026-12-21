import { Star } from 'lucide-react';
import type { Track } from '../lib/derive.ts';
import { cn } from '../lib/cn.ts';
import { usePendingThumbs } from '../lib/pendingThumbs.ts';

/**
 * Same behaviour as the original: '?' until rated, #rank for 10-star tracks, colour by band. One size on every page (the owner:
 * chips must not differ from page to page); `size` is kept so callers need not change.
 */
// eslint-disable-next-line @typescript-eslint/no-unused-vars
export function Rating({ track, size: _size }: { track: Track; size?: 'sm' | 'md' | 'lg' }) {
  const pending = usePendingThumbs((s) => s.n[track.id] ?? 0); // thumbs pressed but not saved yet still count as comparisons
  const comparisons = track.comparisons + pending;
  const r = track.effectiveRating;
  const countText = comparisons > 999 ? '1k+' : String(comparisons); // the count shrinks as it grows so the chip never changes size
  const unrated = r < 0.001;
  const label = comparisons === 0 ? '?' : track.tenStarRank ? `#${track.tenStarRank}` : r.toFixed(1);
  const color = unrated ? 'text-muted' : track.tenStarRank ? 'text-top' : r >= 7 ? 'text-good' : r >= 4 ? 'text-warn' : 'text-bad';
  return (
    <span title={`${comparisons} comparisons · score ${Math.round(track.elo)}${track.thumbs ? ` · ${track.thumbs > 0 ? '+' : ''}${track.thumbs} thumbs` : ''}`}
      className={cn('box-border inline-flex shrink-0 items-center justify-center gap-0.5 overflow-hidden rounded-full border border-line bg-surface font-bold tabular-nums', color,
        'h-6 w-[3.8rem] text-[10px]')}>
      <Star size={10} fill="currentColor" className="opacity-60" />
      {/* the label is always centred; the count only takes room once there is one */}
      <span className="bt-chip-text inline-block text-center" style={{ minWidth: '3ch' }}>{label}</span>
      {comparisons > 0 && <span className={cn('bt-chip-text inline-block text-center font-mono font-normal text-muted', 'w-3.5', countText.length >= 3 ? 'text-[7px]' : countText.length === 2 ? 'text-[8.5px]' : 'text-[10px]')} style={{ translate: '0 0.9px' }}>{countText}</span>}
    </span>
  );
}
