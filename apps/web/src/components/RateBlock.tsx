import { useState } from 'react';
import { Minus, Plus, ThumbsDown, ThumbsUp } from 'lucide-react';
import type { VoteData } from '@turbomusic/core';
import type { Track } from '../lib/derive.ts';
import { useStore } from '../lib/store.ts';
import { addMemory, removeMemory } from '../lib/memories.ts';
import { cn } from '../lib/cn.ts';
import { addPendingThumb, clearPendingThumb } from '../lib/pendingThumbs.ts';

/**
 * Thumbs up / down (a half-weight Elo vote on this track alone) over a memories counter. The two rows are the same
 * width, so together they form one rectangle.
 */
/** run after the next paint, so a press shows its effect before the library is rebuilt */
const later = (fn: () => void) => requestAnimationFrame(() => setTimeout(fn, 0));

/**
 * A thumb is saved a moment after the press, in an idle slot, and several quick presses are saved together. Saving a vote rebuilds the whole
 * derived library (every vote is replayed to rate the songs), which blocks the screen for a while on a big library: done at once it froze the
 * button mid-press, which is what made it feel laggy. The press itself only does the cheap part (the highlight and the pulse).
 */
const queued: VoteData[] = [];
let flushTimer: ReturnType<typeof setTimeout> | undefined;
function flushVotes() {
  clearTimeout(flushTimer); flushTimer = undefined;
  const batch = queued.splice(0);
  if (!batch.length) return;
  const put = useStore.getState().put;
  const idle = (window as unknown as { requestIdleCallback?: (f: () => void, o?: { timeout: number }) => void }).requestIdleCallback;
  const save = () => { for (const v of batch) { put('votes', v); clearPendingThumb(v.trackAId); } };
  // whatever happens the votes are saved within 1.5 s of the idle slot being asked for
  if (idle) idle(save, { timeout: 1500 }); else setTimeout(save, 0);
}
function queueVote(v: VoteData) { queued.push(v); clearTimeout(flushTimer); flushTimer = setTimeout(flushVotes, 150); }
if (typeof window !== 'undefined') {
  // a vote waiting for its slot must not be lost when the app is closed or sent to the background
  window.addEventListener('pagehide', () => { const b = queued.splice(0); const put = useStore.getState().put; for (const v of b) { put('votes', v); clearPendingThumb(v.trackAId); } });
  document.addEventListener('visibilitychange', () => { if (document.hidden) { const b = queued.splice(0); const put = useStore.getState().put; for (const v of b) { put('votes', v); clearPendingThumb(v.trackAId); } } });
}

export function RateBlock({ track, className }: { track: Track; className?: string }) {
  const [pulse, setPulse] = useState<{ n: number; dir: 1 | -1; id: string } | null>(null);
  // the highlight belongs to the track it was given on; the next track starts clean
  const mine = pulse?.id === track.id ? pulse : null;
  const memories = track.memories ?? 0;
  const thumb = (boost: 1 | -1) => {
    const data: VoteData = { trackAId: track.id, trackBId: '', winnerId: null, isEqual: false, boost, timestamp: Date.now() };
    setPulse((p) => ({ n: (p?.n ?? 0) + 1, dir: boost, id: track.id }));
    addPendingThumb(track.id); // the badge counts it now; the save follows
    queueVote(data);
  };
  return (
    <div className={cn('grid w-[5.5rem] shrink-0 grid-cols-2 gap-1', className)}>
      <button type="button" className={cn('btn !px-0 !py-1.5', mine?.dir === 1 && 'text-good')} title="Thumbs up: nudges this track's Elo up" aria-label="Thumbs up" onClick={() => thumb(1)}>
        <ThumbsUp key={mine?.dir === 1 ? mine.n : 'u'} size={15} className={mine?.dir === 1 ? 'bt-thumb-pulse' : undefined} />
      </button>
      <button type="button" className={cn('btn !px-0 !py-1.5', mine?.dir === -1 && 'text-bad')} title="Thumbs down: nudges this track's Elo down" aria-label="Thumbs down" onClick={() => thumb(-1)}>
        <ThumbsDown key={mine?.dir === -1 ? mine.n : 'd'} size={15} className={mine?.dir === -1 ? 'bt-thumb-pulse' : undefined} />
      </button>
      <div className="col-span-2 grid grid-cols-[1.6rem_1fr_1.6rem] items-center rounded-theme border border-line/70 bg-raised/40 text-xs">
        <button type="button" className="btn btn-ghost !p-1" title="Remove a memory" aria-label="Remove a memory" disabled={memories < 1} onClick={() => later(() => removeMemory(track.id))}><Minus size={12} /></button>
        <span className="text-center font-semibold tabular-nums" title="Memories">{memories}</span>
        <button type="button" className="btn btn-ghost !p-1" title="Add a memory" aria-label="Add a memory" onClick={() => later(() => addMemory(track.id))}><Plus size={12} /></button>
      </div>
    </div>
  );
}
