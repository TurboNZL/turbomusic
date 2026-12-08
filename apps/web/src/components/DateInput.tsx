import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { CalendarDays, ChevronLeft, ChevronRight, X } from 'lucide-react';
import { cn } from '../lib/cn.ts';

/**
 * A date field drawn by the look: a button that shows the date, and a calendar in a themed menu panel. It replaces
 * `<input type="date">`, whose picker is drawn by the device and ignores every look. Values are `YYYY-MM-DD` or '' (none).
 */
const pad = (n: number) => String(n).padStart(2, '0');
const iso = (y: number, m: number, d: number) => `${y}-${pad(m + 1)}-${pad(d)}`;
const parse = (v?: string | null) => { const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(v ?? ''); return m ? { y: +m[1], m: +m[2] - 1, d: +m[3] } : null; };
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const nice = (v: string) => { const p = parse(v); return p ? `${p.d} ${MONTHS[p.m].slice(0, 3)} ${p.y}` : ''; };

export function DateInput({ value, onChange, min, max, className, placeholder = 'Pick a date', 'aria-label': label }: {
  value: string; onChange: (v: string) => void; min?: string; max?: string; className?: string; placeholder?: string; 'aria-label'?: string;
}) {
  const [open, setOpen] = useState(false);
  const btn = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const sel = parse(value);
  const today = new Date();
  const [view, setView] = useState({ y: sel?.y ?? today.getFullYear(), m: sel?.m ?? today.getMonth() });
  const [pos, setPos] = useState<React.CSSProperties>({});
  useEffect(() => { if (open) setView({ y: sel?.y ?? today.getFullYear(), m: sel?.m ?? today.getMonth() }); }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  useLayoutEffect(() => {
    if (!open) return;
    const place = () => {
      const a = btn.current?.getBoundingClientRect(); if (!a) return;
      const w = 288, h = panel.current?.offsetHeight ?? 340;
      const below = window.innerHeight - a.bottom - 8 >= h;
      const left = Math.max(8, Math.min(a.left, window.innerWidth - w - 8));
      setPos(below ? { left, top: a.bottom + 6, transformOrigin: `${a.left - left + 20}px 0` } : { left, bottom: window.innerHeight - a.top + 6, transformOrigin: `${a.left - left + 20}px 100%` });
    };
    place(); window.addEventListener('resize', place); window.addEventListener('scroll', place, true);
    return () => { window.removeEventListener('resize', place); window.removeEventListener('scroll', place, true); };
  }, [open, view.m]);
  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => { const el = e.target as Node; if (panel.current?.contains(el) || btn.current?.contains(el)) return; setOpen(false); };
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); setOpen(false); btn.current?.focus(); } };
    window.addEventListener('mousedown', down); window.addEventListener('keydown', key, true);
    return () => { window.removeEventListener('mousedown', down); window.removeEventListener('keydown', key, true); };
  }, [open]);

  const first = new Date(view.y, view.m, 1).getDay(); // Sunday = 0
  const lead = (first + 6) % 7; // weeks start on Monday
  const days = new Date(view.y, view.m + 1, 0).getDate();
  const cells: (number | null)[] = [...Array(lead).fill(null), ...Array.from({ length: days }, (_, i) => i + 1)];
  const off = (v: string) => (min && v < min) || (max && v > max);
  const step = (n: number) => setView((s) => { const t = s.m + n; return { y: s.y + Math.floor(t / 12), m: ((t % 12) + 12) % 12 }; });
  const pick = (v: string) => { onChange(v); setOpen(false); btn.current?.focus(); };
  const todayIso = iso(today.getFullYear(), today.getMonth(), today.getDate());

  return (
    <>
      <button ref={btn} type="button" aria-label={label} aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen((o) => !o)}
        className={cn('input flex items-center gap-2 text-left', !value && 'text-muted', className)}>
        <CalendarDays size={14} className="shrink-0 text-muted" /><span className="min-w-0 flex-1 truncate">{value ? nice(value) || value : placeholder}</span>
        {value && <span role="button" aria-label="Clear date" tabIndex={-1} className="grid h-5 w-5 shrink-0 place-items-center rounded-full hover:bg-hover" onClick={(e) => { e.stopPropagation(); onChange(''); }}><X size={12} /></span>}
      </button>
      {open && createPortal(
        <div ref={panel} role="dialog" aria-label="Calendar" className="bt-menu fixed z-[80] w-72 p-3 text-sm" style={pos}>
          <div className="mb-2 flex items-center gap-1">
            <button type="button" className="btn btn-ghost !p-1.5" aria-label="Previous month" onClick={() => step(-1)}><ChevronLeft size={16} /></button>
            <div className="flex flex-1 items-center justify-center gap-1.5 font-semibold">
              <span>{MONTHS[view.m]}</span>
              <input aria-label="Year" type="number" className="w-[4.2rem] rounded-theme border border-transparent bg-transparent px-1 text-center font-semibold tabular-nums hover:border-line focus:border-accent focus:outline-none [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none" value={view.y}
                onChange={(e) => { const y = Number(e.target.value); if (y >= 1 && y <= 9999) setView((s) => ({ ...s, y })); }} />
            </div>
            <button type="button" className="btn btn-ghost !p-1.5" aria-label="Next month" onClick={() => step(1)}><ChevronRight size={16} /></button>
          </div>
          <div className="grid grid-cols-7 gap-0.5 text-center text-xs text-muted">{['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'].map((d) => <span key={d} className="py-1">{d}</span>)}</div>
          <div className="grid grid-cols-7 gap-0.5">
            {cells.map((d, i) => {
              if (d === null) return <span key={`b${i}`} />;
              const v = iso(view.y, view.m, d), chosen = v === value, disabled = !!off(v);
              return <button key={v} type="button" disabled={disabled} onClick={() => pick(v)} aria-pressed={chosen}
                className={cn('grid h-9 place-items-center rounded-full tabular-nums transition-colors', chosen ? 'bg-accent font-semibold text-accent-fg' : 'hover:bg-hover', v === todayIso && !chosen && 'ring-1 ring-accent/70', disabled && 'opacity-30')}>{d}</button>;
            })}
          </div>
          <div className="mt-2 flex items-center justify-between border-t border-line pt-2">
            <button type="button" className="btn btn-ghost !py-1 text-xs" onClick={() => { onChange(''); setOpen(false); }}>Clear</button>
            <button type="button" className="btn btn-ghost !py-1 text-xs" disabled={!!off(todayIso)} onClick={() => pick(todayIso)}>Today</button>
          </div>
        </div>, document.body)}
    </>
  );
}
