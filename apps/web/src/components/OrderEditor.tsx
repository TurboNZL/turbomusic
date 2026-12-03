import { useMemo, useState } from 'react';
import { Pause, Play } from 'lucide-react';
import type { VoteData } from '@turbomusic/core';
import type { Library } from '../lib/derive.ts';
import { usePlayer } from '../lib/player.ts';
import { canPlay } from '../lib/spotifyPlayer.ts';
import { useStore } from '../lib/store.ts';
import { Cover } from './Cover.tsx';
import { Sortable } from './Sortable.tsx';
import { cn } from '../lib/cn.ts';

type Album = Library['albums'][number];

/**
 * Put an album's songs in order of preference, in the album page itself like "Edit tracks" (the songs can be played while deciding).
 * Favourite first. Saving turns the order into votes between neighbours, each marked `order`: they guide the ratings but count less as the
 * songs are compared the ordinary way (see library.ts), so a first impression does not outweigh later votes.
 */
export function OrderEditor({ album, lib, onDone }: { album: Album; lib: Library; onDone: () => void }) {
  const put = useStore((s) => s.put);
  const play = usePlayer((s) => s.play);
  const toggle = usePlayer((s) => s.toggle);
  const currentId = usePlayer((s) => s.queue.currentId);
  const playing = usePlayer((s) => s.playing);
  const start = useMemo(() => album.trackIds.filter((x) => lib.trackById.has(x)), [album, lib]);
  const [list, setList] = useState<string[]>(start);
  const save = () => {
    const now = Date.now();
    list.slice(0, -1).forEach((a, i) => { const data: VoteData = { trackAId: a, trackBId: list[i + 1], winnerId: a, isEqual: false, order: true, timestamp: now + i }; put('votes', data); });
    onDone();
  };
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-2">
        <p className="mr-auto text-sm text-muted">Play the songs, then drag your favourite to the top. The order only guides the ratings: it counts less the more you compare these songs the ordinary way.</p>
        <span className="text-xs text-muted">{list.length < 2 ? 'Needs at least two songs' : `${list.length - 1} comparisons will be saved`}</span>
        <button className="btn" onClick={onDone}>Cancel</button><button className="btn btn-accent" disabled={list.length < 2} onClick={save}>Save the order</button>
      </div>
      <div className="card overflow-hidden">
        <Sortable items={list} keyOf={(id) => id} onReorder={setList} className="divide-y divide-line/60" rowClass="bg-surface"
          render={(tid, { handle, index: i }) => {
            const t = lib.trackById.get(tid)!; const here = currentId === tid; const ok = canPlay(t);
            return (
              <div className={cn('flex items-center gap-2 px-3 py-2 text-sm', here && 'bg-accent/10')}>
                {handle}
                <span className="w-6 shrink-0 text-right text-xs tabular-nums text-muted">{i + 1}</span>
                <button type="button" disabled={!ok} className="group relative shrink-0 disabled:opacity-50" aria-label={here && playing ? `Pause ${t.title}` : `Play ${t.title}`}
                  onClick={() => (here ? toggle() : play(tid, list, { type: 'album', id: album.id }))}>
                  <Cover hash={t.cover} seed={t.albumTitle ?? t.title} className="h-10 w-10">
                    <span className="absolute inset-0 flex items-center justify-center bg-black/50 text-white opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100 data-[on=true]:opacity-100" data-on={here}>
                      {here && playing ? <Pause size={16} fill="currentColor" /> : <Play size={16} fill="currentColor" />}</span>
                  </Cover>
                </button>
                <span className="min-w-0 flex-1"><span className="block truncate font-medium">{t.title}</span><span className="block truncate text-xs text-muted">{t.artistName}</span></span>
              </div>
            );
          }} />
      </div>
    </div>
  );
}
