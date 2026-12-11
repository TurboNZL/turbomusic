import { useMemo, useState } from 'react';
import { Check, SkipForward, Undo2, X } from 'lucide-react';
import { useLibrary } from '../lib/derive.ts';
import { updateProfile } from '../lib/profile.ts';
import { usePreviews } from '../lib/usePreviews.ts';
import { useEditor } from '../lib/editor.ts';
import { cssMs } from '../lib/presence.ts';
import { RankCard } from './RankCard.tsx';
import { SingleDeck } from './SingleDeck.tsx';
import { Rating } from './Rating.tsx';

/**
 * Rank > "Is it a 10?": your best songs one at a time, each a 10/10 or not quite. The answers are saved with the library (`tenCalls`)
 * and anchor the stretched rating (Settings > Library): the lowest-rated song you called a 10 reads exactly 10. Votes are never touched.
 */
export function TenCheck() {
  const lib = useLibrary();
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
  const behind = pool.filter((t) => all[t.id] === undefined && !skipped.includes(t.id) && t.id !== next?.id).slice(0, 2);
  const tens = Object.values(all).filter(Boolean).length, nots = Object.values(all).filter((v) => !v).length;
  const answer = (id: string, v: boolean) => { setLocal((l) => ({ ...l, [id]: v })); setLast(id); updateProfile(lib, (p) => ({ ...p, settings: { ...p.settings, tenCalls: { ...((p.settings?.tenCalls ?? {}) as Record<string, boolean>), [id]: v } } })); };
  const undo = () => { if (!last) return; const id = last; setLast(null); setLocal((l) => { const n = { ...l }; delete n[id]; return n; }); updateProfile(lib, (p) => { const c = { ...((p.settings?.tenCalls ?? {}) as Record<string, boolean>) }; delete c[id]; return { ...p, settings: { ...p.settings, tenCalls: c } }; }); };
  const [settle, setSettle] = useState<boolean | null>(null);
  const preview = usePreviews(next ? [next] : [], !!next);
  const decide = (id: string, v: boolean) => {
    if (settle !== null) return;
    preview.stop(); setSettle(v);
    setTimeout(() => { answer(id, v); setSettle(null); }, cssMs('--vote-ms', 440));
  };
  return (
    <div className="mx-auto w-full max-w-md space-y-4 text-center">
      {next
        ? <div>
            <SingleDeck behind={behind}><RankCard key={next.id} t={next} className="h-full w-full" playing={preview.playing === next.id} onPreview={() => preview.toggle(next)}
              fx={settle === null ? null : settle ? 'win' : 'down'} badge={<Rating track={next} size="sm" />} onStats={() => useEditor.getState().open({ kind: 'track-details', id: next.id })}
              swipe={{ dirs: 'both', right: 'A 10', left: 'A 10', onSwipe: (d) => decide(next.id, d === 1) }}
              action={<span className="flex shrink-0 items-center gap-1">
                {last && <button className="btn btn-ghost !p-1.5" aria-label="Undo" title="Undo" onClick={(e) => { e.stopPropagation(); undo(); }}><Undo2 size={13} /></button>}
                <button className="btn btn-ghost !p-1.5" aria-label="Not sure yet" title="Not sure yet" onClick={(e) => { e.stopPropagation(); setSkipped((s) => [...s, next.id]); }}><SkipForward size={13} /></button>
                <button className="btn btn-accent shrink-0 !px-2.5 !py-1 text-xs" onClick={(e) => { e.stopPropagation(); decide(next.id, true); }}><Check size={13} /><span className="rk-lbl">A 10/10</span></button></span>} /></SingleDeck>
          </div>
        : <div className="card p-6 text-sm text-muted">{pool.length ? 'You have been through your top songs. Compare more songs to bring new ones up here.' : 'Rank some songs first: this picks from the ones you rate highest.'}{last && <div className="mt-3"><button className="btn btn-ghost !py-1 text-xs" onClick={undo}><Undo2 size={13} />Undo</button></div>}</div>}
    </div>
  );
}
