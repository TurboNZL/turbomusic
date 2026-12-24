import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { newId, type VoteData } from '@turbomusic/core';
import { useLibraryLive, type Track } from '../lib/derive.ts';
import { addPendingThumb, clearPendingThumb } from '../lib/pendingThumbs.ts';
import { flushRefresh, scheduleRefresh } from '../lib/deferredRefresh.ts';
import { buildListens } from '../lib/listens.ts';
import { heardTrackIds, onlyHeard } from '../lib/heard.ts';
import { LINE_MIN_RANKED, pickLinePair, pickPair, rankPool, tierPool, type Tier, type TierChoice } from '../lib/pairing.ts';
import { useStore } from '../lib/store.ts';
import { PlaceRank } from '../components/PlaceRank.tsx';
import { QuestionRank } from '../components/QuestionRank.tsx';
import { RankBoard, RankTop } from '../components/RankBoard.tsx';
import { TenCheck } from '../components/TenCheck.tsx';
import { MODES, ModeButton, ModePicker, type Mode } from '../components/RankModes.tsx';
import { TierSlider } from '../components/TierSlider.tsx';

type Pair = [string, string];
/** the pair survives leaving the page and coming back, so a visit does not hand out a new one */
let keptPair: Pair | null = null;

/** Head to head: two songs, the one you pick beats the other. Which songs come up is all this decides; the rest is RankBoard. */
function DuelRank({ slot }: { slot: HTMLElement | null }) {
  const lib = useLibraryLive();
  const put = useStore((s) => s.put);
  const removeRow = useStore((s) => s.remove);
  // ranking is about listening, so tracks with audio come first by default
  const onlyPlayable = useStore((st) => st.settings.rankWithAudio);
  // which class of track both sides come from ("top 10% against top 10%"); kept for next time. It applies from the next pair: the one on screen stays
  const [tier, setTierState] = useState<TierChoice>(() => { try { return { tier: 'any' as Tier, min: 7, max: 10, ...JSON.parse(localStorage.getItem('turbomusic.rankTier') ?? '{}') }; } catch { return { tier: 'any', min: 7, max: 10 }; } });
  const setTier = (t: TierChoice) => { setTierState(t); try { localStorage.setItem('turbomusic.rankTier', JSON.stringify(t)); } catch { /* ignore */ } };
  // only tracks that were played at least once are ranked: ranking is about songs you know (the "Try something new" list on the home page is for the rest)
  const heard = useMemo(() => heardTrackIds(buildListens(lib)), [lib]);
  const { pool: knownPool, fellBack: noHistory } = useMemo(() => onlyHeard(lib.tracks.filter((t) => !t.versionOf), heard), [lib, heard]); // another recording of a song shares the main one's votes: it is not asked about twice
  const { pool: audioPool } = useMemo(() => rankPool(knownPool, onlyPlayable), [knownPool, onlyPlayable]);
  const tiered = useMemo(() => tierPool(audioPool, tier), [audioPool, tier]);
  const tooFew = tiered.length < 2;
  const pool = tooFew ? audioPool : tiered; // a band with fewer than two tracks cannot make a pair: use everything and say so
  // "against your top 10%" needs a line to measure against: until enough songs are ranked, the pairs are ordinary ones and the dial says so
  const lineReady = useMemo(() => tier.tier === 'line' && pool.filter((t) => t.comparisons > 0).length >= LINE_MIN_RANKED, [tier.tier, pool]);
  const poolRef = useRef(pool); poolRef.current = pool;
  const draw = useCallback((from?: Pair | null): Pair | null => {
    const p = (lineReady ? pickLinePair(poolRef.current, Math.random, from ?? undefined) : null) ?? pickPair(poolRef.current, Math.random, from ?? undefined);
    return p ? [p[0].id, p[1].id] : null;
  }, [lineReady]);
  const known = (p: Pair | null) => !!p && p.every((id) => lib.trackById.has(id));
  const [pair, setPair] = useState<Pair | null>(() => (known(keptPair) ? keptPair : null));
  /** the pair after this one, chosen early so that its previews are loaded when it comes up */
  const [ahead, setAhead] = useState<Pair | null>(null);
  const ready = pool.length >= 2;
  useEffect(() => { if (!known(pair) && ready) setPair(draw()); }, [pair, ready, draw]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { keptPair = pair; if (pair) setAhead(draw(pair)); }, [pair, draw]); // eslint-disable-line react-hooks/exhaustive-deps
  const bandKey = `${tier.tier}|${tier.min}|${tier.max}|${onlyPlayable}`;
  useEffect(() => { if (pair) setAhead(draw(pair)); }, [bandKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const next = () => setPair(ahead && known(ahead) && !(pair && ahead.every((id) => pair.includes(id))) ? ahead : draw(pair));
  useEffect(() => () => flushRefresh(), []); // leaving the page announces the votes that were saved quietly

  /** the last vote of this visit, so a slip can be taken back (the pair comes back too) */
  const last = useRef<{ id: string; pair: Pair } | null>(null);
  const vote = (winnerId: string | null) => {
    if (!pair) return;
    const isEqual = winnerId === null;
    const data: VoteData = { trackAId: pair[0], trackBId: pair[1], winnerId, isEqual, timestamp: Date.now() };
    // saved now but quietly: rebuilding every rating on each vote froze the swipe, the next tap and the animation. The comparison counts on the cards
    // move at once (pending), and the ratings catch up when you pause (see deferredRefresh).
    last.current = { id: put('votes', data, newId(), { quiet: true }), pair };
    for (const id of pair) addPendingThumb(id);
    scheduleRefresh(2200, () => { for (const id of pair) clearPendingThumb(id); }, 12_000);
    return isEqual ? 'Marked equal' : `Voted for ${lib.trackById.get(winnerId)?.title}`;
  };
  const undo = () => {
    const l = last.current; if (!l) return false;
    last.current = null;
    removeRow('votes', l.id, { quiet: true });
    for (const id of l.pair) clearPendingThumb(id);
    scheduleRefresh(2200);
    setPair(l.pair);
    return true;
  };
  const T = (p: Pair | null) => (p ?? []).map((id) => lib.trackById.get(id)).filter((t): t is Track => !!t);

  if (lib.tracks.length < 2) return <div className="text-muted">Add at least two tracks to start ranking.</div>;
  return <>
    <RankTop slot={slot}>
      <TierSlider className="order-4 basis-full sm:order-2 sm:basis-auto" choice={tier} onChange={setTier} info={tier.tier === 'line' ? (lineReady ? undefined : `rank ${LINE_MIN_RANKED} songs first`) : tier.tier !== 'any' ? (tooFew ? 'too few, using all' : `${tiered.length} songs`) : undefined} />
      {noHistory && <span className="order-5 basis-full text-xs text-warn">Fewer than two tracks have been played yet, so every track is used.</span>}
    </RankTop>
    <RankBoard items={T(pair).map((t) => ({ id: t.id, track: t }))} ahead={T(ahead)} onAnswer={(id) => vote(id)} onEqual={() => vote(null)} onNext={next} onSkip={next} onUndo={undo} />
  </>;
}

const MODE_KEY = 'turbomusic.rankMode';
const storedMode = (): Mode | null => {
  try {
    const m = localStorage.getItem(MODE_KEY);
    // "Against your top 10%" used to be a mode of its own: it is now a setting of Head to head's Compare dial
    if (m === 'benchmark') { localStorage.setItem(MODE_KEY, 'duel'); localStorage.setItem('turbomusic.rankTier', JSON.stringify({ tier: 'line', min: 7, max: 10 })); return 'duel'; }
    return MODES.some((x) => x.id === m) ? (m as Mode) : null;
  } catch { return null; }
};

/** The Rank page: choose how to rank on the mode screen (remembered, and the page opens straight into it next time), then answer. */
export function VotePage() {
  const [params, setParams] = useSearchParams();
  const place = params.get('place') ?? undefined; // "Rank it against others" in a track's menu
  const [mode, setModeState] = useState<Mode | null>(() => (place ? 'place' : storedMode()));
  const [picking, setPicking] = useState(() => !place && !storedMode()); // the first visit starts on the mode screen
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const setMode = (m: Mode) => { setModeState(m); setPicking(false); if (params.has('place')) setParams({}, { replace: true }); try { localStorage.setItem(MODE_KEY, m); } catch { /* private mode */ } };
  useEffect(() => { const r = document.documentElement; if (picking || !mode) delete r.dataset.rankPlay; else r.dataset.rankPlay = '1'; return () => { delete r.dataset.rankPlay; }; }, [picking, mode]);
  if (picking || !mode) return <div className="min-h-0 flex-1"><ModePicker current={mode} onPick={setMode} onClose={mode ? () => setPicking(false) : undefined} /></div>;
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="mx-auto mb-2 flex w-full max-w-6xl shrink-0 flex-wrap items-center gap-x-4 gap-y-1.5 text-sm">
        <ModeButton mode={mode} onClick={() => setPicking(true)} />
        <div ref={setSlot} className="contents" />
      </div>
      {mode === 'duel' ? <DuelRank slot={slot} /> : mode === 'place' ? <PlaceRank key={place ?? 'pick'} initialId={place} slot={slot} /> : mode === 'albums' ? <AlbumRank /> : mode === 'tens' ? <TenCheck /> : <QuestionRank key={mode} kind={mode} />}
    </div>
  );
}

/** Albums head to head. Votes are stored like track votes with `album: true`; the library ranks the albums with them and a ranked album lifts the starting Elo of its tracks. */
function AlbumRank() {
  const lib = useLibraryLive();
  const put = useStore((s) => s.put);
  const removeRow = useStore((s) => s.remove);
  const pool = useMemo(() => lib.albums.filter((a) => a.trackIds.length >= 3).map((a) => ({ id: a.id, elo: lib.albumRank.get(a.id)?.elo ?? 1000, comparisons: lib.albumRank.get(a.id)?.comparisons ?? 0, rating: a.rating ?? 0 })), [lib]);
  const draw = (from?: Pair | null): Pair | null => { const p = pickPair(pool, Math.random, from ?? undefined); return p ? [p[0].id, p[1].id] : null; };
  const [pair, setPair] = useState<Pair | null>(null);
  const [ahead, setAhead] = useState<Pair | null>(null);
  const last = useRef<{ id: string; pair: Pair } | null>(null);
  const ok = !!pair && pair.every((id) => lib.albumById.has(id));
  useEffect(() => { if (!ok && pool.length >= 2) setPair(draw()); }, [ok, pool.length]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (pair) setAhead(draw(pair)); }, [pair]); // eslint-disable-line react-hooks/exhaustive-deps
  // a few of each album's best songs: a tap steps through them (15 s each), so the albums can be told apart by ear
  const best = useCallback((id: string) => (lib.albumById.get(id)?.trackIds ?? []).map((t) => lib.trackById.get(t)).filter((t): t is Track => !!t?.file).sort((x, y) => y.effectiveRating - x.effectiveRating).slice(0, 4), [lib]);
  const items = useMemo(() => (ok ? pair! : []).map((id) => {
    const a = lib.albumById.get(id)!;
    return { id, look: { cover: a.cover, title: a.title }, songs: best(id), sub: `${a.artistName} · ${a.trackIds.length} tracks${a.rating != null ? ` · avg ${a.rating.toFixed(1)}` : ''}` };
  }), [pair, ok, lib, best]);
  if (pool.length < 2) return <p className="text-sm text-muted">You need at least two albums with three or more tracks to rank albums.</p>;
  const next = () => setPair(ahead ?? draw(pair));
  const answer = (winner: string | null) => {
    if (!pair) return;
    last.current = { id: put('votes', { trackAId: pair[0], trackBId: pair[1], winnerId: winner, isEqual: winner === null, album: true, timestamp: Date.now() }), pair };
    return winner === null ? 'Marked equal' : `Voted for ${lib.albumById.get(winner)?.title}`;
  };
  return <RankBoard items={items} ahead={(ahead ?? []).flatMap((id) => best(id).slice(0, 1))} onAnswer={(id) => answer(id)} onEqual={() => answer(null)} onNext={next} onSkip={next}
    onUndo={() => { const l = last.current; if (!l) return false; last.current = null; removeRow('votes', l.id); setPair(l.pair); return true; }} />;
}
