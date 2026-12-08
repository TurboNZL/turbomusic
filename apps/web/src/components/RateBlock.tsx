import { useState } from 'react';
import { Minus, Plus, ThumbsDown, ThumbsUp } from 'lucide-react';
import type { VoteData } from '@turbomusic/core';
import type { Track } from '../lib/derive.ts';
import { useStore } from '../lib/store.ts';
import { addMemory, removeMemory, usePendingMemories } from '../lib/memories.ts';
import { scheduleRefresh } from '../lib/deferredRefresh.ts';
import { cn } from '../lib/cn.ts';
import { addPendingThumb, clearPendingThumb } from '../lib/pendingThumbs.ts';

/**
 * Thumbs up / down (a half-weight Elo vote on this track alone) over a memories counter. The two rows are the same
 * width, so together they form one rectangle.
 */
/**
 * A press is saved at once but quietly (see `deferredRefresh`): the library, which every rating is derived from, is rebuilt only after you pause,
 * because rebuilding it on each press froze the button mid-press. What the press changes is shown from pending counters meanwhile.
 */
export function RateBlock({ track, className }: { track: Track; className?: string }) {
  const [pulse, setPulse] = useState<{ n: number; dir: 1 | -1; id: string } | null>(null);
  // the highlight belongs to the track it was given on; the next track starts clean
  const mine = pulse?.id === track.id ? pulse : null;
  const pendingMem = usePendingMemories((m) => m.n[track.id] ?? 0);
  const memories = Math.max(0, (track.memories ?? 0) + pendingMem);
  const thumb = (boost: 1 | -1) => {
    const data: VoteData = { trackAId: track.id, trackBId: '', winnerId: null, isEqual: false, boost, timestamp: Date.now() };
    setPulse((p) => ({ n: (p?.n ?? 0) + 1, dir: boost, id: track.id }));
    addPendingThumb(track.id); // the badge counts it now
    useStore.getState().put('votes', data, undefined, { quiet: true });
    scheduleRefresh(600, () => clearPendingThumb(track.id));
  };
  return (
    <div className={cn('grid w-[5.5rem] shrink-0 grid-cols-2 gap-1', className)}>
      <button type="button" className={cn('btn !px-0 !py-1.5', mine?.dir === 1 && 'text-good')} title="Thumbs up: nudges this track's Elo up" aria-label="Thumbs up" onClick={() => thumb(1)}>
        <ThumbsUp key={mine?.dir === 1 ? mine.n : 'u'} size={15} className={mine?.dir === 1 ? 'bt-thumb-pulse' : undefined} />
      </button>
      <button type="button" className={cn('btn !px-0 !py-1.5', mine?.dir === -1 && 'text-bad')} title="Thumbs down: nudges this track's Elo down" aria-label="Thumbs down" onClick={() => thumb(-1)}>
        <ThumbsDown key={mine?.dir === -1 ? mine.n : 'd'} size={15} className={mine?.dir === -1 ? 'bt-thumb-pulse' : undefined} />
      </button>
      <div role="group" aria-label="Memories" className="bt-mem col-span-2 flex items-stretch overflow-hidden rounded-theme border border-line/70 bg-raised/40 text-xs">
        <button type="button" className="bt-mem-b grid w-[1.7rem] place-items-center transition-colors hover:bg-hover disabled:opacity-35 disabled:hover:bg-transparent" title="Remove a memory" aria-label="Remove a memory" disabled={memories < 1} onClick={() => removeMemory(track.id, { defer: true })}><Minus size={12} /></button>
        <span className="flex-1 select-none py-1 text-center font-semibold tabular-nums" title="Memories">{memories}</span>
        <button type="button" className="bt-mem-b grid w-[1.7rem] place-items-center transition-colors hover:bg-hover" title="Add a memory" aria-label="Add a memory" onClick={() => addMemory(track.id, { defer: true })}><Plus size={12} /></button>
      </div>
    </div>
  );
}
