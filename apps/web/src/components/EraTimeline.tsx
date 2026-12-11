import { useRef, useState } from 'react';
import { Minus, Plus } from 'lucide-react';
import type { Library } from '../lib/derive.ts';
import { parseLooseDate } from '../lib/looseDate.ts';
import { fmtDate } from './SingleCard.tsx';
import { Cover } from './Cover.tsx';

const DAY = 86_400_000;
const ms = (d: string) => Date.parse(`${d}T00:00:00Z`);
const iso = (t: number) => new Date(t).toISOString().slice(0, 10);
/** a dot within this many px of the pointer counts as under it */
const NEAR = 10;
/** the closest the view zooms in: about two months across */
const MIN_SPAN = 60 * DAY;
const MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

type Rel = { id: string; title: string; at: number; kind: 'album' | 'single'; cover: string | null; rating: number | null };
type Drag = { kind: 'from' | 'to'; x: number; moved: boolean } | { kind: 'pan'; x: number; lo: number; hi: number };

/**
 * Pick an artist era's start and end on a timeline of that artist's releases (albums and singles as dots, other eras as bars under it, since eras
 * may overlap). Drag the two handles, or press one to type its date. The wheel (or the − and + buttons) zooms around the pointer, and dragging the
 * empty timeline moves along it. Resting on a dot shows that release; where dots crowd together it shows the one that matters most (an album
 * before a single, then the higher rated). An empty end means "still going" and sits at today.
 */
export function EraTimeline({ lib, eraId, artistId, from, to, onChange }: { lib: Library; eraId?: string; artistId: string; from: string | null; to: string | null; onChange: (from: string | null, to: string | null) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [view, setView] = useState<{ lo: number; hi: number } | null>(null);
  const [hover, setHover] = useState<{ rel: Rel; x: number } | null>(null);
  const [typing, setTyping] = useState<{ kind: 'from' | 'to'; text: string; bad: boolean } | null>(null);
  const releases: Rel[] = [
    ...lib.albums.filter((a) => a.releaseDate && a.leads.some((l) => l.id === artistId)).map((a) => ({ id: a.id, title: a.title, at: ms(a.releaseDate!), kind: 'album' as const, cover: a.cover ?? a.coverPool[0] ?? null, rating: a.rating })),
    ...lib.singles.filter((t) => t.releaseDate && t.leads.some((l) => l.id === artistId)).map((t) => ({ id: t.id, title: t.title, at: ms(t.releaseDate!), kind: 'single' as const, cover: t.cover ?? null, rating: t.rating ?? null })),
  ].filter((r) => Number.isFinite(r.at)).sort((a, b) => a.at - b.at);
  const others = lib.eras.filter((e) => e.id !== eraId && e.artistId === artistId && e.from).map((e) => ({ id: e.id, name: e.name, a: ms(e.from!), b: e.to ? ms(e.to) : Date.now() }));
  const now = Date.now();
  const f = from ? ms(from) : null, t = to ? ms(to) : now;
  const all = [...releases.map((r) => r.at), ...others.flatMap((o) => [o.a, o.b]), ...(f !== null ? [f] : []), t];
  if (!all.length) return <p className="text-xs text-muted">This artist has no dated releases yet, so there is no timeline to draw.</p>;
  const fullLo = Math.min(...all) - 60 * DAY, fullHi = Math.max(...all, now) + 60 * DAY;
  const lo = view?.lo ?? fullLo, hi = view?.hi ?? fullHi;
  const frac = (x: number) => (x - lo) / (hi - lo);
  const pct = (x: number) => `${frac(x) * 100}%`;
  const width = () => box.current?.getBoundingClientRect().width || 1;
  const at = (clientX: number) => { const r = box.current!.getBoundingClientRect(); return Math.round((lo + Math.min(1, Math.max(0, (clientX - r.left) / r.width)) * (hi - lo)) / DAY) * DAY; };
  /** keep a view inside the whole timeline and no narrower than MIN_SPAN; the whole timeline means no zoom at all */
  const clampView = (a: number, b: number) => {
    const span = Math.max(MIN_SPAN, Math.min(fullHi - fullLo, b - a));
    if (span >= fullHi - fullLo) return null;
    const mid = Math.min(Math.max((a + b) / 2, fullLo + span / 2), fullHi - span / 2);
    return { lo: mid - span / 2, hi: mid + span / 2 };
  };
  const zoom = (factor: number, around = (lo + hi) / 2) => setView(clampView(around - (around - lo) * factor, around + (hi - around) * factor));
  const start = f ?? Math.max(fullLo, t - 365 * DAY);

  const move = (e: React.PointerEvent) => {
    if (!drag) {
      // the release under the pointer: the most relevant of those within NEAR px
      const r = box.current!.getBoundingClientRect();
      const px = e.clientX - r.left;
      const near = releases.filter((x) => Math.abs(frac(x.at) * r.width - px) <= NEAR && e.clientY - r.top < 64);
      const best = near.sort((a, b) => (a.kind === b.kind ? (b.rating ?? -1) - (a.rating ?? -1) : a.kind === 'album' ? -1 : 1))[0];
      setHover(best ? { rel: best, x: frac(best.at) * r.width } : null);
      return;
    }
    if (drag.kind === 'pan') {
      const dt = ((e.clientX - drag.x) / width()) * (drag.hi - drag.lo);
      setView(clampView(drag.lo - dt, drag.hi - dt));
      return;
    }
    if (!drag.moved && Math.abs(e.clientX - drag.x) < 4) return;
    if (!drag.moved) setDrag({ ...drag, moved: true });
    const x = at(e.clientX);
    if (drag.kind === 'from') onChange(iso(Math.min(x, t)), to);
    else onChange(from ?? iso(Math.min(x, t)), iso(Math.max(x, f ?? x)));
  };
  const up = () => {
    // a handle pressed and let go without moving opens its date for typing
    if (drag && drag.kind !== 'pan' && !drag.moved) setTyping({ kind: drag.kind, text: fmtDate(iso(drag.kind === 'from' ? start : t)), bad: false });
    setDrag(null);
  };
  const commit = () => {
    if (!typing) return;
    const d = parseLooseDate(typing.text);
    const full = d && /^\d{4}-\d{2}-\d{2}$/.test(d) ? d : d && /^\d{4}-\d{2}$/.test(d) ? `${d}-01` : d && /^\d{4}$/.test(d) ? `${d}-01-01` : null;
    if (!full) { setTyping({ ...typing, bad: true }); return; }
    if (typing.kind === 'from') onChange(full, to && full > to ? full : to);
    else onChange(from && full < from ? full : from ?? iso(Math.min(ms(full), start)), full);
    setTyping(null);
  };

  // year lines, thinned out when zoomed far out, and month lines when zoomed in
  const span = hi - lo;
  const step = span > 40 * 365 * DAY ? 5 : span > 20 * 365 * DAY ? 2 : 1;
  const years: number[] = [];
  for (let y = new Date(lo).getUTCFullYear(); y <= new Date(hi).getUTCFullYear(); y++) if (y % step === 0 && Date.UTC(y, 0, 1) >= lo) years.push(y);
  const months: number[] = [];
  if (span < 3 * 365 * DAY) for (let d = new Date(Date.UTC(new Date(lo).getUTCFullYear(), new Date(lo).getUTCMonth() + 1, 1)); d.getTime() < hi; d.setUTCMonth(d.getUTCMonth() + 1)) if (d.getUTCMonth() !== 0) months.push(d.getTime());

  return (
    <div className="space-y-1.5">
      <div ref={box} className="relative h-28 touch-none select-none overflow-hidden rounded-theme border border-line bg-raised/40" style={{ cursor: drag?.kind === 'pan' ? 'grabbing' : view ? 'grab' : undefined }}
        onPointerDown={(e) => { if (e.target !== e.currentTarget || !view) return; e.currentTarget.setPointerCapture(e.pointerId); setDrag({ kind: 'pan', x: e.clientX, lo, hi }); }}
        onPointerMove={move} onPointerUp={up} onPointerCancel={() => setDrag(null)} onPointerLeave={() => setHover(null)}
        onWheel={(e) => { const r = box.current!.getBoundingClientRect(); zoom(e.deltaY > 0 ? 1.25 : 0.8, lo + ((e.clientX - r.left) / r.width) * (hi - lo)); }}>
        {months.map((m) => <div key={m} className="pointer-events-none absolute top-0 h-full border-l border-line/25 pl-0.5 text-[9px] text-muted/70" style={{ left: pct(m) }}>{span < 1.5 * 365 * DAY ? MON[new Date(m).getUTCMonth()] : ''}</div>)}
        {years.map((y) => <div key={y} className="pointer-events-none absolute top-0 h-full border-l border-line/50 pl-1 text-[10px] text-muted" style={{ left: pct(Date.UTC(y, 0, 1)) }}>{y}</div>)}
        {others.map((o, i) => <div key={o.id} className="pointer-events-none absolute h-3 overflow-hidden whitespace-nowrap rounded bg-muted/30 px-1 text-[9px] leading-3 text-fg" style={{ left: pct(o.a), width: `calc(${pct(o.b)} - ${pct(o.a)})`, top: 74 + (i % 3) * 13 }}>{o.name}</div>)}
        <div className="pointer-events-none absolute top-8 h-5 rounded bg-accent/30 ring-1 ring-accent" style={{ left: pct(start), width: `calc(${pct(t)} - ${pct(start)})` }} />
        {releases.map((r) => <div key={r.id} className={`pointer-events-none absolute rounded-full ${r.kind === 'album' ? 'top-[2.55rem] -ml-1 h-2 w-2 bg-fg' : 'top-[2.6rem] -ml-[3px] h-1.5 w-1.5 bg-fg/55'} ${hover?.rel.id === r.id ? 'ring-2 ring-accent' : ''}`} style={{ left: pct(r.at) }} />)}
        {([['from', start], ['to', t]] as const).map(([k, v]) => (
          <button key={k} type="button" aria-label={k === 'from' ? 'Start of the era: drag, or press to type a date' : 'End of the era: drag, or press to type a date'} title={`${fmtDate(iso(v))}: drag, or press to type a date`}
            onPointerDown={(e) => { e.stopPropagation(); box.current!.setPointerCapture(e.pointerId); setHover(null); setDrag({ kind: k, x: e.clientX, moved: false }); if (k === 'from' && !from) onChange(iso(start), to); }}
            onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); setTyping({ kind: k, text: fmtDate(iso(v)), bad: false }); } }}
            className="absolute top-6 -ml-2 h-9 w-4 cursor-ew-resize touch-none rounded bg-accent shadow" style={{ left: pct(v) }} />))}
        {hover && !drag && <div className="pointer-events-none absolute top-1 z-10 flex max-w-[16rem] items-center gap-2 rounded-theme border border-line bg-surface px-2 py-1.5 shadow-lg"
          style={{ left: Math.min(Math.max(hover.x - 16, 4), width() - 180) }}>
          <Cover hash={hover.rel.cover} seed={hover.rel.id} className="h-9 w-9 shrink-0" />
          <span className="min-w-0"><span className="block truncate text-xs font-medium">{hover.rel.title}</span><span className="block text-[10px] text-muted">{hover.rel.kind === 'album' ? 'Album' : 'Single'} · {fmtDate(iso(hover.rel.at))}</span></span>
        </div>}
        <div className="absolute bottom-1 right-1 flex gap-1">
          <button type="button" className="btn btn-ghost !min-h-0 !p-1" aria-label="Zoom out" title="Zoom out" disabled={!view} onClick={() => zoom(1.6)}><Minus size={13} /></button>
          <button type="button" className="btn btn-ghost !min-h-0 !p-1" aria-label="Zoom in" title="Zoom in (or scroll on the timeline)" onClick={() => zoom(0.6, f !== null ? (start + t) / 2 : undefined)}><Plus size={13} /></button>
        </div>
      </div>
      {/* not a <form>: the era editor around it is one */}
      {typing && <div className="flex flex-wrap items-center gap-2">
        <label className="text-xs text-muted" htmlFor="era-typed-date">{typing.kind === 'from' ? 'Starts' : 'Ends'}</label>
        <input id="era-typed-date" autoFocus className="input !h-8 !min-h-0 w-40 text-sm" aria-invalid={typing.bad || undefined} value={typing.text} placeholder="12 Mar 2026" onChange={(e) => setTyping({ ...typing, text: e.target.value, bad: false })} onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); setTyping(null); } else if (e.key === 'Enter') { e.preventDefault(); commit(); } }} />
        <button type="button" onClick={commit} className="btn btn-accent !h-8 !min-h-0 !py-0 text-sm">Set</button>
        <button type="button" className="btn btn-ghost !h-8 !min-h-0 !py-0 text-sm" onClick={() => setTyping(null)}>Cancel</button>
        {typing.bad && <span className="text-xs text-bad">That date can't be read.</span>}
      </div>}
      <p className="text-xs text-muted">Big dots are albums, small ones singles. Drag the handles or press one to type a date; scroll on the timeline to zoom. Other eras of this artist are the grey bars below.</p>
    </div>
  );
}
