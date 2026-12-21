import { WindowFrame } from './WindowFrame.tsx';
import { NavLink, Outlet, useLocation, useMatch, useNavigate, useNavigationType } from 'react-router-dom';
import { ArrowLeft, ArrowRight, BarChart3, Compass, Stethoscope, StickyNote, Disc, Disc3, Download, FileAudio, Home, Layers, ListMusic, MoreHorizontal, Network, ListOrdered, Music2, Plus, Search, Settings, Swords, User, Users } from 'lucide-react';
import { Suspense, lazy, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { orderNav, phoneTabs } from '../lib/navOrder.ts';
import { effectiveUi } from 'turbothemes';
import { usePlayer } from '../lib/player.ts';
import { useBottomOffset } from '../lib/useBottomOffset.ts';
import { useBarHeight } from '../lib/useBarHeight.ts';
import { togglePlayback } from '../lib/connect.ts';
import { cn } from '../lib/cn.ts';
import { usePageDirection } from '../lib/pageDirection.ts';
import { FilterBar } from './FilterBar.tsx';
import { splitTyped, type Chip } from '../lib/filters.ts';
import { parseSearch, searchHref } from '../lib/searchUrl.ts';
import { useStore } from '../lib/store.ts';
import { useEditor, type EditTarget } from '../lib/editor.ts';
import { EditorHost } from './EditorHost.tsx';
import { ImportToasts } from './ImportToasts.tsx';
import { PlayerBar } from './PlayerBar.tsx';
import { VolumeButton } from './VolumeButton.tsx';
import { NowPlaying } from './NowPlaying.tsx';
import { DevicesMenu } from './Devices.tsx';

export const NAV_BASE = [
  { to: '/', label: 'Home', icon: Home, end: true },
  { to: '/albums', label: 'Albums', icon: Disc3 },
  { to: '/singles', label: 'Singles', icon: Disc },
  { to: '/eras', label: 'Eras', icon: Layers },
  { to: '/artists', label: 'Artists', icon: Users },
  { to: '/tracks', label: 'Tracks', icon: Music2 },
  { to: '/vote', label: 'Rank', icon: Swords },
  { to: '/playlists', label: 'Playlists', icon: ListMusic },
  { to: '/queue', label: 'Queue', icon: ListOrdered },
  { to: '/notes', label: 'Notes', icon: Network },
  { to: '/discover', label: 'Discover', icon: Compass },
  { to: '/stats', label: 'Stats', icon: BarChart3 },
  { to: '/health', label: 'Health', icon: Stethoscope },
  { to: '/settings', label: 'Settings', icon: Settings },
];

/**
 * Keeps the CSS variables --ind-x/-y/-w/-h at the active link's box, for the `.bt-ind` element that some UI styles slide
 * across (Liquid Glass: the lit pill; Windows 11: the accent bar). The first placement does not animate.
 */
function useIndicator<T extends HTMLElement>(key: string) {
  const ref = useRef<T>(null);
  useLayoutEffect(() => {
    const box = ref.current;
    if (!box) return;
    const place = () => {
      const a = box.querySelector<HTMLElement>('[aria-current="page"]');
      box.style.setProperty('--ind-o', a ? '1' : '0');
      if (!a) return;
      box.style.setProperty('--ind-x', `${a.offsetLeft}px`); box.style.setProperty('--ind-y', `${a.offsetTop}px`);
      box.style.setProperty('--ind-w', `${a.offsetWidth}px`); box.style.setProperty('--ind-h', `${a.offsetHeight}px`);
    };
    place();
    const raf = requestAnimationFrame(() => box.setAttribute('data-ind-ready', ''));
    const ro = new ResizeObserver(place);
    ro.observe(box);
    return () => { cancelAnimationFrame(raf); ro.disconnect(); };
  }, [key]);
  return ref;
}


/**
 * Liquid Glass tab bar and dock: press a tab and the lit pill lifts out of the bar (it grows past its edges); drag it and it follows the finger
 * between tabs, let go and it snaps to the nearest one and opens it (after glass.f2b7i.my's tab bar, owner 15 Dec). Other looks are untouched.
 */
function useDockDrag(ref: React.RefObject<HTMLElement | null>) {
  useEffect(() => {
    const bar = ref.current; if (!bar) return;
    let drag: { id: number; x0: number; moved: boolean } | null = null;
    const tabs = () => [...bar.querySelectorAll<HTMLAnchorElement>('a.bt-tab')].filter((a) => a.offsetWidth > 0);
    const setX = (clientX: number) => {
      const r = bar.getBoundingClientRect(); const w = parseFloat(bar.style.getPropertyValue('--ind-w')) || 0;
      const x = Math.max(-8, Math.min(r.width - w + 8, clientX - r.left - w / 2 + bar.scrollLeft));
      bar.style.setProperty('--ind-x', `${x}px`); bar.style.setProperty('--ind-o', '1');
    };
    const nearest = (clientX: number) => {
      let best: HTMLAnchorElement | null = null, d = Infinity;
      for (const a of tabs()) { const b = a.getBoundingClientRect(); const c = Math.abs(clientX - (b.left + b.width / 2)); if (c < d) { d = c; best = a; } }
      return best;
    };
    const down = (e: PointerEvent) => {
      if (document.documentElement.dataset.ui !== 'liquid' || e.button !== 0 || !(e.target as Element).closest('a.bt-tab')) return;
      drag = { id: e.pointerId, x0: e.clientX, moved: false };
      bar.setAttribute('data-lift', '');
    };
    const move = (e: PointerEvent) => {
      if (!drag || e.pointerId !== drag.id) return;
      if (!drag.moved && Math.abs(e.clientX - drag.x0) < 8) return;
      if (!drag.moved) { drag.moved = true; bar.setAttribute('data-drag', ''); try { bar.setPointerCapture(e.pointerId); } catch { /* fine */ } }
      setX(e.clientX);
    };
    const up = (e: PointerEvent) => {
      if (!drag || e.pointerId !== drag.id) return;
      const was = drag; drag = null;
      bar.removeAttribute('data-lift'); bar.removeAttribute('data-drag');
      if (!was.moved) return; // a plain tap: the link opens as usual
      const a = nearest(e.clientX);
      if (a && a.getAttribute('aria-current') !== 'page') a.click(); else snapBack();
      // then swallow the click the release itself makes (the bar has the pointer captured, so it lands on the bar)
      const stop = (ev: Event) => { ev.preventDefault(); ev.stopPropagation(); };
      bar.addEventListener('click', stop, { capture: true, once: true });
      setTimeout(() => bar.removeEventListener('click', stop, { capture: true }), 0);
    };
    // back onto the open page's tab (dropped on the tab that was already open, or the drag was cancelled)
    const snapBack = () => {
      const a = bar.querySelector<HTMLElement>('[aria-current="page"]'); if (!a) return;
      bar.style.setProperty('--ind-x', `${a.offsetLeft}px`); bar.style.setProperty('--ind-w', `${a.offsetWidth}px`);
    };
    const cancel = () => { drag = null; bar.removeAttribute('data-lift'); bar.removeAttribute('data-drag'); snapBack(); };
    bar.addEventListener('pointerdown', down); bar.addEventListener('pointermove', move); bar.addEventListener('pointerup', up); bar.addEventListener('pointercancel', cancel);
    return () => { bar.removeEventListener('pointerdown', down); bar.removeEventListener('pointermove', move); bar.removeEventListener('pointerup', up); bar.removeEventListener('pointercancel', cancel); };
  }, [ref]);
}

/** The gradients the Marshmallow style strokes its navigation icons with (a glossy candy look): light lip, bright body, deeper base. Only drawn for that style. */
const CANDY = ['#ff7aa8', '#ffa24d', '#ffd23f', '#5fd08b', '#4cc9e8', '#6f8cff', '#b67cff'];
const shade = (hex: string, to: number) => { const n = parseInt(hex.slice(1), 16), m = (c: number) => Math.round(c + (to < 0 ? c * to : (255 - c) * to)); return `rgb(${m((n >> 16) & 255)} ${m((n >> 8) & 255)} ${m(n & 255)})`; };
function CandyDefs() {
  return (
    <svg width="0" height="0" aria-hidden focusable="false" style={{ position: 'absolute' }}>
      <defs>{CANDY.map((c, i) => (
        <linearGradient key={c} id={`mm-g${i + 1}`} gradientUnits="userSpaceOnUse" x1="0" y1="1" x2="0" y2="23">
          <stop offset="0" stopColor={shade(c, 0.7)} /><stop offset="0.34" stopColor={shade(c, 0.25)} /><stop offset="0.52" stopColor={c} /><stop offset="1" stopColor={shade(c, -0.28)} />
        </linearGradient>))}
      </defs>
    </svg>
  );
}

function SyncDot() {
  const { state, error } = useStore((s) => s.sync);
  const color = { idle: 'bg-good', syncing: 'bg-warn animate-pulse', offline: 'bg-muted', error: 'bg-bad', unconfigured: 'bg-muted' }[state];
  const text = { idle: 'Synced', syncing: 'Syncing…', offline: 'Offline', error: error ?? 'Sync error', unconfigured: 'Local only' }[state];
  // nothing to show while all is well; the logo wears a coloured ring when something is wrong (see index.css), the words appear only for a problem
  useEffect(() => { document.documentElement.dataset.sync = state === 'idle' || state === 'unconfigured' ? 'ok' : state; return () => { delete document.documentElement.dataset.sync; }; }, [state]);
  if (state === 'idle' || state === 'unconfigured' || state === 'syncing') return null;
  return <div className="flex items-center gap-2 px-1 text-xs text-muted md:px-3" title={error ?? text} aria-label={text}><span className={cn('h-2 w-2 shrink-0 rounded-full', color)} /><span className="bt-label-text max-md:hidden">{text}</span></div>;
}

/** Layout "toolbar" (the Toolbar UI style): these pages stay in the side bar, in this order; every other page becomes a text link in the top bar. */
const LIBRARY = ['/artists', '/albums', '/singles', '/eras', '/tracks', '/playlists'];
const TOOLBAR_LABEL: Record<string, string> = { '/': 'Journal' };


import { YouTubeMusicIcon } from './BrandIcons.tsx';
const ADD: { label: string; icon: typeof Plus; target: EditTarget }[] = [
  { label: 'Add audio files', icon: FileAudio, target: { kind: 'upload', id: '' } },
  { label: 'Album / single from YouTube Music', icon: YouTubeMusicIcon as typeof Plus, target: { kind: 'import', id: '' } },
  { label: 'New album / single by hand', icon: Disc3, target: { kind: 'new-album', id: '' } },
  { label: 'New track', icon: Music2, target: { kind: 'new-track', id: '' } },
  { label: 'New artist', icon: User, target: { kind: 'new-artist', id: '' } },
  { label: 'New playlist', icon: ListMusic, target: { kind: 'new-playlist', id: '' } },
  { label: 'New era', icon: Layers, target: { kind: 'new-era', id: '' } },
  { label: 'New note', icon: StickyNote, target: { kind: 'new-note', id: '' } },
];

/** One place to add anything, reachable on every page and on a phone. */
const KitAddMenu = lazy(() => import('../kit/adapters/KitAddMenu.tsx'));
function AddMenu() {
  const kit = useStore((s) => s.settings.kitMenus) && document.documentElement.dataset.ui === 'liquid';
  const editOpen = useEditor((s) => s.open);
  if (kit) return <Suspense fallback={null}><KitAddMenu label={<><Plus size={16} />Add</>} entries={ADD.map(({ label, icon: Icon }) => ({ label, icon: <Icon size={16} /> }))} onPick={(i) => editOpen(ADD[i].target)} /></Suspense>;
  return <PlainAddMenu />;
}
function PlainAddMenu() {
  const [open, setOpen] = useState(false);
  const edit = useEditor((s) => s.open);
  const box = useRef<HTMLDivElement>(null);
  // Liquid Glass folds the menu back into its button: keep it mounted briefly after it closes. `leaving` is set in the SAME update that closes it, so the menu is
  // never unmounted for a frame and mounted again (that remount replayed its opening animation: the menu vanished, popped back, and folded away)
  const [leaving, setLeaving] = useState(false);
  const folds = () => { const d = document.documentElement.dataset; return d.ui === 'liquid' && !matchMedia('(prefers-reduced-motion: reduce)').matches; };
  const shut = () => { if (!open) return; if (folds()) setLeaving(true); setOpen(false); };
  const shutRef = useRef(shut); shutRef.current = shut;
  // the kit's popup says when the glass is back in the button (`glassdone`); the plain fold-back is a fixed 300 ms
  useEffect(() => {
    if (!leaving) return;
    const kit = document.documentElement.dataset.popup === 'kit';
    const m = box.current?.querySelector('.bt-menu');
    const end = () => setLeaving(false);
    m?.addEventListener('glassdone', end, { once: true });
    const t = window.setTimeout(end, kit ? 3000 : 300);
    return () => { window.clearTimeout(t); m?.removeEventListener('glassdone', end); };
  }, [leaving]);
  useEffect(() => {
    if (!open) return;
    const h = (e: KeyboardEvent) => e.key === 'Escape' && shutRef.current();
    // a press anywhere outside closes it (a full-screen backdrop inside the top bar's stacking context never reached the page)
    const away = (e: Event) => { if (!box.current?.contains(e.target as Node) && !(e.target as Element).closest?.('.fb-bar')) shutRef.current(); };
    const blur = () => shutRef.current();
    window.addEventListener('keydown', h);
    window.addEventListener('pointerdown', away, true);
    window.addEventListener('blur', blur);
    return () => { window.removeEventListener('keydown', h); window.removeEventListener('pointerdown', away, true); window.removeEventListener('blur', blur); };
  }, [open]);
  return (
    <div className="relative" ref={box}>
      <button type="button" className="btn btn-accent bt-add" aria-label="Add" title="Add" aria-haspopup="menu" aria-expanded={open} onClick={() => { if (open) shut(); else { setLeaving(false); setOpen(true); } }}><Plus size={16} /><span className="hidden sm:inline">Add</span></button>
      {(open || leaving) && <>
        <div role="menu" data-leaving={open ? undefined : ''} className="bt-menu absolute right-0 z-30 mt-2 w-64 origin-top-right overflow-hidden py-1" style={{ transformOrigin: '100% 0' }}>
          <div data-glass-list>{ADD.map(({ label, icon: Icon, target }) => (
            <button key={label} role="menuitem" className="flex w-full items-center gap-3 px-3 py-2.5 text-left text-sm" onClick={() => { shut(); edit(target); }}><Icon size={16} />{label}</button>))}</div>
        </div></>}
    </div>
  );
}

/** Phone-only: the pages that do not fit in the bottom bar. */
function MoreMenu({ dock, items }: { dock: boolean; items: typeof NAV_BASE }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useOutsidePress(open, box, () => setOpen(false));
  // while the list of pages is open the player bar shrinks (see layouts.css) so the two do not cover each other
  // the list sits at the right of the tab bar; the player bar is cut short on that side (layouts.css reads --more-cut) so the two never overlap
  useLayoutEffect(() => {
    if (!open) return;
    const root = document.documentElement;
    const measure = () => {
      const m = box.current?.querySelector<HTMLElement>('.bt-menu'); const r = box.current?.getBoundingClientRect();
      if (m && r) root.style.setProperty('--more-cut', `${Math.round(window.innerWidth - (r.right - m.offsetWidth) + 8)}px`);
    };
    measure(); root.setAttribute('data-more-open', '');
    window.addEventListener('resize', measure);
    return () => { window.removeEventListener('resize', measure); root.removeAttribute('data-more-open'); root.style.removeProperty('--more-cut'); };
  }, [open]);
  return (
    <div ref={box} className={cn('relative flex flex-1', dock && 'md:hidden')}>
      <button type="button" className="flex flex-1 flex-col items-center gap-0.5 py-2 text-[10px] text-muted" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}><MoreHorizontal size={20} />More</button>
      {open && <>
        <div role="menu" className="bt-menu absolute bottom-full right-0 z-30 mb-2 w-48 origin-bottom-right overflow-hidden py-1" style={{ transformOrigin: '100% 100%' }}>
          {items.map(({ to, label, icon: Icon }) => (
            <NavLink key={to} to={to} role="menuitem" onClick={() => setOpen(false)} className="flex items-center gap-3 px-3 py-2.5 text-sm"><Icon size={16} />{label}</NavLink>))}
        </div></>}
    </div>
  );
}

import { useOutsidePress } from '../lib/useOutsidePress.ts';
import { AutoHistoryEntities } from './AutoHistoryEntities.tsx';

export function Layout() {
  const nav = useNavigate();
  // the router keeps its position in the history entry; Back is only possible above the first one, Forward after going back (tracked as the furthest position reached)
  const histIdx = (window.history.state as { idx?: number } | null)?.idx ?? 0;
  const furthest = useRef(0);
  const typeNow = useNavigationType();
  furthest.current = typeNow === 'POP' ? Math.max(furthest.current, histIdx) : histIdx; // a new page drops everything that was ahead
  const canBack = histIdx > 0, canForward = histIdx < furthest.current;
  const { pathname } = useLocation();
  const navType = useNavigationType();
  const location = useLocation();
  const mainRef = useRef<HTMLElement>(null);
  const scrolls = useRef(new Map<string, number>());
  // <main> is the scroller, so the router's own scroll handling never sees it: a new page opened at whatever depth the last one was at.
  // New pages start at the top (a link to ?track=… scrolls to its row itself); going Back returns to where that page was.
  useLayoutEffect(() => {
    const m = mainRef.current, saved = scrolls.current;
    if (!m) return;
    const key = location.key;
    m.scrollTop = navType === 'POP' ? saved.get(key) ?? 0 : 0;
    return () => { saved.set(key, m.scrollTop); };
  }, [location.key, navType]);
  const sideRef = useIndicator<HTMLElement>(pathname);
  const tabRef = useIndicator<HTMLElement>(pathname);
  useDockDrag(tabRef);
  // album, artist and era pages put their side panels beside the content, so they get more width
  const rankRoute = !!useMatch('/vote');
  const matches = [useMatch('/albums/:id'), useMatch('/artists/:id'), useMatch('/eras/:id')];
  const wide = matches.some(Boolean);
  const [q, setQ] = useState('');
  const [chips, setChips] = useState<Chip[]>([]);
  // on the search page the bar shows what the address says (a link from an artist page arrives with its chips already on)
  const onSearchPage = pathname === '/search';
  const searchKind = onSearchPage ? parseSearch(new URLSearchParams(location.search)).kind : 'all';
  useEffect(() => {
    if (!onSearchPage) return;
    const s = parseSearch(new URLSearchParams(location.search));
    setQ(s.q); setChips(s.chips);
  }, [onSearchPage, location.search]);
  const autoClear = useStore((s) => s.settings.searchAutoClear);
  useEffect(() => { if (autoClear && !onSearchPage) { setQ(''); setChips([]); } }, [autoClear, onSearchPage, pathname]);
  // words typed so far, without a half-typed `artist: ke`
  const words = () => (splitTyped(q) ? '' : q);
  const changeChips = (next: Chip[]) => {
    setChips(next);
    if (onSearchPage || next.length) nav(searchHref({ q: words(), chips: next, kind: searchKind }), { replace: onSearchPage });
  };
  const ui = useStore((s) => s.settings.ui);
  const layout = useStore((s) => s.settings.layout);
  const toolbar = layout === 'toolbar', topbar = layout === 'topbar', dock = layout === 'dock';
  const noSide = topbar || dock; // these layouts have no side bar at all
  const logo = ui === 'lgux' ? '/icon-lg.svg' : '/icon.svg'; // LG UX 5.0 has its own (candy) logo
  // the user's order (Settings > Appearance > Pages), and which pages are tabs on a phone
  const savedOrder = useStore((s) => s.settings.navOrder), savedTabs = useStore((s) => s.settings.phoneTabs);
  const NAV = useMemo(() => orderNav(NAV_BASE, savedOrder), [savedOrder]);
  const tabSet = useMemo(() => phoneTabs(NAV_BASE.map((n) => n.to), savedTabs), [savedTabs]);
  const sideNav = toolbar ? LIBRARY.map((to) => NAV.find((n) => n.to === to)!) : NAV;
  const topNav = toolbar ? NAV.filter((n) => !LIBRARY.includes(n.to) && n.to !== '/settings') : topbar ? NAV : [];
  // a page slides in from the side it sits on in the navigation (TurboKeep's tab switch, the engine's `motion` module); pages outside the nav (search...) keep the previous position
  const navIdx = NAV.findIndex((n) => (n.to === '/' ? pathname === '/' : pathname === n.to || pathname.startsWith(`${n.to}/`)));
  const lastIdx = useRef(Math.max(0, navIdx));
  if (navIdx >= 0) lastIdx.current = navIdx;
  const pageDir = usePageDirection(lastIdx.current, pathname);
  const hasPlayer = usePlayer((s) => !!s.queue.currentId);
  /** the side bar scrolls and stops above the player bar, so its last pages (Settings) are never underneath it */
  const sideBottom = useBottomOffset(hasPlayer, 8);
  useBarHeight();
  // Space always plays/pauses (also the device being controlled), except while typing text. It wins over the focused button's own
  // Space-to-click and over the list navigation, so it runs first (capture) and the matching key-up is swallowed too.
  useEffect(() => {
    const typing = (el: HTMLElement | null) => {
      if (!el) return false;
      if (el.isContentEditable || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT') return true;
      if (el.tagName !== 'INPUT') return false;
      return !['checkbox', 'radio', 'range', 'button', 'submit', 'reset', 'file', 'color', 'image'].includes((el as HTMLInputElement).type);
    };
    let swallow = false;
    const down = (e: KeyboardEvent) => {
      if ((e.code !== 'Space' && e.key !== ' ') || e.ctrlKey || e.metaKey || e.altKey || typing(e.target as HTMLElement | null) || (e.target as HTMLElement | null)?.closest?.('[role="listbox"],[role="menu"]')) return;
      e.preventDefault(); e.stopPropagation();
      if (e.repeat) return;
      swallow = true; togglePlayback();
    };
    const up = (e: KeyboardEvent) => { if (swallow && (e.code === 'Space' || e.key === ' ')) { swallow = false; e.preventDefault(); e.stopPropagation(); } };
    window.addEventListener('keydown', down, true); window.addEventListener('keyup', up, true);
    return () => { window.removeEventListener('keydown', down, true); window.removeEventListener('keyup', up, true); };
  }, []);
  return (
    <div className="flex h-full flex-col">
      <WindowFrame />
      {effectiveUi(ui) === 'lgux' && <CandyDefs />}
      <div className="bt-scrim" aria-hidden />
      <div className="flex min-h-0 flex-1">
        {!noSide && <aside ref={sideRef} className="bt-side bt-shell relative hidden w-56 shrink-0 flex-col gap-1 overflow-y-auto overflow-x-hidden p-3 md:flex" style={hasPlayer ? { paddingBottom: sideBottom } : undefined}>
          <span className="bt-ind" aria-hidden />
          <div className="bt-brand mb-3 flex items-center gap-2.5 px-3 pt-1 text-lg font-bold tracking-tight"><img src={logo} alt="" width={26} height={26} className="h-[26px] w-[26px] shrink-0" draggable={false} /><span className="bt-label-text">TurboMusic</span></div>
          {sideNav.map(({ to, label, icon: Icon, ...rest }) => (
            <NavLink key={to} to={to} end={'end' in rest} title={label} className="bt-nav flex items-center gap-3 px-3 py-2 text-sm font-medium">
              <Icon size={18} className="shrink-0" /><span className="bt-label-text">{label}</span>
            </NavLink>
          ))}
          <div className="mt-auto"><SyncDot /></div>
        </aside>}
        <main ref={mainRef} className={cn('min-w-0 flex-1 overflow-x-hidden', rankRoute ? 'overflow-y-auto [html[data-rank-play]:not([data-rank-scroll])_&]:overflow-y-hidden' : 'overflow-y-auto', hasPlayer && 'has-player')}>
          <form className="bt-top bt-shell sticky top-0 z-10 p-3 backdrop-blur" onSubmit={(e) => { e.preventDefault(); if (words().trim() || chips.length) nav(searchHref({ q: words(), chips, kind: searchKind })); }}>
            <div className="bt-topin relative mx-auto flex max-w-3xl items-center gap-2 md:gap-3">
              <div className={cn('flex shrink-0 items-center gap-2 font-bold', !noSide && 'md:hidden')}><img src={logo} alt="TurboMusic" width={28} height={28} className="h-7 w-7 shrink-0" draggable={false} />{topbar && <span className="hidden md:inline">TurboMusic</span>}</div>
              <div className={cn(!noSide && 'md:hidden')}><SyncDot /></div>
              {(toolbar || topbar) && <nav className="bt-toplinks hidden min-w-0 items-center gap-6 overflow-x-auto md:flex" aria-label="Pages">
                {topNav.map(({ to, label, ...rest }) => <NavLink key={to} to={to} end={'end' in rest} className="bt-toplink whitespace-nowrap">{toolbar ? TOOLBAR_LABEL[to] ?? label : label}</NavLink>)}
              </nav>}
              <div className="hidden shrink-0 items-center min-[480px]:flex">
                <button type="button" className="btn btn-ghost !p-1.5 disabled:opacity-30" aria-label="Back" title="Back" disabled={!canBack} onClick={() => nav(-1)}><ArrowLeft size={17} /></button>
                <button type="button" className="btn btn-ghost !p-1.5 disabled:opacity-30" aria-label="Forward" title="Forward" disabled={!canForward} onClick={() => nav(1)}><ArrowRight size={17} /></button>
              </div>
              <div className="bt-search relative flex min-w-0 flex-1">
                <FilterBar scope="tracks" chips={chips} onChips={changeChips} text={q} onText={setQ} placeholder="Search, or filter: artist, era, before…" />
              </div>
              <div className={cn('shrink-0', hasPlayer && 'max-md:hidden')}><VolumeButton /></div>
              <DevicesMenu />
              <AddMenu />
              {toolbar && <NavLink to="/settings" className="btn btn-ghost bt-add hidden !p-2 md:inline-flex" aria-label="Settings" title="Settings"><Settings size={18} /></NavLink>}
            </div>
          </form>
          <div className={cn('bt-content mx-auto p-4 md:p-6', wide ? 'max-w-[96rem]' : 'max-w-6xl')}><div key={pathname} className={cn('bt-page', pageDir)}><AutoHistoryEntities /><Suspense fallback={<div className="p-4 text-muted">Loading…</div>}><Outlet /></Suspense></div></div>
        </main>
      </div>
      <PlayerBar />
      <ImportToasts />
      <EditorHost />
      <NowPlaying />
      <nav ref={tabRef} className={cn('bt-tabbar bt-shell relative flex', !dock && 'md:hidden')}>
        <span className="bt-ind" aria-hidden />
        {NAV.filter((n) => dock || tabSet.has(n.to)).map(({ to, label, icon: Icon, ...rest }) => (
          // the dock lists every page on a wide window; on a phone only the usual tabs plus Settings (the rest sit under More)
          <NavLink key={to} to={to} end={'end' in rest} className={cn('bt-tab flex flex-1 flex-col items-center gap-0.5 py-2 text-[10px]', dock && !tabSet.has(to) && 'max-md:hidden')}>
            <Icon size={20} />{label}
          </NavLink>
        ))}
        <MoreMenu dock={dock} items={NAV.filter((n) => !tabSet.has(n.to))} />
      </nav>
    </div>
  );
}
