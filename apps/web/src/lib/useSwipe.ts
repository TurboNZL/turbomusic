import { dbg } from './feedback/debugRec.ts';
import { useCallback, useRef } from 'react';
import { haptic } from './haptics.ts';

/** 1 = right or up, -1 = left or down (what a two-way card like Love / Meh maps its answers to) */
export type SwipeDir = -1 | 1;
const dirOf = (dx: number, dy: number): SwipeDir => (Math.abs(dx) >= Math.abs(dy) ? (dx >= 0 ? 1 : -1) : dy < 0 ? 1 : -1);
export interface SwipeOpts {
  /** any direction counts ('both': sideways, up, down, diagonal), or only dragging to the right */
  dirs: 'both' | 'right';
  onCommit: (dir: SwipeDir) => void;
  /** called when a swipe starts to be recognised, so the page can leave a preview alone and not treat the end of the drag as a tap */
  onStart?: () => void;
}

const SPRING = 'transform 420ms cubic-bezier(.34,1.56,.64,1)';

/**
 * Tinder-style swipe for one card: the card follows the finger (a little lift and a tilt around a point below it, so it swings like a
 * card held at the bottom edge), shows how close it is to being chosen through the CSS variables --sw-l and --sw-r (0 to 1, for stamps),
 * and on release either flies off in the direction it was thrown or springs back. All of it is written straight to the element, never
 * through React state, so it stays at the screen's frame rate.
 */
export function useSwipe({ dirs, onCommit, onStart }: SwipeOpts) {
  const st = useRef<{ x: number; y: number; w: number; locked: boolean; moves: { x: number; y: number; t: number }[]; passed: boolean; id: number } | null>(null);
  const swallow = useRef(false);
  const flown = useRef<HTMLElement | null>(null);
  /** brings a card that flew off back at once (the same song can stay on screen in the next pair, and it must be tappable straight away) */
  const restore = useCallback(() => { dbg('swipe:restore'); const el = flown.current; flown.current = null; if (el?.isConnected) { delete el.dataset.flung; el.style.transition = 'none'; el.style.transform = ''; el.style.opacity = ''; el.style.pointerEvents = ''; el.style.zIndex = ''; } }, []);
  const cb = useRef({ onCommit, onStart }); cb.current = { onCommit, onStart };

  // one write per frame (a phone reports touches faster than it draws), and the stamp variables only when they visibly change:
  // each custom-property write restyles the card's whole subtree, which is what made dragging stutter on a phone
  const frame = useRef<{ raf: number; el: HTMLElement; dx: number; dy: number; w: number; r: string; l: string } | null>(null);
  const flush = () => {
    const f = frame.current; if (!f) return;
    f.raf = 0;
    const { el, dx: x, dy: y, w } = f;
    el.style.transform = `translate3d(${x}px, ${y}px, 0) rotate(${(x / w) * 16}deg)`;
    const p = Math.round(Math.min(1, Math.hypot(x, y) / w * 0.32) * 20) / 20;
    const d = dirOf(x, y);
    const r = d > 0 ? String(p) : '0', l = d < 0 ? String(p) : '0';
    if (r !== f.r) { f.r = r; el.style.setProperty('--sw-r', r); }
    if (l !== f.l) { f.l = l; el.style.setProperty('--sw-l', l); }
  };
  const apply = (el: HTMLElement, dx: number, dy: number, w: number) => {
    // the card follows the finger anywhere; it only counts (and only flies off) when let go past the threshold
    let f = frame.current;
    if (!f || f.el !== el) { el.style.transition = 'none'; el.style.willChange = 'transform'; f = frame.current = { raf: 0, el, dx, dy, w, r: '', l: '' }; }
    f.dx = dx; f.dy = dy; f.w = w;
    if (!f.raf) f.raf = requestAnimationFrame(flush);
  };
  const settle = (el: HTMLElement) => { const f = frame.current; if (f && f.el === el) { if (f.raf) cancelAnimationFrame(f.raf); frame.current = null; } el.style.willChange = ''; };
  const reset = (el: HTMLElement) => {
    settle(el);
    el.style.transition = SPRING;
    el.style.transform = 'translate3d(0,0,0) rotate(0deg)';
    el.style.setProperty('--sw-r', '0'); el.style.setProperty('--sw-l', '0');
    const done = () => { el.style.transition = ''; el.style.transform = ''; el.style.zIndex = ''; el.removeEventListener('transitionend', done); };
    el.addEventListener('transitionend', done);
  };

  const onPointerDown = useCallback((e: React.PointerEvent<HTMLElement>) => {
    if (e.button > 0 || (e.target as Element).closest('a, button, input, select, textarea')) return;
    st.current = { x: e.clientX, y: e.clientY, w: e.currentTarget.offsetWidth || 300, locked: false, moves: [{ x: e.clientX, y: e.clientY, t: performance.now() }], passed: false, id: e.pointerId };
  }, []);
  const onPointerMove = useCallback((e: React.PointerEvent<HTMLElement>) => {
    const s = st.current;
    if (!s || s.id !== e.pointerId) return;
    const dx = e.clientX - s.x, dy = e.clientY - s.y;
    if (!s.locked) {
      if (Math.hypot(dx, dy) < 8) return; // not a drag yet (the card's touch-action is none, so the page never scrolls from a card)
      s.locked = true; dbg('swipe:lock', { dx: Math.round(dx), dy: Math.round(dy) }); cb.current.onStart?.();
      e.currentTarget.style.zIndex = '40'; // above its neighbour: a card dragged across the other one must not slide behind it (it looked like it hit a wall)
      e.currentTarget.setPointerCapture(e.pointerId);
    }
    const now = performance.now();
    s.moves.push({ x: e.clientX, y: e.clientY, t: now }); while (s.moves.length > 2 && now - s.moves[0].t > 90) s.moves.shift();
    apply(e.currentTarget, dx, dy, s.w);
    const over = Math.hypot(dx, dy) >= Math.min(110, s.w * 0.3) && (dirs === 'both' || dx > 0);
    if (over !== s.passed) { s.passed = over; if (over) haptic('tick'); } // a tick when it is far enough that letting go picks it
  }, [dirs]); // eslint-disable-line react-hooks/exhaustive-deps
  const end = useCallback((e: React.PointerEvent<HTMLElement>, cancelled: boolean) => {
    const s = st.current;
    if (!s || s.id !== e.pointerId) return;
    st.current = null;
    dbg('swipe:end', { cancelled, locked: s.locked, dx: Math.round(e.clientX - s.x), dy: Math.round(e.clientY - s.y) });
    if (!s.locked) return;
    swallow.current = true; setTimeout(() => { swallow.current = false; }, 0); // the click that ends a drag is not a tap on the card
    const el = e.currentTarget;
    const dx = e.clientX - s.x, dy = e.clientY - s.y;
    const first = s.moves[0], last = s.moves[s.moves.length - 1];
    const dt = Math.max(1, last.t - first.t);
    const vx = (last.x - first.x) / dt, vy = (last.y - first.y) / dt; // px per ms over the last ~90 ms
    const dist = Math.hypot(dx, dy), speed = Math.hypot(vx, vy);
    const far = dist >= Math.min(110, s.w * 0.3), thrown = speed > 0.55 && dist > 36;
    const ok = !cancelled && (far || thrown) && (dirs === 'both' || dx > 0);
    if (!ok) { dbg('swipe:reset', { far, thrown, speed: Math.round(speed * 100) / 100 }); reset(el); return; }
    dbg('swipe:commit', { dist: Math.round(dist), speed: Math.round(speed * 100) / 100 });
    settle(el);
    // fly off the way it was dragged or thrown, whichever way that is
    const ux = thrown ? vx / speed : dx / (dist || 1), uy = thrown ? vy / speed : dy / (dist || 1);
    // keep the speed it was let go at (an easing whose first slope is 1 starts at the average speed), over a modest distance: no speed-up, no big swing
    const reach = Math.max(window.innerWidth * 0.8, s.w * 1.2);
    const remaining = Math.max(120, reach - dist), pace = Math.min(2.2, Math.max(0.9, speed));
    const ms = Math.round(Math.min(460, Math.max(220, remaining / pace)));
    flown.current = el;
    el.dataset.flung = '1'; // a vote animation on the card would override the inline transform and stop it dead
    el.style.transition = `transform ${ms}ms cubic-bezier(.4,.4,.7,1), opacity ${ms}ms cubic-bezier(.4,0,.8,.6)`;
    const tilt = (dx / s.w) * 16 + Math.sign(ux || 1) * 8;
    el.style.transform = `translate3d(${dx + ux * remaining}px, ${dy + uy * remaining}px, 0) rotate(${tilt}deg)`;
    el.style.opacity = '0';
    // the card stays hit-testable (invisible): a tap where it was is a tap on that slot, which the page turns into "next pair, preview this side"
    haptic('confirm');
    // the flown-off card is normally gone by now (the next pair has other elements), but one that stays on screen (the same song in the next pair) must come back
    setTimeout(() => { if (el.isConnected) { delete el.dataset.flung; el.style.transition = 'none'; el.style.transform = ''; el.style.opacity = ''; el.style.pointerEvents = ''; el.style.zIndex = ''; } }, 900);
    cb.current.onCommit(dirOf(dx, dy));
  }, [dirs]);

  return {
    bind: { onPointerDown, onPointerMove, onPointerUp: (e: React.PointerEvent<HTMLElement>) => end(e, false), onPointerCancel: (e: React.PointerEvent<HTMLElement>) => end(e, true) },
    /** true for the click that ends a drag */
    swallowClick: () => swallow.current,
    restore,
  };
}
