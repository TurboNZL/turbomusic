import { useMemo, useState } from 'react';
import { Check, Play, SkipForward, Undo2, X } from 'lucide-react';
import { useLibrary } from '../lib/derive.ts';
import { updateProfile } from '../lib/profile.ts';
import { usePlayer } from '../lib/player.ts';
import { canPlay } from '../lib/spotifyPlayer.ts';
import { Cover } from './Cover.tsx';
import { Rating } from './Rating.tsx';

/**
 * Rank > "Is it a 10?": your best songs one at a time, each a 10/10 or not quite. The answers are saved with the library (`tenCalls`)
 * and anchor the stretched rating (Settings > Library): the lowest-rated song you called a 10 reads exactly 10. Votes are never touched.
 */
export function TenCheck() {
  const lib = useLibrary();
  const play = usePlayer((s) => s.play);
  const calls = (lib.profile?.settings?.tenCalls ?? {}) as Record<string, boolean>;
  const [skipped, setSkipped] = useState<string[]>([]);
  const [last, setLast] = useState<string | null>(null);
  const [local, setLocal] = useState<Record<string, boolean>>({});
  const all = { ...calls, ...local };
  const pool = useMemo(() => {
    const ranked = lib.tracks.filter((t) => t.comparisons > 0 && !t.versionOf).sort((a, b) => b.effectiveRating - a.effectiveRating || b.elo - a.elo);
    return ranked.slice(0, Math.max(20, Math.ceil(ranked.length * 0.2)));
  }, [lib]);
  const next = pool.find((t) => all[t.id] === undefined && !skipped.includes(t.id));
  const tens = Object.values(all).filter(Boolean).length, nots = Object.values(all).filter((v) => !v).length;
  const answer = (id: string, v: boolean) => { setLocal((l) => ({ ...l, [id]: v })); setLast(id); updateProfile(lib, (p) => ({ ...p, settings: { ...p.settings, tenCalls: { ...((p.settings?.tenCalls ?? {}) as Record<string, boolean>), [id]: v } } })); };
  const undo = () => { if (!last) return; const id = last; setLast(null); setLocal((l) => { const n = { ...l }; delete n[id]; return n; }); updateProfile(lib, (p) => { const c = { ...((p.settings?.tenCalls ?? {}) as Record<string, boolean>) }; delete c[id]; return { ...p, settings: { ...p.settings, tenCalls: c } }; }); };
  return (
    <div className="mx-auto w-full max-w-md space-y-4 text-center">
      <p className="text-sm text-muted">Your best-rated songs, one at a time. Call the ones that are truly a 10/10: the lowest of them sets where 10 sits on your stretched rating (turn it on in Settings › Library). {tens} called 10, {nots} not quite.</p>
      {next
        ? <div className="card space-y-3 p-4">
            <div className="mx-auto w-full max-w-[16rem]"><Cover hash={next.cover} seed={next.albumTitle ?? next.title} className="w-full" /></div>
            <div><div className="truncate text-lg font-semibold">{next.title}</div><div className="truncate text-sm text-muted">{next.artistName}</div></div>
            <div className="flex items-center justify-center gap-2 text-sm"><Rating track={next} /><span className="text-muted">{next.effectiveRating.toFixed(1)}/10 now</span></div>
            <button className="btn mx-auto" disabled={!canPlay(next)} onClick={() => play(next.id, [next.id], { type: 'search', id: 'Is it a 10?' })}><Play size={15} fill="currentColor" />Listen</button>
            <div className="grid grid-cols-2 gap-2">
              <button className="btn" onClick={() => answer(next.id, false)}><X size={15} />Not quite</button>
              <button className="btn btn-accent" onClick={() => answer(next.id, true)}><Check size={15} />A 10/10</button>
            </div>
            <div className="flex justify-center gap-2"><button className="btn btn-ghost !py-1 text-xs" onClick={() => setSkipped((s) => [...s, next.id])}><SkipForward size={13} />Not sure yet</button>
              {last && <button className="btn btn-ghost !py-1 text-xs" onClick={undo}><Undo2 size={13} />Undo</button>}</div>
          </div>
        : <div className="card p-6 text-sm text-muted">{pool.length ? 'You have been through your top songs. Compare more songs to bring new ones up here.' : 'Rank some songs first: this picks from the ones you rate highest.'}{last && <div className="mt-3"><button className="btn btn-ghost !py-1 text-xs" onClick={undo}><Undo2 size={13} />Undo</button></div>}</div>}
    </div>
  );
}
