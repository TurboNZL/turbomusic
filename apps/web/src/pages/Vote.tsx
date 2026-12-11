import { dbg } from '../lib/feedback/debugRec.ts';
import { haptic } from '../lib/haptics.ts';
import { ThemedSelect } from '../components/ThemedSelect.tsx';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { newId } from '@turbomusic/core';
import { addPendingThumb, clearPendingThumb } from '../lib/pendingThumbs.ts';
import { flushRefresh, scheduleRefresh } from '../lib/deferredRefresh.ts';
import { createPortal } from 'react-dom';
import { Play, Equal, SkipForward, Undo2, Volume2, ChevronsUp } from 'lucide-react';
import { STRONG_WEIGHT } from '@turbomusic/core';
import type { VoteData } from '@turbomusic/core';
import { useLibraryLive, type Track } from '../lib/derive.ts';
import { buildListens } from '../lib/listens.ts';
import { heardTrackIds, onlyHeard } from '../lib/heard.ts';
import { useEditor } from '../lib/editor.ts';
import { LINE_MIN_RANKED, pairLacksAudio, pickLinePair, pickPair, rankPool, tierPool, type Tier, type TierChoice } from '../lib/pairing.ts';
import { useStore } from '../lib/store.ts';
import { EloQuestions } from '../components/EloQuestions.tsx';
import { usePreviews } from '../lib/usePreviews.ts';
import { fadeOut, loadPreview, middle, release, SNIPPET_MS, type Preview } from '../lib/preview.ts';
import { usePlayer } from '../lib/player.ts';
import { Cover } from '../components/Cover.tsx';
import { Rating } from '../components/Rating.tsx';
import { cn } from '../lib/cn.ts';
import { cssMs } from '../lib/presence.ts';
import { useSearchParams } from 'react-router-dom';
import { RankCard } from '../components/RankCard.tsx';
import { useCompact, useFitHeight } from '../lib/useFitHeight.ts';
import { PlaceRank } from '../components/PlaceRank.tsx';
import { TenCheck } from '../components/TenCheck.tsx';
import { MODES, ModeButton, ModePicker, type Mode } from '../components/RankModes.tsx';
import { TierSlider } from '../components/TierSlider.tsx';
import { useMenu } from '../components/Menu.tsx';
import { useTrackMenuItems } from '../components/TrackMenu.tsx';

/** how long the chosen card plays its "picked" animation before the next pair appears (0 where the UI style has no motion) */
const pickDelay = () => cssMs('--vote-ms', 440);

let keptPair: [string, string] | null = null;

function DuelRank({ slot }: { slot: HTMLElement | null }) {
  const lib = useLibraryLive();
  const edit = useEditor((s) => s.open);
  const menu = useMenu();
  const trackItems = useTrackMenuItems();
  const put = useStore((s) => s.put);
  const removeRow = useStore((s) => s.remove);
  /** the next pick counts as "much better" (weight in the preference fit); switches itself off after one vote */
  const [strong, setStrong] = useState(false);
  /** the last vote of this visit, so a slip can be taken back (the pair comes back too) */
  const [last, setLast] = useState<{ id: string; pair: [string, string] } | null>(null);
  // the pair survives leaving the tab and coming back (kept in `keptPair`), so a visit does not hand out a new one
  const [pair, setPair] = useState<[string, string] | null>(() => (keptPair && lib.trackById.has(keptPair[0]) && lib.trackById.has(keptPair[1]) ? keptPair : null));
  useEffect(() => { keptPair = pair; }, [pair]);
  // ranking is about listening, so tracks with audio come first by default
  const onlyPlayable = useStore((st) => st.settings.rankWithAudio);
  const thumb = useStore((st) => st.settings.rankThumb);
  /** the tracks of the pair on screen whose preview is buffered and can start at once */
  const [ready, setReady] = useState<ReadonlySet<string>>(new Set());
  const [playing, setPlaying] = useState<string | null>(null);
  const [flash, setFlash] = useState<string | null>(null);
  /** the card that was just chosen (or both, for equal) while its animation plays */
  const [picked, setPicked] = useState<string | 'equal' | null>(null);
  const lastArrow = useRef<{ key: string; pair: string } | null>(null);
  /** a tap that landed while the last vote's animation was still playing: it previews that side of the NEXT pair as soon as it appears */
  const pendingTap = useRef<number | null>(null);
  /** ends the pick animation at once (a tap on a card while it plays moves on to the next pair and previews that side) */
  const finishPick = useRef<(() => void) | null>(null);
  /** both tracks of the pair are loaded as soon as the pair appears, so a preview starts at once */
  const previews = useRef(new Map<string, Promise<Preview | null>>());
  const loadSeq = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const fit = useFitHeight();
  const compact = useCompact(fit.height);
  // which class of track both sides come from ("top 10% against top 10%"); kept for next time
  const [tier, setTierState] = useState<TierChoice>(() => { try { return { tier: 'any' as Tier, min: 7, max: 10, ...JSON.parse(localStorage.getItem('turbomusic.rankTier') ?? '{}') }; } catch { return { tier: 'any', min: 7, max: 10 }; } });
  // changing the band does not throw the pair on screen away: it applies from the next pair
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
  const lineRef = useRef(lineReady); lineRef.current = lineReady;
  const pickNext = useCallback((from?: [string, string]) => (lineRef.current ? pickLinePair(poolRef.current, Math.random, from) : null) ?? pickPair(poolRef.current, Math.random, from), []);

  const volume = usePlayer((s) => s.volume);
  const playerPlaying = usePlayer((s) => s.playing);

  const stop = useCallback(() => {
    clearTimeout(timer.current);
    loadSeq.current++; // a preview still resolving its source must not start after this
    previews.current.forEach((p) => void p.then((v) => { if (v) void fadeOut(v.el); }));
    setPlaying(null);
  }, []);
  // The pair AFTER the one on screen is chosen and its tracks are loaded while you listen, so a vote swaps in a pair whose previews are ready
  const pairRef = useRef(pair); pairRef.current = pair;
  const poolRef = useRef(pool); poolRef.current = pool;
  const ahead = useRef<{ pair: [string, string]; loads: Map<string, Promise<Preview | null>> } | null>(null);
  /** the loads of the pair that was just swapped in: the pair on screen takes them over instead of loading again */
  const adopted = useRef<Map<string, Promise<Preview | null>> | null>(null);
  const dropAhead = useCallback(() => { const a = ahead.current; ahead.current = null; a?.loads.forEach((p) => void p.then(release)); }, []);
  const aheadFor = useCallback((current: [string, string]) => {
    dropAhead();
    const p = pickNext(current);
    if (!p) return;
    const loads = new Map<string, Promise<Preview | null>>();
    for (const t of p) if (t.file) loads.set(t.id, loadPreview(t.file, usePlayer.getState().volume));
    ahead.current = { pair: [p[0].id, p[1].id], loads };
  }, [dropAhead, pickNext]);
  /** the pair to show next: the one prepared in advance while it still fits the pool, else a fresh one */
  const choose = useCallback((from: [string, string] | null): [string, string] | null => {
    const a = ahead.current;
    if (a && (!from || !a.pair.every((id) => from.includes(id))) && a.pair.every((id) => poolRef.current.some((t) => t.id === id))) { ahead.current = null; adopted.current = a.loads; return a.pair; }
    dropAhead();
    const p = pickNext(from ?? undefined);
    return p ? [p[0].id, p[1].id] : null;
  }, [dropAhead, pickNext]);
  const next = useCallback(() => { stop(); setPair(choose(pairRef.current)); }, [choose, stop]);
  useEffect(() => { if (!pair) next(); }, [pair, next]);
  useEffect(() => { dropAhead(); }, [pool, lineReady, dropAhead]); // a new band or "with audio" switch: what was prepared may not fit
  useEffect(() => () => { stop(); dropAhead(); flushRefresh(); }, [stop, dropAhead]); // leaving the page: let go of the loads and announce the votes that were saved quietly
  // a preview must not keep playing once the app is left (the phone's home button, another app, a locked screen)
  useEffect(() => { const f = () => { if (document.hidden) stop(); }; document.addEventListener('visibilitychange', f); window.addEventListener('pagehide', stop); return () => { document.removeEventListener('visibilitychange', f); window.removeEventListener('pagehide', stop); }; }, [stop]);
  // the previews follow the player's volume slider, also while one is playing
  useEffect(() => { previews.current.forEach((p) => void p.then((v) => { if (v) v.el.volume = volume; })); }, [volume]);
  // starting the main player (play button, a track in a list) ends a preview, so the two never overlap
  useEffect(() => { if (playerPlaying) stop(); }, [playerPlaying, stop]);

  const [a, b] = pair ? [lib.trackById.get(pair[0]), lib.trackById.get(pair[1])] : [];

  // load both tracks of the new pair now (and let go of the last pair's)
  const pairKey = pair?.join('|') ?? '';
  // a layout effect: the loads are registered before the first paint of the pair, so a tap that lands at once finds them
  useLayoutEffect(() => {
    const map = previews.current;
    const taken = adopted.current; adopted.current = null;
    setReady(new Set());
    if (!pair) { taken?.forEach((p) => void p.then(release)); return; }
    let live = true;
    for (const id of pair) {
      const t = lib.trackById.get(id);
      if (!t?.file) continue;
      const p = taken?.get(id) ?? loadPreview(t.file, usePlayer.getState().volume);
      map.set(id, p);
      void p.then((v) => { if (v && live) setReady((r) => new Set(r).add(id)); });
    }
    taken?.forEach((p, id) => { if (!pair.includes(id)) void p.then(release); });
    const prepare = setTimeout(() => { if (live) aheadFor(pair); }, 900); // once these two are on their way, the next two start loading
    if (pendingTap.current != null) { const t = lib.trackById.get(pair[pendingTap.current]); pendingTap.current = null; setFlash(null); if (t) setTimeout(() => previewRef.current(t), 0); }
    return () => { live = false; clearTimeout(prepare); map.forEach((p) => void p.then(release)); map.clear(); };
  }, [pairKey]); // eslint-disable-line react-hooks/exhaustive-deps

  const vote = useCallback((winnerId: string | null, isEqual = false) => {
    if (!pair || picked) return;
    const data: VoteData = { trackAId: pair[0], trackBId: pair[1], winnerId, isEqual, timestamp: Date.now(), ...(strong && !isEqual ? { weight: STRONG_WEIGHT } : {}) };
    // saved now but quietly: rebuilding every rating on each vote froze the swipe, the next tap and the animation. The comparison counts on the cards
    // move at once (pending), and the ratings catch up when you pause (see deferredRefresh).
    const voteId = put('votes', data, newId(), { quiet: true });
    for (const id of pair) addPendingThumb(id);
    scheduleRefresh(2200, () => { for (const id of pair) clearPendingThumb(id); }, 12_000);
    setLast({ id: voteId, pair });
    haptic('confirm');
    setFlash(isEqual ? 'Marked equal' : `${strong ? 'Much better: ' : 'Voted for '}${lib.trackById.get(winnerId!)?.title}`);
    setStrong(false);
    setTimeout(() => setFlash(null), 1500);
    lastArrow.current = null;
    const wait = pickDelay();
    if (!wait) { setPair(choose(pair)); return; }
    stop();
    dbg('rank:vote', { winnerId, isEqual, wait });
    setPicked(isEqual ? 'equal' : winnerId);
    const timer = setTimeout(() => { finishPick.current = null; setPicked(null); setPair(choose(pair)); }, wait);
    finishPick.current = () => { clearTimeout(timer); finishPick.current = null; setPicked(null); setPair(choose(pair)); };
  }, [pair, picked, put, lib, stop, strong, choose]);
  const undo = () => {
    if (!last || picked) return;
    removeRow('votes', last.id, { quiet: true });
    for (const id of last.pair) clearPendingThumb(id);
    scheduleRefresh(2200);
    stop(); setPair(last.pair); setLast(null);
    setFlash('Vote taken back'); setTimeout(() => setFlash(null), 1500);
  };

  /** Starts a preview (never stops one: the key that previews is also the first half of "pick") */
  const previewRef = useRef<(t: Track) => void>(() => undefined);

  // ← / → once previews that side, the same arrow again picks it; the other arrow starts over. ↑ skips, ↓ is equal.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement).tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || !pair || e.repeat || e.metaKey || e.ctrlKey || e.altKey) return;
      // a card that was clicked keeps keyboard focus, and the first arrow key then draws a focus ring around it: the cards are driven by the keys here, not by focus
      const held = document.activeElement; if (held instanceof HTMLElement && held.closest('.vote-card')) held.blur();
      if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        e.preventDefault();
        const id = pair[e.key === 'ArrowLeft' ? 0 : 1];
        const key = pair.join('|');
        if (lastArrow.current?.key === e.key && lastArrow.current.pair === key) vote(id);
        else {
          lastArrow.current = { key: e.key, pair: key };
          const t = lib.trackById.get(id);
          if (t) previewRef.current(t);
        }
      } else if (e.key.toLowerCase() === 'm') { setStrong((x) => !x); }
      else if (e.key.toLowerCase() === 'z' && last) { undo(); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); vote(null, true); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); if (!picked) next(); }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [pair, picked, vote, next, lib, last]); // eslint-disable-line react-hooks/exhaustive-deps

  /** Play 15 s from the middle of the track, as the original cleanup page did. The music player is paused meanwhile. */
  function snippet(t: Track, onlyStart = false) {
    if (playing === t.id) return onlyStart ? undefined : stop();
    if (!t.file) return;
    // a card whose load was not registered yet (the pair just swapped in) loads now instead of ignoring the tap
    let loading = previews.current.get(t.id);
    if (!loading) { loading = loadPreview(t.file, usePlayer.getState().volume); previews.current.set(t.id, loading); }
    stop();
    usePlayer.getState().pause();
    setPlaying(t.id);
    if (!ready.has(t.id)) setFlash(`Loading a preview of ${t.title}…`); // the tap is registered: the sound starts as soon as the middle of the song has arrived
    const seq = ++loadSeq.current;
    void loading.then((p) => {
      if (seq !== loadSeq.current) return;
      if (!p) { setPlaying(null); previews.current.delete(t.id); setFlash(`Couldn't load a preview of ${t.title}`); setTimeout(() => setFlash(null), 3000); return; }
      p.el.volume = usePlayer.getState().volume;
      p.el.currentTime = middle(p.el);
      setFlash((f) => (f?.startsWith('Loading a preview') ? null : f));
      // a refused play (autoplay rules, an element another load took over) says so and tries once more with a fresh load, instead of leaving a selected card that is silent
      p.el.play().catch((err: unknown) => {
        if (seq !== loadSeq.current) return;
        setPlaying(null); previews.current.delete(t.id);
        setFlash(`Preview refused: ${(err as Error)?.name ?? 'error'}. Tap again.`); setTimeout(() => setFlash(null), 3000);
      });
      timer.current = setTimeout(stop, SNIPPET_MS);
      // a track that ends before the 15 s are up (a short song, a slice) must deselect its card too
      p.el.addEventListener('ended', () => { if (seq === loadSeq.current) stop(); }, { once: true });
    });
  }

  previewRef.current = (t) => snippet(t, true);

  if (lib.tracks.length < 2) return <div className="text-muted">Add at least two tracks to start ranking.</div>;

  return (
    <div ref={fit.ref} className="mx-auto flex w-full max-w-6xl flex-col" style={{ height: fit.height ?? 'calc(100dvh - 16rem)' }}>
      {/* the controls sit in the page's top row, next to the mode button (see VotePage), so they cost no extra height */}
      {slot && createPortal(<>
        <TierSlider className="order-4 basis-full sm:order-2 sm:basis-auto" choice={tier} onChange={setTier} info={tier.tier === 'line' ? (lineReady || compact ? undefined : `rank ${LINE_MIN_RANKED} songs first`) : tier.tier !== 'any' && !compact ? (tooFew ? 'too few, using all' : `${tiered.length} songs`) : undefined} />
        {noHistory && !compact && <span className="order-5 basis-full text-xs text-warn">Fewer than two tracks have been played yet, so every track is used.</span>}
      </>, slot)}
      {/* each card fills its share of the height that is left (on a phone they stack and share it), and lays itself out inside that space */}
      <div className="rk-stage" data-thumb={thumb === 'off' ? undefined : thumb}>
      <div className={cn('rk-pair', compact && 'rk-pair-tight')}
        // a card that was swiped away leaves its slot empty until the next pair arrives: a tap there is a tap on that slot (next pair, preview it)
        onPointerUp={(e) => {
          if (!picked || (e.target as Element).closest('.vote-card')) return;
          const r = e.currentTarget.getBoundingClientRect();
          const side = r.width >= 640 ? (e.clientX - r.left) / r.width : (e.clientY - r.top) / r.height;
          pendingTap.current = side < 0.5 ? 0 : 1; dbg('rank:emptySlotTap', { slot: pendingTap.current }); finishPick.current?.();
        }}>
        {[a, b].map((t, i) => t && (
          // the cover is the biggest thing on the card; the text and the button stay small. Swipe it either way to pick it.
          <RankCard key={t.id} t={t} compact={compact} playing={playing === t.id} onPreview={() => { dbg('rank:preview', { id: t.id, picked }); if (!picked) snippet(t); }} onBusyTap={() => { dbg('rank:busyTap', { i }); pendingTap.current = i; finishPick.current?.(); }}
            fx={picked === t.id ? 'win' : picked === 'equal' ? 'equal' : picked ? 'lose' : null}
            swipe={{ dirs: 'both', right: 'Pick', onSwipe: () => vote(t.id) }}
            badge={<Rating track={t} size="sm" />}
            onStats={() => edit({ kind: 'track-details', id: t.id })}
            onMenu={menu.onContextMenu(trackItems(t, () => usePlayer.getState().play(t.id, [t.id], { type: 'search', id: 'Rank' })), t.title)}
            action={<button className="btn btn-accent shrink-0 !px-2.5 !py-1 text-xs" onClick={(e) => { e.stopPropagation(); vote(t.id); }}>{i === 0 ? '← ' : ''}This one{i === 1 ? ' →' : ''}</button>} />
        ))}
      </div>
      </div>
      {menu.element}
      <div className={cn('flex shrink-0 flex-col items-center gap-1', thumb === 'right' && 'max-sm:items-end', thumb === 'left' && 'max-sm:items-start', compact ? 'mt-1' : 'mt-2 sm:mt-3')}>
        <div className={cn('flex flex-wrap justify-center gap-1.5', thumb === 'right' && 'max-sm:justify-end', thumb === 'left' && 'max-sm:justify-start')}>
          <button className="btn shrink-0 whitespace-nowrap !px-2.5 !py-1 text-xs" onClick={() => vote(null, true)} title="Both are as good as each other. This is saved as a draw and moves both ratings towards each other."><Equal size={14} />Equal<Key k="↓" /></button>
          <button className={cn('btn shrink-0 whitespace-nowrap !px-2.5 !py-1 text-xs', strong && 'btn-accent')} aria-pressed={strong} onClick={() => setStrong((x) => !x)} title="Your next pick counts for more: use it when the difference is obvious to you (M)"><ChevronsUp size={14} />Much better<Key k="M" /></button>
          <button className="btn shrink-0 whitespace-nowrap !px-2.5 !py-1 text-xs" onClick={() => !picked && next()} title="Not sure, or you don't want to rank this pair. Nothing is saved; you just get a new pair."><SkipForward size={14} />Skip<Key k="↑" /></button>
          {last && <button className="btn shrink-0 whitespace-nowrap !px-2.5 !py-1 text-xs" onClick={undo} title="Take back your last vote and see that pair again (Z)"><Undo2 size={14} />Undo<Key k="Z" /></button>}
        </div>
        {/* one fixed line, whatever it says: a long title must never change the height under the cards, or they move when the next pair loads */}
        <div className={cn('h-4 w-full truncate text-center text-[11px] leading-4 text-good', compact && 'sr-only')} aria-live="polite">{flash ?? null}</div>
      </div>
    </div>
  );
}

/** the keyboard key of a button, as a small cap (hidden on touch screens, which have no keyboard) */
function Key({ k }: { k: string }) { return <kbd className="ml-1 rounded bg-fg/10 px-1 font-sans text-[10px] leading-4 text-muted max-sm:hidden">{k}</kbd>; }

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
        {mode === 'duel' ? <div ref={setSlot} className="contents" /> : null}
      </div>
      {mode === 'duel' ? <DuelRank slot={slot} /> : mode === 'place' ? <PlaceRank key={place ?? 'pick'} initialId={place} /> : mode === 'albums' ? <AlbumRank /> : mode === 'tens' ? <TenCheck /> : <div className="mx-auto w-full max-w-6xl"><EloQuestions key={mode} kind={mode} embedded /></div>}
    </div>
  );
}

/** Albums head to head. Votes are stored like track votes with `album: true`; the library ranks the albums with them and a ranked album lifts the starting Elo of its tracks. */
function AlbumRank() {
  const lib = useLibraryLive();
  const put = useStore((s) => s.put);
  const pool = useMemo(() => lib.albums.filter((a) => a.trackIds.length >= 3).map((a) => ({ id: a.id, elo: lib.albumRank.get(a.id)?.elo ?? 1000, comparisons: lib.albumRank.get(a.id)?.comparisons ?? 0, rating: a.rating ?? 0 })), [lib]);
  const [pair, setPair] = useState<[string, string] | null>(() => { const p = pickPair(pool, Math.random); return p ? [p[0].id, p[1].id] : null; });
  const next = (prev?: [string, string] | null) => { const p = pickPair(pool, Math.random, prev ?? undefined); setPair(p ? [p[0].id, p[1].id] : null); };
  // a few of each album's best songs are buffered, and "Hear a song" steps through them (15 s each), so the albums can be told apart by ear
  const choices = useMemo(() => (pair ?? []).map((id) => (lib.albumById.get(id)?.trackIds ?? []).map((t) => lib.trackById.get(t)).filter((t): t is Track => !!t?.file).sort((x, y) => y.effectiveRating - x.effectiveRating).slice(0, 4)), [pair, lib]);
  const previews = usePreviews(useMemo(() => choices.flat(), [choices]));
  const [heard, setHeard] = useState<(Track | undefined)[]>([]);
  const turn = useRef<Record<number, number>>({});
  useEffect(() => { setHeard([]); turn.current = {}; }, [pair]);
  const hear = (i: number) => {
    const list = choices[i] ?? [];
    if (!list.length) return;
    const cur = heard[i];
    if (cur && previews.playing === cur.id) { previews.stop(); return; }
    const t = list[(turn.current[i] ?? 0) % list.length];
    turn.current[i] = (turn.current[i] ?? 0) + 1;
    setHeard((h) => { const n = [...h]; n[i] = t; return n; });
    previews.toggle(t);
  };
  const fit = useFitHeight();
  if (!pair) return <p className="text-sm text-muted">You need at least two albums with three or more tracks to rank albums.</p>;
  const albums = pair.map((id) => lib.albumById.get(id)).filter((a): a is NonNullable<typeof a> => !!a);
  if (albums.length < 2) { queueMicrotask(() => next()); return null; }
  const answer = (winner: string | null) => { previews.stop(); put('votes', { trackAId: pair[0], trackBId: pair[1], winnerId: winner, isEqual: winner === null, album: true, timestamp: Date.now() }); haptic('confirm'); next(pair); };
  return (
    // the same cards as head to head, filling the screen: tap to hear a song from the album, swipe any way to pick it (nothing here scrolls)
    <div ref={fit.ref} className="mx-auto flex w-full max-w-6xl flex-col" style={{ height: fit.height ?? 'calc(100dvh - 16rem)' }}>
      <div className="mb-2 shrink-0 text-sm text-muted">Which album is better? <span className="max-sm:hidden">A high album gives its tracks a slightly higher starting rating.</span></div>
      <div className="rk-stage"><div className="rk-pair">
        {albums.map((a, i) => (
          <RankCard key={a.id} t={{ cover: a.cover, title: a.title, albumTitle: a.title, file: choices[i].length ? 'x' : null }}
            sub={`${a.artistName} · ${a.trackIds.length} tracks${a.rating != null ? ` · avg ${a.rating.toFixed(1)}` : ''}`}
            playing={!!previews.playing && heard[i]?.id === previews.playing} onPreview={() => hear(i)}
            swipe={{ dirs: 'both', right: 'Pick', onSwipe: () => answer(a.id) }}
            action={<button className="btn btn-accent shrink-0 !px-2.5 !py-1 text-xs" onClick={(e) => { e.stopPropagation(); answer(a.id); }}>This one</button>} />
        ))}
      </div></div>
      <div className="mt-2 flex shrink-0 flex-col items-center gap-1">
        <div className="flex gap-1.5"><button className="btn !px-2.5 !py-1 text-xs" onClick={() => answer(null)}><Equal size={14} />Equal</button><button className="btn !px-2.5 !py-1 text-xs" onClick={() => next(pair)}><SkipForward size={14} />Skip</button></div>
        <div className="text-[11px] text-muted">Tap a card to hear a song from it. Swipe it to pick it.</div>
      </div>
    </div>
  );
}
