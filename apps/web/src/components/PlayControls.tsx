import { useState } from 'react';
import { ChevronDown, ListEnd, ListPlus, ListStart, Play, Replace, Shuffle } from 'lucide-react';
import { useMenu, type MenuItem } from './Menu.tsx';
import { shuffleWithRules } from '@turbomusic/core';
import { usePlayer } from '../lib/player.ts';
import { useLibrary } from '../lib/derive.ts';
import { cn } from '../lib/cn.ts';

const KEY = 'turbomusic.playlistShuffle';
export const readShuffle = () => { try { return localStorage.getItem(KEY) === '1'; } catch { return false; } };
export const writeShuffle = (v: boolean) => { try { localStorage.setItem(KEY, v ? '1' : '0'); } catch { /* private window */ } };
/** The one Shuffle switch (kept per device) shared by every page that plays a list: playlists, artists. */
export function useShuffleSwitch(): [boolean, () => void] {
  const [on, setOn] = useState(() => { try { return localStorage.getItem(KEY) === '1'; } catch { return false; } });
  const toggle = () => setOn((v) => { const n = !v; try { localStorage.setItem(KEY, n ? '1' : '0'); } catch { /* private window */ } return n; });
  return [on, toggle];
}

/** Play, the Shuffle switch, "Replace lineup" and "Add to lineup" for a list of playable track ids: the same row on playlists and artists. */
export function PlayControls({ ids, source, label = 'this list', lineup = true }: { ids: string[]; source: { type: 'playlist' | 'search' | 'album'; id: string | null }; label?: string; /** false on the whole-library lists (every track, every album): replacing or extending the lineup with thousands of songs is never wanted */ lineup?: boolean }) {
  const lib = useLibrary();
  const play = usePlayer((s) => s.play);
  const enqueue = usePlayer((s) => s.enqueue);
  const replaceRest = usePlayer((s) => s.replaceRest);
  const appendRest = usePlayer((s) => s.appendRest);
  const hasCurrent = usePlayer((s) => !!s.queue.currentId);
  const [shuffleOn, toggleShuffle] = useShuffleSwitch();
  const menu = useMenu();
  const ordered = () => (shuffleOn ? shuffleWithRules(ids, lib.rules) : ids);
  const sfx = shuffleOn ? ' (shuffled)' : '';
  const items = (): MenuItem[] => [
    // "next" puts each song right after the one before it, so the list keeps its order
    { label: `Play next${sfx}`, icon: <ListStart size={15} />, disabled: !ids.length, run: () => [...ordered()].reverse().forEach((id) => enqueue(id, 'next', label)) },
    { label: `Play last${sfx}`, icon: <ListEnd size={15} />, disabled: !ids.length, run: () => ordered().forEach((id) => enqueue(id, 'last', label)) },
    ...(lineup && hasCurrent ? [
      { label: `Replace lineup${sfx}`, icon: <Replace size={15} />, disabled: !ids.length, run: () => replaceRest(ordered(), source) } as MenuItem,
      { label: `Add to lineup${sfx}`, icon: <ListPlus size={15} />, disabled: !ids.length, run: () => appendRest(ordered()) } as MenuItem,
    ] : []),
  ];
  const seg = 'inline-flex items-center justify-center px-3 py-2 text-sm font-medium transition-colors disabled:opacity-50';
  return (
    <div className="inline-flex items-stretch overflow-hidden border border-line bg-surface" style={{ borderRadius: 'var(--radius, 0.5rem)' }} role="group" aria-label={`Play ${label}`}>
      <button className={cn(seg, 'gap-1.5 bg-accent text-accent-fg hover:brightness-110')} disabled={!ids.length} onClick={() => { const o = ordered(); play(o[0], o, source); }}><Play size={16} fill="currentColor" />Play</button>
      <button className={cn(seg, 'border-l border-line', shuffleOn ? 'bg-accent/25 text-accent' : 'hover:bg-hover')} aria-pressed={shuffleOn} onClick={toggleShuffle} aria-label="Shuffle" title={shuffleOn ? 'Shuffle is on: Play, Play next, Play last and the lineup buttons mix the list' : 'Shuffle is off: they keep the list order'}><Shuffle size={16} /></button>
      <button data-menu-trigger className={cn(seg, 'border-l border-line px-2 hover:bg-hover')} aria-haspopup="menu" aria-label="More ways to play" title="Play next, Play last, Replace lineup…" disabled={!ids.length} onClick={(e) => menu.toggle(e.currentTarget, 'play-options', items(), `Play ${label}`)}><ChevronDown size={16} /></button>
      {menu.element}
    </div>
  );
}
