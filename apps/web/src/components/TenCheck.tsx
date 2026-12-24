import { useEffect, useMemo, useRef, useState } from 'react';
import { useLibrary, type Track } from '../lib/derive.ts';
import { updateProfile } from '../lib/profile.ts';
import { RankBoard } from './RankBoard.tsx';

/**
 * Rank > "Is it a 10?": your best songs one at a time, each a 10/10 or not quite. The answers are saved with the library (`tenCalls`)
 * and anchor the stretched rating (Settings > Library): the lowest-rated song you called a 10 reads exactly 10. Votes are never touched.
 */
export function TenCheck() {
  const lib = useLibrary();
  const calls = (lib.profile?.settings?.tenCalls ?? {}) as Record<string, boolean>;
  const [skipped, setSkipped] = useState<string[]>([]);
  // answers of this visit, ahead of the saved ones (the library catches up a moment later); undefined = taken back
  const [local, setLocal] = useState<Record<string, boolean | undefined>>({});
  const all: Record<string, boolean | undefined> = { ...calls, ...local };
  const pool = useMemo(() => {
    const ranked = lib.tracks.filter((t) => t.comparisons > 0 && !t.versionOf).sort((a, b) => b.effectiveRating - a.effectiveRating || b.elo - a.elo);
    return ranked.slice(0, Math.max(20, Math.ceil(ranked.length * 0.2)));
  }, [lib]);
  /** the song on screen is held until the next one is asked for: an answer must not swap it in the middle of its animation */
  const [cur, setCur] = useState<string | null>(null);
  const open = pool.filter((t) => all[t.id] === undefined && !skipped.includes(t.id));
  const rest = open.filter((t) => t.id !== cur);
  const now: Track | undefined = (cur ? lib.trackById.get(cur) : undefined) ?? open[0];
  useEffect(() => { if (!cur && open[0]) setCur(open[0].id); }, [cur, open]);
  const last = useRef<string | null>(null);
  const save = (id: string, v: boolean | undefined) => {
    setLocal((l) => ({ ...l, [id]: v }));
    updateProfile(lib, (p) => { const c = { ...((p.settings?.tenCalls ?? {}) as Record<string, boolean>) }; if (v === undefined) delete c[id]; else c[id] = v; return { ...p, settings: { ...p.settings, tenCalls: c } }; });
  };
  const next = () => setCur(rest[0]?.id ?? null);
  if (!now) return <div className="card mx-auto w-full max-w-md p-6 text-center text-sm text-muted">{pool.length ? 'You have been through your top songs. Compare more songs to bring new ones up here.' : 'Rank some songs first: this picks from the ones you rate highest.'}</div>;
  return <RankBoard items={[{ id: now.id, track: now }]} ahead={rest.slice(0, 2)} behind={rest.slice(0, 2)} ask={{ yes: 'A 10', no: 'Not a 10' }}
    onAnswer={(id, yes) => { last.current = id; save(id, yes); return yes ? `${now.title} is a 10` : `${now.title}: not a 10`; }}
    onNext={next} onSkip={() => { setSkipped((s) => [...s, now.id]); next(); }}
    onUndo={() => { const id = last.current; if (!id) return false; last.current = null; save(id, undefined); setCur(id); return true; }} />;
}
