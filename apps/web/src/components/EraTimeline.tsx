import { useRef, useState } from 'react';
import type { Library } from '../lib/derive.ts';

const DAY = 86_400_000;
const ms = (d: string) => Date.parse(`${d}T00:00:00Z`);
const iso = (t: number) => new Date(t).toISOString().slice(0, 10);

/**
 * Pick an artist era's start and end on a timeline of that artist's releases (albums and singles as dots, other eras as bars under it, since eras
 * may overlap). Drag the two handles; the dates in the fields beside it stay in step. An empty end means "still going" and sits at today.
 */
export function EraTimeline({ lib, eraId, artistId, from, to, onChange }: { lib: Library; eraId?: string; artistId: string; from: string | null; to: string | null; onChange: (from: string | null, to: string | null) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<'from' | 'to' | null>(null);
  const releases = [
    ...lib.albums.filter((a) => a.releaseDate && a.leads.some((l) => l.id === artistId)).map((a) => ({ id: a.id, title: a.title, at: ms(a.releaseDate!), kind: 'album' as const })),
    ...lib.singles.filter((t) => t.releaseDate && t.leads.some((l) => l.id === artistId)).map((t) => ({ id: t.id, title: t.title, at: ms(t.releaseDate!), kind: 'single' as const })),
  ].filter((r) => Number.isFinite(r.at)).sort((a, b) => a.at - b.at);
  const others = lib.eras.filter((e) => e.id !== eraId && e.artistId === artistId && e.from).map((e) => ({ id: e.id, name: e.name, a: ms(e.from!), b: e.to ? ms(e.to) : Date.now() }));
  const now = Date.now();
  const f = from ? ms(from) : null, t = to ? ms(to) : now;
  const all = [...releases.map((r) => r.at), ...others.flatMap((o) => [o.a, o.b]), ...(f !== null ? [f] : []), t];
  if (!all.length) return <p className="text-xs text-muted">This artist has no dated releases yet, so there is no timeline to draw. Type the dates instead.</p>;
  const lo = Math.min(...all) - 60 * DAY, hi = Math.max(...all, now) + 60 * DAY;
  const pct = (x: number) => `${((x - lo) / (hi - lo)) * 100}%`;
  const at = (clientX: number) => { const r = box.current!.getBoundingClientRect(); return Math.round((lo + Math.min(1, Math.max(0, (clientX - r.left) / r.width)) * (hi - lo)) / DAY) * DAY; };
  const move = (e: React.PointerEvent) => {
    if (!drag) return;
    const x = at(e.clientX);
    if (drag === 'from') onChange(iso(Math.min(x, t)), to);
    else onChange(from ?? iso(Math.min(x, t)), iso(Math.max(x, f ?? x)));
  };
  const years: number[] = []; for (let y = new Date(lo).getUTCFullYear() + 1; y <= new Date(hi).getUTCFullYear(); y++) years.push(y);
  const start = f ?? Math.max(lo, t - 365 * DAY);
  return (
    <div className="space-y-1.5">
      <div ref={box} className="relative h-28 select-none rounded-theme border border-line bg-raised/40" onPointerMove={move} onPointerUp={() => setDrag(null)} onPointerCancel={() => setDrag(null)}>
        {years.map((y) => <div key={y} className="absolute top-0 h-full border-l border-line/50 pl-1 text-[10px] text-muted" style={{ left: pct(Date.UTC(y, 0, 1)) }}>{y}</div>)}
        {others.map((o, i) => <div key={o.id} title={`${o.name}: ${iso(o.a)} to ${iso(o.b)}`} className="absolute h-3 overflow-hidden whitespace-nowrap rounded bg-muted/30 px-1 text-[9px] leading-3 text-fg" style={{ left: pct(o.a), width: `calc(${pct(o.b)} - ${pct(o.a)})`, top: 74 + (i % 3) * 13 }}>{o.name}</div>)}
        <div className="absolute top-8 h-5 rounded bg-accent/30 ring-1 ring-accent" style={{ left: pct(start), width: `calc(${pct(t)} - ${pct(start)})` }} />
        {releases.map((r) => <div key={r.id} title={`${r.title} · ${iso(r.at)}`} className={`absolute top-[2.6rem] -ml-1 h-2 w-2 rounded-full ${r.kind === 'album' ? 'bg-fg' : 'bg-fg/50'}`} style={{ left: pct(r.at) }} />)}
        {([['from', start], ['to', t]] as const).map(([k, v]) => (
          <button key={k} type="button" aria-label={k === 'from' ? 'Start of the era' : 'End of the era'} onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); setDrag(k); if (k === 'from' && !from) onChange(iso(start), to); }}
            className="absolute top-6 -ml-2 h-9 w-4 cursor-ew-resize touch-none rounded bg-accent shadow" style={{ left: pct(v) }} />))}
      </div>
      <p className="text-xs text-muted">Big dots are albums, small ones singles. Drag the two handles; other eras of this artist are the grey bars below (eras can overlap).</p>
    </div>
  );
}
