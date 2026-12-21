import type { ReactNode } from 'react';
import { MoreHorizontal, Play } from 'lucide-react';
import { Link } from 'react-router-dom';
import { Cover } from './Cover.tsx';
import { cn } from '../lib/cn.ts';
import { useSelection } from '../lib/useSelection.ts';
import { EntitySelectionBar } from './SelectionBar.tsx';

export interface EntityRow { id: string; to: string; cover: string | null | undefined; seed: string; title: string; sub?: ReactNode; meta?: ReactNode; kind?: 'artist'; menu?: (e: React.MouseEvent) => void }
/** `play`: the row's position number turns into a Play button on hover (it plays the row's songs) */

/**
 * The compact "List" view of Albums, Artists and Eras: one line per item with a small cover, the way Tracks reads.
 * Shift- or Ctrl-click a row to select instead of opening it (once something is selected a plain click toggles); the bar then
 * plays or queues their songs (`trackIdsOf`) and can hide them (`hide`).
 */
export function EntityList({ rows, allIds, trackIdsOf, hide, play }: { play?: (id: string) => void; rows: EntityRow[]; /** every id of the list (rows may be drawn in parts), so a Shift range can span them */ allIds?: string[]; trackIdsOf?: (id: string) => string[]; hide?: { hidden: (id: string) => boolean; set: (id: string, v: boolean) => void } }) {
  const sel = useSelection(allIds ?? rows.map((r) => r.id));
  const selectable = !!trackIdsOf;
  return (
    // the same rows as the Singles tab's list (TrackTable with covers): row padding, gaps, a 40 px cover that is the play button, the dividers (owner: entity tab parity)
    <div className="card overflow-hidden">
     <div className="divide-y divide-line/50 [container-type:inline-size]">
      {rows.map((r, n) => (
        <Link key={r.id} to={r.to} data-selected={sel.has(r.id) || undefined} className={cn('bt-row group flex items-center gap-2 px-2 sm:gap-3 sm:px-3')} style={{ paddingBlock: 'var(--row-y)' }} onContextMenu={r.menu}
          onMouseDown={(e) => { if (selectable && e.shiftKey) e.preventDefault(); }}
          onClick={(e) => { if (selectable && (e.shiftKey || e.ctrlKey || e.metaKey || sel.size > 0)) { e.preventDefault(); sel.click(r.id, e); } }}>
<div className="relative w-10 shrink-0">
            <Cover kind={r.kind} hash={r.cover} seed={r.seed} className="w-full" />
            {play && <button type="button" data-keepsel aria-label={`Play ${r.title}`} className="absolute inset-0 flex items-center justify-center rounded-[inherit] bg-black/45 text-white opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100"
              onClick={(e) => { e.preventDefault(); e.stopPropagation(); play(r.id); }}><Play size={16} fill="currentColor" /></button>}
          </div>
          <div className="min-w-0 flex-1"><div className="truncate text-sm font-medium">{r.title}</div>{r.sub && <div className="truncate text-xs text-muted">{r.sub}</div>}</div>
          {r.meta && <div className="shrink-0 text-right text-xs tabular-nums text-muted">{r.meta}</div>}
          {r.menu && <button type="button" data-keepsel aria-label={`More for ${r.title}`} className="btn btn-ghost !px-1.5 !py-1" onClick={(e) => { e.preventDefault(); e.stopPropagation(); r.menu!(e); }}><MoreHorizontal size={16} /></button>}
        </Link>))}
     </div>
      {selectable && <EntitySelectionBar sel={sel} total={allIds?.length ?? rows.length} trackIdsOf={trackIdsOf!} hide={hide} />}
    </div>
  );
}
