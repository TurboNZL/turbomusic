import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from 'react';
import { ChevronDown, ListEnd, ListPlus, ListStart, Play, Replace, Shuffle } from 'lucide-react';
import { useMenu, type MenuItem } from './Menu.tsx';
import { shuffleWithRules } from '@turbomusic/core';
import { usePlayer } from '../lib/player.ts';
import { useLibrary } from '../lib/derive.ts';
import { cn } from '../lib/cn.ts';
import { sourceLabel } from '../lib/sourceLabel.ts';

type Seg = 'play' | 'shuffle' | 'more';

const KEY = 'turbomusic.playlistShuffle';
export const readShuffle = () => { try { return localStorage.getItem(KEY) === '1'; } catch { return false; } };
export const writeShuffle = (v: boolean) => { try { localStorage.setItem(KEY, v ? '1' : '0'); } catch { /* private window */ } };
/** The one Shuffle switch (kept per device) shared by every page that plays a list: playlists, artists. */
export function useShuffleSwitch(): [boolean, () => void] {
  const [on, setOn] = useState(() => { try { return localStorage.getItem(KEY) === '1'; } catch { return false; } });
  const toggle = () => setOn((v) => { const n = !v; try { localStorage.setItem(KEY, n ? '1' : '0'); } catch { /* private window */ } return n; });
  return [on, toggle];
}

/** One pill: Play | Shuffle switch | Play next / Play last, for a list of playable track ids. */
export function PlayControls({ ids, source }: { ids: string[]; source: { type: 'playlist' | 'search' | 'album'; id: string | null }}) {
  const lib = useLibrary();
  const label = sourceLabel(lib, source)?.text;
  const play = usePlayer((s) => s.play);
  const enqueue = usePlayer((s) => s.enqueue);
  const [shuffleOn, toggleShuffle] = useShuffleSwitch();
  const menu = useMenu();
  const ordered = () => (shuffleOn ? shuffleWithRules(ids, lib.rules) : ids);
  const sfx = shuffleOn ? ' (shuffled)' : '';
  const items = (): MenuItem[] => [
    // "next" puts each song right after the one before it, so the list keeps its order
    { label: `Play next${sfx}`, icon: <ListStart size={15} />, disabled: !ids.length, run: () => [...ordered()].reverse().forEach((id) => enqueue(id, 'next', label)) },
    { label: `Play last${sfx}`, icon: <ListEnd size={15} />, disabled: !ids.length, run: () => ordered().forEach((id) => enqueue(id, 'last', label)) },
  ];
  // Three real theme buttons side by side (so every look, Liquid Glass included, draws them); only the outer corners stay round.
  // What is happening to the buttons is written on the GROUP (which one is hovered or held, Shuffle on, the menu open), and a look shapes each JOIN from that: the two
  // corners that touch read one value, so they always match and move together. (Per-button CSS with :has() on a sibling's hover only caught up after the pointer left in Chromium.)
  const root = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<Seg | null>(null);
  const [held, setHeld] = useState<Seg | null>(null);
  useEffect(() => {
    if (!held) return;
    const up = () => setHeld(null);
    window.addEventListener('pointerup', up); window.addEventListener('pointercancel', up);
    return () => { window.removeEventListener('pointerup', up); window.removeEventListener('pointercancel', up); };
  }, [held]);
  // the height the page gives the buttons (32 px in a toolbar, 51 px in a header), so a look can make real half-circles of them
  useLayoutEffect(() => {
    const g = root.current, b = g?.querySelector('button');
    if (!g || !b) return;
    const fit = () => { if (b.offsetHeight) g.style.setProperty('--tp-h', `${b.offsetHeight}px`); };
    fit();
    const ro = new ResizeObserver(fit); ro.observe(b);
    return () => ro.disconnect();
  }, []);
  const track = (which: Seg) => ({
    // (a finger does not hover: it would leave the shape behind after the tap)
    onPointerEnter: (e: PointerEvent) => { if (e.pointerType !== 'touch') setHover(which); },
    onPointerLeave: () => setHover((h) => (h === which ? null : h)),
    onPointerDown: () => setHeld(which),
  });
  const seg = 'btn !gap-1.5';
  // `!rounded-none` is `!important`, which beat the inline radius and squared the whole pill: the corners are !important classes now
  const corner = (side: 'l' | 'm' | 'r') => side === 'l' ? '!rounded-[var(--radius,0.5rem)_0_0_var(--radius,0.5rem)]' : side === 'r' ? '!rounded-[0_var(--radius,0.5rem)_var(--radius,0.5rem)_0]' : '!rounded-none';
  return (
    <div className="bt-btngroup bt-triplay inline-flex items-stretch gap-px" role="group" aria-label="Play" ref={root} data-hover={hover ?? undefined} data-held={held ?? undefined} data-shuffle={shuffleOn ? 'on' : 'off'} data-menu={menu.at ? '' : undefined}>
      <button {...track('play')} className={cn(seg, 'btn-accent', corner('l'))} disabled={!ids.length} onClick={() => { const o = ordered(); play(o[0], o, source); }}><Play size={16} fill="currentColor" />Play</button>
      <button {...track('shuffle')} className={cn(seg, '!px-1.5', shuffleOn && 'is-on text-accent', corner('m'))} aria-pressed={shuffleOn} onClick={toggleShuffle} aria-label="Shuffle" title={shuffleOn ? 'Shuffle is on: Play, Play next and Play last mix the list' : 'Shuffle is off: they keep the list order'}><Shuffle size={16} /></button>
      <button {...track('more')} data-menu-trigger className={cn(seg, '!px-1.5', corner('r'))} aria-haspopup="menu" aria-label="More ways to play" title="Play next, Play last" disabled={!ids.length} onClick={(e) => menu.toggle(e.currentTarget, 'play-options', items(), `Play ${label}`, 'left')}><ChevronDown size={16} /></button>
      {menu.element}
    </div>
  );
}
