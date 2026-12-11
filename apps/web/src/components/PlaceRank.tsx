import { useEffect, useMemo, useRef, useState } from 'react';
import { Crosshair, Equal, RotateCcw, Search as SearchIcon, SkipForward, ThumbsUp, Undo2 } from 'lucide-react';
import { newId, type VoteData } from '@turbomusic/core';
import { useLibraryLive, type Track } from '../lib/derive.ts';
import { buildListens } from '../lib/listens.ts';
import { heardTrackIds } from '../lib/heard.ts';
import { useStore } from '../lib/store.ts';
import { usePreviews } from '../lib/usePreviews.ts';
import { answerPlacement, isPlaced, placedEqual, placedRank, placementCandidates, probeAt, questionsLeft, startPlacement, type Placement } from '../lib/placement.ts';
import { cssMs } from '../lib/presence.ts';
import { haptic } from '../lib/haptics.ts';
import { RankCard } from './RankCard.tsx';
import { Cover } from './Cover.tsx';
import { Rating } from './Rating.tsx';
import { useEditor } from '../lib/editor.ts';
import { useCompact, useFitHeight } from '../lib/useFitHeight.ts';
import { addPendingThumb, clearPendingThumb } from '../lib/pendingThumbs.ts';
import { flushRefresh, scheduleRefresh } from '../lib/deferredRefresh.ts';
import { cn } from '../lib/cn.ts';

/** a placement answer is a deliberate "this one is better", a little more than an ordinary vote */
const PLACE_WEIGHT = 1.5;

/**
 * Rank > Place a song. Pick one song (the ones you thumbed up but have few votes are suggested), then answer a handful of "which is
 * better?" questions against songs from the middle of your ranking, then the middle of the half it belongs in, and so on, until its
 * position is clear. Every answer is saved as a normal vote.
 */
/** A song's score as a label: its place in the 10/10 list when it is a 10, else its rating out of 10 (a place like #673 means little on a 7.2). */
export const ratingBadge = (t: { effectiveRating: number; tenStarRank: number | null }) => (t.tenStarRank ? `#${t.tenStarRank}` : t.effectiveRating > 0.001 ? `${t.effectiveRating.toFixed(1)}/10` : 'Unrated');

export function PlaceRank({ initialId }: { initialId?: string }) {
  const lib = useLibraryLive();
  const edit = useEditor((s) => s.open);
  const [subjectId, setSubjectId] = useState<string | undefined>(initialId);
  const [p, setP] = useState<Placement | null>(null);
  const [settle, setSettle] = useState<'win' | 'lose' | 'equal' | null>(null);
  const [q, setQ] = useState('');
  const lastArrow = useRef<string | null>(null);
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
    setSubjectId(id); setRanked(list); setP(list.length ? startPlacement(list.length) : null); setSettle(null); setLast(null);
  }
  // opened from a track's menu: start straight away (once the library is there)
  useEffect(() => { if (initialId && !p && lib.trackById.has(initialId)) begin(initialId); }, [initialId, lib.trackById.size]); // eslint-disable-line react-hooks/exhaustive-deps
  const opponent = p && !isPlaced(p) ? ranked[probeAt(p)] : undefined;
  const tracks = [subject, opponent].filter((t): t is Track => !!t);
  const preview = usePreviews(tracks, !!subject && !!opponent && !settle);
  const fit = useFitHeight();
  const compact = useCompact(fit.height);
  /** the last answer, so a slip can be taken back: the vote goes and the question comes back */
  const [last, setLast] = useState<{ id: string; before: Placement; ids: [string, string] } | null>(null);

  // leaving the page announces the votes that were saved quietly
  useEffect(() => () => flushRefresh(), []);

  function answer(kind: 'better' | 'worse' | 'equal') {
    if (!subject || !opponent || !p || settle) return;
    const data: VoteData = { trackAId: subject.id, trackBId: opponent.id, winnerId: kind === 'equal' ? null : kind === 'better' ? subject.id : opponent.id, isEqual: kind === 'equal', timestamp: Date.now(), ...(kind === 'equal' ? {} : { weight: PLACE_WEIGHT }) };
    // saved now, announced later (see deferredRefresh): the question after this one never waits for the ratings to be worked out again
    const id = useStore.getState().put('votes', data, newId(), { quiet: true });
    const ids: [string, string] = [subject.id, opponent.id];
    for (const t of ids) addPendingThumb(t);
    haptic('confirm');
    preview.stop();
    lastArrow.current = null;
    const at = probeAt(p);
    const nextP = kind === 'equal' ? placedEqual(p, at) : answerPlacement(p, at, kind === 'better');
    setLast({ id, before: p, ids });
    const finished = isPlaced(nextP);
    if (finished) flushRefresh(); else scheduleRefresh(2200, () => { for (const t of ids) clearPendingThumb(t); }, 12_000);
    const wait = cssMs('--vote-ms', 440);
    setSettle(kind === 'better' ? 'win' : kind === 'worse' ? 'lose' : 'equal');
    setTimeout(() => { setSettle(null); setP(nextP); if (finished) for (const t of ids) clearPendingThumb(t); }, wait);
  }
  const undo = () => {
    if (!last || settle) return;
    useStore.getState().remove('votes', last.id, { quiet: true });
    for (const t of last.ids) clearPendingThumb(t);
    scheduleRefresh(2200);
    preview.stop(); setP(last.before); setLast(null);
  };
  /** "I can't decide": ask about a neighbour instead (the same song twice would learn nothing) */
  const skip = () => { if (p && !isPlaced(p) && !settle) { const at = probeAt(p); preview.stop(); setP(p.hi - p.lo <= 1 ? { ...p, lo: p.hi } : at + 1 < p.hi ? { ...p, lo: at + 1 } : { ...p, hi: at }); } };

  // the same keys as head to head: ← or → once previews that side, the same arrow again picks it; ↓ is equal, ↑ asks about another song, Z takes it back
  useEffect(() => {
    if (!subject || !opponent) return;
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement).tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || e.repeat || e.metaKey || e.ctrlKey || e.altKey) return;
      const held = document.activeElement; if (held instanceof HTMLElement && held.closest('.vote-card')) held.blur();
      if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        e.preventDefault();
        const t = e.key === 'ArrowLeft' ? subject : opponent;
        if (lastArrow.current === `${e.key}|${opponent.id}`) answer(e.key === 'ArrowLeft' ? 'better' : 'worse');
        else { lastArrow.current = `${e.key}|${opponent.id}`; if (preview.playing !== t.id) preview.toggle(t); }
      } else if (e.key === 'ArrowDown') { e.preventDefault(); answer('equal'); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); skip(); }
      else if (e.key.toLowerCase() === 'z' && last) undo();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }); // every render: the handlers close over the current question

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
  // the same board as head to head: two cards filling the room, one row of buttons under them
  return (
    <div ref={fit.ref} className="mx-auto flex w-full max-w-6xl flex-col" style={{ height: fit.height ?? 'calc(100dvh - 16rem)' }}>
      {!compact && <div className="mb-1.5 flex shrink-0 flex-wrap items-center gap-x-3 text-sm">
        <span className="min-w-0 truncate font-medium">Placing “{subject.title}”</span>
        <span className="text-xs text-muted">about {questionsLeft(p)} more · between #{p.lo + 1} and #{Math.min(total, p.hi + 1)} of {total}</span>
        <button className="btn btn-ghost ml-auto !py-0.5 text-xs" onClick={() => { setP(null); setSubjectId(undefined); preview.stop(); }}><RotateCcw size={13} />Another song</button>
      </div>}
      <div className="rk-stage"><div className={cn('rk-pair', compact && 'rk-pair-tight')}>
        {[subject, opponent!].map((t, i) => (
          <RankCard key={t.id} t={t} compact={compact} playing={preview.playing === t.id} onPreview={() => { if (!settle) preview.toggle(t); }} accent={i === 0}
            fx={settle === (i === 0 ? 'win' : 'lose') ? 'win' : settle === (i === 0 ? 'lose' : 'win') ? 'lose' : settle === 'equal' ? 'equal' : null}
            swipe={{ dirs: 'both', right: 'Pick', onSwipe: () => answer(i === 0 ? 'better' : 'worse') }}
            badge={<Rating track={t} size="sm" />} onStats={() => edit({ kind: 'track-details', id: t.id })}
            action={<button className="btn btn-accent shrink-0 !px-2.5 !py-1 text-xs" onClick={(e) => { e.stopPropagation(); answer(i === 0 ? 'better' : 'worse'); }}>{i === 0 ? '← ' : ''}This one{i === 1 ? ' →' : ''}</button>} />
        ))}
      </div></div>
      <div className={cn('flex shrink-0 flex-col items-center gap-1', compact ? 'mt-1' : 'mt-2 sm:mt-3')}>
        <div className="flex flex-wrap justify-center gap-1.5">
          <button className="btn shrink-0 whitespace-nowrap !px-2.5 !py-1 text-xs" onClick={() => answer('equal')} title="About as good: it goes right here"><Equal size={14} />Equal<Key k="↓" /></button>
          <button className="btn btn-ghost shrink-0 whitespace-nowrap !px-2.5 !py-1 text-xs" onClick={skip} title="Cannot decide: ask about a different song"><SkipForward size={14} />Skip<Key k="↑" /></button>
          {last && <button className="btn btn-ghost shrink-0 whitespace-nowrap !px-2.5 !py-1 text-xs" onClick={undo} title="Take back your last answer (Z)"><Undo2 size={14} />Undo<Key k="Z" /></button>}
        </div>
        <div className={cn('h-4 w-full truncate text-center text-[11px] leading-4 text-muted', compact && 'sr-only')}><span className="hidden sm:inline">← or → once previews, twice picks that song. </span><span className="sm:hidden">Tap to preview, swipe to pick.</span></div>
      </div>
    </div>
  );
}

function Key({ k }: { k: string }) { return <kbd className="ml-1 rounded bg-fg/10 px-1 font-sans text-[10px] leading-4 text-muted max-sm:hidden">{k}</kbd>; }
