import { useEffect, useMemo, useRef, useState } from 'react';
import { Crosshair, RotateCcw, Search as SearchIcon, ThumbsUp, Undo2 } from 'lucide-react';
import { newId, type VoteData } from '@turbomusic/core';
import { useLibraryLive, type Track } from '../lib/derive.ts';
import { buildListens } from '../lib/listens.ts';
import { heardTrackIds } from '../lib/heard.ts';
import { useStore } from '../lib/store.ts';
import { answerPlacement, isPlaced, placedEqual, placedRank, placementCandidates, probeAt, questionsLeft, startPlacement, type Placement } from '../lib/placement.ts';
import { RankBoard, RankTop } from './RankBoard.tsx';
import { Cover } from './Cover.tsx';
import { addPendingThumb, clearPendingThumb } from '../lib/pendingThumbs.ts';
import { flushRefresh, scheduleRefresh } from '../lib/deferredRefresh.ts';

/** a placement answer is a deliberate "this one is better", a little more than an ordinary vote */
const PLACE_WEIGHT = 1.5;

/**
 * Rank > Place a song. Pick one song (the ones you thumbed up but have few votes are suggested), then answer a handful of "which is
 * better?" questions against songs from the middle of your ranking, then the middle of the half it belongs in, and so on, until its
 * position is clear. Every answer is saved as a normal vote.
 */
/** A song's score as a label: its place in the 10/10 list when it is a 10, else its rating out of 10 (a place like #673 means little on a 7.2). */
export const ratingBadge = (t: { effectiveRating: number; tenStarRank: number | null }) => (t.tenStarRank ? `#${t.tenStarRank}` : t.effectiveRating > 0.001 ? `${t.effectiveRating.toFixed(1)}/10` : 'Unrated');

export function PlaceRank({ initialId, slot }: { initialId?: string; slot: HTMLElement | null }) {
  const lib = useLibraryLive();
  const [subjectId, setSubjectId] = useState<string | undefined>(initialId);
  const [p, setP] = useState<Placement | null>(null);
  const [q, setQ] = useState('');
  const heard = useMemo(() => heardTrackIds(buildListens(lib)), [lib]);
  // the songs it is measured against: ones with enough votes to have a trustworthy place, best first (frozen when the placement starts)
  const [ranked, setRanked] = useState<Track[]>([]);
  const subject = subjectId ? lib.trackById.get(subjectId) : undefined;
  const suggestions = useMemo(() => placementCandidates(lib.tracks.filter((t) => t.file || heard.has(t.id)), 12), [lib, heard]);
  // songs you know that have hardly been compared: the ones a placement helps most
  const fresh = useMemo(() => lib.tracks.filter((t) => !t.versionOf && t.file && heard.has(t.id) && t.comparisons < 3 && !suggestions.some((x) => x.id === t.id)).sort((a, b) => a.comparisons - b.comparisons).slice(0, 12), [lib, heard, suggestions]);
  const found = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return needle ? lib.tracks.filter((t) => t.file && `${t.title} ${t.artistName} ${t.albumTitle ?? ''}`.toLowerCase().includes(needle)).slice(0, 12) : [];
  }, [lib, q]);

  function begin(id: string) {
    const list = lib.tracks.filter((t) => t.id !== id && !t.versionOf && t.comparisons >= 3).sort((a, b) => b.elo - a.elo);
    setSubjectId(id); setRanked(list); setP(list.length ? startPlacement(list.length) : null); setLast(null);
  }
  // opened from a track's menu: start straight away (once the library is there)
  useEffect(() => { if (initialId && !p && lib.trackById.has(initialId)) begin(initialId); }, [initialId, lib.trackById.size]); // eslint-disable-line react-hooks/exhaustive-deps
  const opponent = p && !isPlaced(p) ? ranked[probeAt(p)] : undefined;
  /** where the placement goes once the answer's animation has played */
  const after = useRef<Placement | null>(null);
  /** the last answer, so a slip can be taken back: the vote goes and the question comes back */
  const [last, setLast] = useState<{ id: string; before: Placement; ids: [string, string] } | null>(null);

  // leaving the page announces the votes that were saved quietly
  useEffect(() => () => flushRefresh(), []);

  function answer(kind: 'better' | 'worse' | 'equal') {
    if (!subject || !opponent || !p) return;
    const data: VoteData = { trackAId: subject.id, trackBId: opponent.id, winnerId: kind === 'equal' ? null : kind === 'better' ? subject.id : opponent.id, isEqual: kind === 'equal', timestamp: Date.now(), ...(kind === 'equal' ? {} : { weight: PLACE_WEIGHT }) };
    // saved now, announced later (see deferredRefresh): the question after this one never waits for the ratings to be worked out again
    const id = useStore.getState().put('votes', data, newId(), { quiet: true });
    const ids: [string, string] = [subject.id, opponent.id];
    for (const t of ids) addPendingThumb(t);
    const at = probeAt(p);
    const nextP = kind === 'equal' ? placedEqual(p, at) : answerPlacement(p, at, kind === 'better');
    setLast({ id, before: p, ids });
    const finished = isPlaced(nextP);
    if (finished) flushRefresh(); else scheduleRefresh(2200, () => { for (const t of ids) clearPendingThumb(t); }, 12_000);
    after.current = nextP;
    return kind === 'equal' ? 'Marked equal' : `Voted for ${kind === 'better' ? subject.title : opponent.title}`;
  }
  const next = () => { const to = after.current; after.current = null; if (!to) return; setP(to); if (isPlaced(to) && last) for (const t of last.ids) clearPendingThumb(t); };
  const undo = () => {
    if (!last) return false;
    useStore.getState().remove('votes', last.id, { quiet: true });
    for (const t of last.ids) clearPendingThumb(t);
    scheduleRefresh(2200);
    setP(last.before); setLast(null);
    return true;
  };
  /** "I can't decide": ask about a neighbour instead (the same song twice would learn nothing) */
  const skip = () => { if (p && !isPlaced(p)) { const at = probeAt(p); setP(p.hi - p.lo <= 1 ? { ...p, lo: p.hi } : at + 1 < p.hi ? { ...p, lo: at + 1 } : { ...p, hi: at }); } };

  // the Rank page stops the page from scrolling while you answer; the song picker is a long list, so it alone may scroll
  const picking = !subject || !p;
  useEffect(() => { if (!picking) return; const r = document.documentElement; r.dataset.rankScroll = '1'; return () => { delete r.dataset.rankScroll; }; }, [picking]);
  if (picking) {
    const tile = (t: Track, hint: string) => (
      <button key={t.id} type="button" className="bt-tile group w-full text-left" onClick={() => { begin(t.id); setQ(''); }}>
        <div className="relative">
          <Cover hash={t.cover} seed={t.albumTitle ?? t.title} className="transition-transform group-hover:scale-[1.02]" />
          <span className="absolute inset-0 grid place-items-center rounded-[inherit] bg-black/55 text-white opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"><span className="flex items-center gap-1.5 text-sm font-bold"><Crosshair size={18} />Place it</span></span>
          <span className="chip absolute bg-black/70 text-[11px] text-white" style={{ left: 6, top: 6 }}>{hint}</span>
        </div>
        <div className="bt-cap-t mt-2 truncate text-sm font-medium">{t.title}</div>
        <div className="bt-cap truncate text-xs text-muted">{t.artistName}</div>
      </button>
    );
    const grid = (list: Track[], hint: (t: Track) => string) => <div className="grid gap-3" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(8.5rem, 1fr))' }}>{list.map((t) => tile(t, hint(t)))}</div>;
    const votes = (t: Track) => `${t.comparisons} vote${t.comparisons === 1 ? '' : 's'}`;
    return (
      <div className="mx-auto w-full max-w-6xl space-y-6 pb-6">
        <div className="card relative overflow-hidden p-4 sm:p-5">
          <div className="pointer-events-none absolute inset-0 opacity-80" style={{ background: 'radial-gradient(90% 140% at 0% 0%, color-mix(in srgb, var(--accent) 26%, transparent), transparent 70%)' }} aria-hidden />
          <div className="relative flex flex-wrap items-center gap-4">
            <span className="grid h-14 w-14 shrink-0 place-items-center rounded-full bg-accent text-accent-fg"><Crosshair size={26} /></span>
            <div className="min-w-0 flex-1 basis-60">
              <h2 className="text-xl font-extrabold leading-tight">Place a song</h2>
              <p className="mt-0.5 text-sm text-muted">Pick one song and find where it really belongs. You get a handful of head-to-head questions against songs from the middle of your ranking, then up or down from there, until its position settles. Every answer is a vote.</p>
            </div>
            <label className="relative block basis-full sm:basis-72">
              <SearchIcon size={15} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted" />
              <input className="input w-full !pl-9" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search for a song…" aria-label="Search for a song to place" autoFocus={false} />
            </label>
          </div>
          {subject && !p && <p className="relative mt-3 text-sm text-warn">There are not enough ranked songs with audio to place “{subject.title}” against yet. Use Head to head first.</p>}
          {subjectId && !subject && <p className="relative mt-3 text-sm text-warn">That song is not in the library any more.</p>}
        </div>
        {q.trim() && <section><h3 className="mb-2 text-sm font-semibold uppercase tracking-wider text-muted">Results</h3>{found.length ? grid(found, (t) => t.effectiveRating > 0.001 ? `${t.effectiveRating.toFixed(1)}/10` : votes(t)) : <p className="text-sm text-muted">No song with audio matches.</p>}</section>}
        {!q.trim() && <>
          {suggestions.length > 0 && <section><h3 className="mb-2 flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-muted"><ThumbsUp size={15} className="text-accent" />Liked, with few votes</h3>{grid(suggestions, votes)}</section>}
          {fresh.length > 0 && <section><h3 className="mb-2 text-sm font-semibold uppercase tracking-wider text-muted">Played, hardly compared</h3>{grid(fresh, votes)}</section>}
          {!suggestions.length && !fresh.length && <p className="text-sm text-muted">Search for any song with audio above.</p>}
        </>}
      </div>
    );
  }

  const done = isPlaced(p);
  const total = ranked.length + 1;
  const place = placedRank(p);
  if (done) return (
    <div className="mx-auto w-full max-w-md pt-4">
      <div className="card overflow-hidden text-center" role="status">
        <Cover hash={subject.cover} seed={subject.albumTitle ?? subject.title} radius="0" className="w-full" />
        <div className="space-y-1 p-4">
          <div className="text-sm text-muted">“{subject.title}” now sits at about</div>
          <div className="text-4xl font-bold tabular-nums">#{place}<span className="text-lg font-normal text-muted"> of {total}</span></div>
          <div className="text-sm text-muted">rated {(lib.trackById.get(subject.id)?.effectiveRating ?? 0).toFixed(1)} after {p.asked} answer{p.asked === 1 ? '' : 's'}</div>
          <div className="flex flex-wrap justify-center gap-2 pt-2">
            <button className="btn btn-accent" onClick={() => { setP(null); setSubjectId(undefined); }}>Place another</button>
            {last && <button className="btn btn-ghost" onClick={undo}><Undo2 size={14} />Undo</button>}
          </div>
        </div>
      </div>
    </div>
  );
  // the two questions that can come after this one, so their previews are loaded either way
  const ahead = [true, false].map((better) => answerPlacement(p, probeAt(p), better)).filter((x) => !isPlaced(x)).map((x) => ranked[probeAt(x)]).filter((t): t is Track => !!t);
  return <>
    <RankTop slot={slot}>
      <span className="order-2 min-w-0 truncate font-medium">{subject.title}</span>
      <span className="order-3 text-xs text-muted">about {questionsLeft(p)} more · between #{p.lo + 1} and #{Math.min(total, p.hi + 1)} of {total}</span>
      <button type="button" className="btn btn-ghost order-4 !py-1 text-xs sm:ml-auto" onClick={() => { setP(null); setSubjectId(undefined); }}><RotateCcw size={13} />Another song</button>
    </RankTop>
    <RankBoard items={[{ id: subject.id, track: subject, accent: true }, { id: opponent!.id, track: opponent! }]} ahead={ahead}
      onAnswer={(id) => answer(id === subject.id ? 'better' : 'worse')} onEqual={() => answer('equal')} onNext={next} onSkip={skip} onUndo={undo} />
  </>;
}
