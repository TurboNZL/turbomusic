import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { SkipForward, Undo2 } from 'lucide-react';
import { dbg } from '../plugins/debug.ts';
import type { Track } from '../lib/derive.ts';
import { cn } from '../lib/cn.ts';
import { haptic } from '../lib/haptics.ts';
import { cssMs } from '../lib/presence.ts';
import { rankHint, rankKey } from '../lib/rankKeys.ts';
import { useEditor } from '../lib/editor.ts';
import { usePlayer } from '../lib/player.ts';
import { usePreviews } from '../lib/usePreviews.ts';
import { useStore } from '../lib/store.ts';
import { useCompact, useFitHeight } from '../lib/useFitHeight.ts';
import { useMenu } from './Menu.tsx';
import { RankCard, type CardFx } from './RankCard.tsx';
import { Rating } from './Rating.tsx';
import { SingleDeck } from './SingleDeck.tsx';
import { useTrackMenuItems } from './TrackMenu.tsx';

/** One card: a track, or something that looks like one (an album) with the songs that are heard from it. */
export interface BoardItem {
  id: string;
  track?: Track;
  look?: { cover: string | null; title: string };
  sub?: ReactNode;
  badge?: ReactNode;
  /** what a tap plays: the track itself, or (albums) these in turn */
  songs?: Track[];
  accent?: boolean;
}
export interface BoardProps {
  /** the cards of the question on screen */
  items: BoardItem[];
  /** tracks of the question after this one, loaded early so its previews are ready */
  ahead?: Track[];
  /** one-card modes: the next songs, lying behind the card */
  behind?: Track[];
  /** `cut`: the card you choose is the one that loses. A pair of words: one card, right = yes, left = no */
  ask?: 'pick' | 'cut' | { yes: string; no: string };
  /** saves the answer; returns the words for the line under the cards. The next question comes with `onNext`, after the animation */
  onAnswer: (id: string, yes: boolean) => string | void;
  onNext: () => void;
  onSkip: () => void;
  /** two cards, ↓ on a keyboard: a draw */
  onEqual?: () => string | void;
  /** take the last answer back (false = there is none): Z on a keyboard, a button beside Skip on a touch screen */
  onUndo?: () => boolean;
}

/**
 * The one board every Rank mode is made of (owner, 24 Dec: Head to head is the refined one, the others are that with a tweak). It owns
 * everything they share: the cards fill the room that is left and nothing scrolls, one tap or key press listens, a swipe or the same key twice
 * answers, the picked animation, the next question loaded early, and Skip as the only button. A mode says which cards to show and what an answer
 * means, nothing else. Do not build a second one: add what is missing here.
 */
export function RankBoard({ items, ahead = [], behind = [], ask = 'pick', onAnswer, onNext, onSkip, onEqual, onUndo }: BoardProps) {
  const n = items.length;
  const yesNo = typeof ask === 'object' ? ask : undefined;
  const qkey = items.map((x) => x.id).join('|');
  const edit = useEditor((s) => s.open);
  const menu = useMenu();
  const trackItems = useTrackMenuItems();
  const thumb = useStore((s) => s.settings.rankThumb);
  const fit = useFitHeight();
  const compact = useCompact(fit.height);
  const songsOf = (x: BoardItem) => (x.songs ?? (x.track ? [x.track] : [])).filter((t) => t.file);
  const previews = usePreviews(items.flatMap(songsOf), n > 0, ahead);
  /** the answer whose animation is playing */
  const [settle, setSettle] = useState<{ id: string | null; yes: boolean } | null>(null);
  const [flash, setFlash] = useState<string | null>(null);
  const flashTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const say = (m: string | void | null) => { clearTimeout(flashTimer.current); setFlash(m || null); if (m) flashTimer.current = setTimeout(() => setFlash(null), 1800); };
  useEffect(() => () => clearTimeout(flashTimer.current), []);
  /** the key pressed last on this question: the same one again answers */
  const armed = useRef<string | null>(null);
  /** the card that is being listened to (not told from the song: two albums can share one) */
  const [heardOn, setHeardOn] = useState<string | null>(null);
  const on = (x: BoardItem) => !!previews.playing && heardOn === x.id;
  /** which song of an album comes next */
  const turn = useRef<Record<string, number>>({});
  /** a tap that landed while the last answer's animation was playing: it previews that place of the NEXT question as soon as it appears */
  const pending = useRef<number | null>(null);
  const finish = useRef<(() => void) | null>(null);

  const listen = useCallback((i: number, again: 'stop' | 'keep') => {
    const x = items[i]; if (!x) return;
    const songs = songsOf(x); if (!songs.length) return;
    if (on(x)) { if (again === 'stop') previews.stop(); return; }
    const at = turn.current[x.id] ?? 0; turn.current[x.id] = at + 1;
    const t = songs[at % songs.length];
    previews.start(t); setHeardOn(x.id);
    if (x.songs) say(`Playing ${t.title}`);
  }, [qkey, heardOn, previews.playing, previews.start, previews.stop]); // eslint-disable-line react-hooks/exhaustive-deps
  const listenRef = useRef(listen); listenRef.current = listen;
  useLayoutEffect(() => {
    armed.current = null; turn.current = {};
    const p = pending.current; pending.current = null;
    if (p == null) return;
    const t = setTimeout(() => listenRef.current(p, 'keep'), 0);
    return () => clearTimeout(t);
  }, [qkey]);

  /** there is an answer to take back (one step: the last one) */
  const [canUndo, setCanUndo] = useState(false);
  const undo = () => { if (settle) return; if (onUndo?.()) { haptic('tick'); previews.stop(); say('Answer taken back'); } setCanUndo(false); };
  const play = (id: string | null, yes: boolean, words: string | void) => {
    setCanUndo(true);
    haptic('confirm'); armed.current = null; say(words); previews.stop();
    const wait = cssMs('--vote-ms', 440); // 0 where the look has no motion
    dbg('rank:vote', { id, yes, wait });
    if (!wait) { onNext(); return; }
    setSettle({ id, yes });
    const go = () => { clearTimeout(t); finish.current = null; setSettle(null); onNextRef.current(); };
    const t = setTimeout(go, wait); finish.current = go;
  };
  const onNextRef = useRef(onNext); onNextRef.current = onNext;
  const answer = (i: number, yes = true) => { const x = items[i]; if (!settle && x) play(x.id, yes, onAnswer(x.id, yes)); };
  const pairRef = useRef<HTMLDivElement>(null);
  /**
   * A tap while the picked animation plays goes straight to the next question and listens to the card in that PLACE. Told from where it landed, not from
   * what it hit: a card swiped away flies, invisible, over its neighbour, and would take the tap meant for that one.
   */
  const busyTap = (x: number, y: number) => {
    const box = pairRef.current, r = box?.getBoundingClientRect();
    const far = box && r ? [...box.children].map((c) => { const el = c as HTMLElement; return Math.hypot(x - (r.left + el.offsetLeft - box.offsetLeft + el.offsetWidth / 2), y - (r.top + el.offsetTop - box.offsetTop + el.offsetHeight / 2)); }) : [0];
    pending.current = far.indexOf(Math.min(...far)); dbg('rank:busyTap', { place: pending.current }); finish.current?.();
  };
  const skip = () => { if (settle) return; say(null); previews.stop(); onSkip(); };
  // leaving the page while the animation plays: the answer is saved already, only the next question is not needed
  useEffect(() => () => { finish.current = null; }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      if (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || e.repeat || e.metaKey || e.ctrlKey || e.altKey || !n || document.querySelector('.bt-window, .bt-menu')) return;
      const k = rankKey(e.key, n); if (!k) return;
      // a card that was clicked keeps the focus, and the first arrow key would draw a focus ring round it
      const held = document.activeElement; if (held instanceof HTMLElement && held.closest('.vote-card')) held.blur();
      e.preventDefault();
      if (k.do === 'skip') skip();
      else if (k.do === 'undo') undo();
      else if (k.do === 'equal') { if (!settle && onEqual) play(null, true, onEqual()); }
      else if (armed.current === e.key) answer(k.index, k.yes ?? true);
      else { armed.current = e.key; if (!settle) listen(k.index, 'keep'); }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }); // every render: the handler closes over the question on screen

  const fxOf = (x: BoardItem): CardFx => {
    if (!settle) return null;
    if (settle.id === null) return 'equal';
    if (yesNo) return settle.yes ? 'win' : 'down';
    if (ask === 'cut') return x.id === settle.id ? 'down' : 'win';
    return x.id === settle.id ? 'win' : 'lose';
  };
  const card = (x: BoardItem, i: number) => (
    // with several cards the one you swipe is the answer, whichever way it goes; left and right only mean something (no, yes) when there is one card
    <RankCard key={x.id} t={x.track ?? { cover: x.look?.cover ?? null, title: x.look?.title ?? '', albumTitle: x.look?.title ?? '', file: songsOf(x).length ? 'x' : null }}
      sub={x.sub} compact={compact} accent={x.accent} fx={fxOf(x)} badge={x.badge ?? (x.track ? <Rating track={x.track} size="sm" /> : undefined)}
      playing={on(x)} onPreview={() => { dbg('rank:preview', { id: x.id, settle: !!settle }); if (!settle) listen(i, 'stop'); }}
      onBusyTap={({ x: cx, y: cy }) => busyTap(cx, cy)}
      swipe={yesNo ? { dirs: 'both', right: yesNo.yes, left: yesNo.no, onSwipe: (d) => answer(i, d === 1) } : { dirs: 'both', right: ask === 'cut' ? 'Cut' : 'Pick', tone: ask === 'cut' ? 'bad' : 'pick', onSwipe: () => answer(i) }}
      onStats={x.track ? () => edit({ kind: 'track-details', id: x.id }) : undefined}
      onMenu={x.track ? menu.onContextMenu(trackItems(x.track, () => usePlayer.getState().play(x.id, [x.id], { type: 'search', id: 'Rank' })), x.track.title) : undefined} />
  );
  const touch = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;

  return (
    <div ref={fit.ref} className={cn('mx-auto flex w-full flex-col', n > 2 ? 'max-w-[92rem]' : 'max-w-6xl')} style={{ height: fit.height ?? 'calc(100dvh - 16rem)' }}>
      <div className="rk-stage" data-n={n} data-thumb={thumb === 'off' || n !== 2 ? undefined : thumb}>
        {n === 1 ? <SingleDeck fill behind={behind}>{card(items[0], 0)}</SingleDeck>
          : <div ref={pairRef} className={cn('rk-pair', compact && 'rk-pair-tight')}
            // a card that was swiped away leaves its place empty until the next question arrives: a tap there is a tap on that place
            onPointerUp={(e) => {
              if (!settle || (e.target as Element).closest('.vote-card')) return;
              busyTap(e.clientX, e.clientY);
            }}>{items.map(card)}</div>}
      </div>
      {menu.element}
      <div className={cn('flex shrink-0 flex-col items-center gap-1', n === 2 && thumb === 'right' && 'max-sm:items-end', n === 2 && thumb === 'left' && 'max-sm:items-start', compact ? 'mt-1' : 'mt-2 sm:mt-3')}>
        {/* Skip never moves: Undo comes and goes in the room beside it */}
        <div className={cn('grid w-full items-center gap-2', n === 2 && thumb === 'right' ? 'grid-cols-[1fr_auto_1fr] max-sm:grid-cols-[1fr_auto]' : n === 2 && thumb === 'left' ? 'grid-cols-[1fr_auto_1fr] max-sm:grid-cols-[auto_1fr]' : 'grid-cols-[1fr_auto_1fr]')}>
          <span className={cn('flex justify-end', n === 2 && thumb === 'left' && 'max-sm:order-2 max-sm:justify-start')}>{touch && canUndo && !settle && <button type="button" className="btn btn-ghost shrink-0 whitespace-nowrap" onClick={undo} title="Take back your last answer"><Undo2 size={15} />Undo</button>}</span>
          <button type="button" className="btn shrink-0 whitespace-nowrap" onClick={skip} title="Not sure, or you don't want to answer this one. Nothing is saved."><SkipForward size={15} />Skip</button>
        </div>
        {/* one fixed line, whatever it says: a long title must never change the height under the cards, or they move when the next question comes */}
        <div className={cn('h-4 w-full truncate text-center text-[11px] leading-4', flash ? 'text-good' : 'text-muted', compact && 'sr-only')} aria-live="polite">{flash ?? previews.note ?? rankHint(n, touch, yesNo, ask === 'cut')}</div>
      </div>
    </div>
  );
}

/** What a mode puts beside the mode button (the Compare dial, which song is being placed): in the page's top row, so it costs the cards no height. */
export const RankTop = ({ slot, children }: { slot: HTMLElement | null; children: ReactNode }) => (slot ? createPortal(children, slot) : null);
