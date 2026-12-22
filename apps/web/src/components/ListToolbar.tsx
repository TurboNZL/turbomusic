import type { ReactNode } from 'react';
import { ArrowDown, ArrowUp, LayoutGrid, List, Search } from 'lucide-react';
import { FilterBar } from './FilterBar.tsx';
import { Select } from './Select.tsx';
import { cn } from '../lib/cn.ts';
import type { Chip, FilterScope } from '../lib/filters.ts';
import type { SortOption } from '../lib/listSort.ts';
import type { ViewMode } from '../lib/pageState.ts';
import type { SortDir } from '../lib/trackSort.ts';

/**
 * The one row every list page (Tracks, Albums, Artists, Eras, Singles) puts under its title: the search box with its filter
 * chips, then Sort (column + direction) and the Covers/List switch, all on the same line so they line up from page to page.
 */
export function ListToolbar<K extends string>({ actions, scope, chips, onChips, text, onText, placeholder, sorts, sort, dir, onSort, onFlip, view, onView, views = ['grid', 'list'] }: {
  scope: FilterScope; chips: Chip[]; onChips: (c: Chip[]) => void; text: string; onText: (t: string) => void; placeholder?: string;
  sorts: SortOption<K>[]; sort: K; dir: SortDir; onSort: (k: K) => void; onFlip: () => void;
  view: ViewMode; onView: (v: ViewMode) => void; views?: ViewMode[];
  /** the page's own buttons (play, shuffle, new…): they sit on this row, after the search box, so the title row stays a title */
  actions?: ReactNode;
}) {
  return (
    <div className="mb-5 flex flex-wrap items-center gap-2" role="toolbar" aria-label="Search, sort and view">
      <FilterBar scope={scope} chips={chips} onChips={onChips} text={text} onText={onText} placeholder={placeholder} />
      <div className="flex items-center gap-2 max-sm:-mx-1 max-sm:w-full max-sm:flex-nowrap max-sm:overflow-x-auto max-sm:px-1 max-sm:pb-1 sm:flex-nowrap [&>*]:shrink-0">
        {actions && <div className="flex items-center gap-2 max-sm:order-last sm:contents [&_.btn]:!h-8 [&_.btn]:!min-h-0 [&_.btn]:!py-0">{actions}</div>}
        <SortControl sorts={sorts} sort={sort} dir={dir} onSort={onSort} onFlip={onFlip} />
        {views.length > 1 && <ViewToggle view={view} onView={onView} />}
      </div>
    </div>
  );
}

/** Covers / List, as one small joined control. */
export function ViewToggle({ view, onView }: { view: ViewMode; onView: (v: ViewMode) => void }) {
  return (
    <div className="bt-btngroup flex gap-px" role="group" aria-label="View">
      <button type="button" className={cn('btn !h-8 !min-h-0 !rounded-r-none transition-[padding] duration-200', view === 'grid' ? 'btn-accent !px-2.5' : '!px-2.5')} aria-pressed={view === 'grid'} onClick={() => onView('grid')} title="Covers"><LayoutGrid size={15} /></button>
      <button type="button" className={cn('btn !h-8 !min-h-0 !rounded-l-none transition-[padding] duration-200', view === 'list' ? 'btn-accent !px-2.5' : '!px-2.5')} aria-pressed={view === 'list'} onClick={() => onView('list')} title="List"><List size={15} /></button>
    </div>
  );
}

/** The same row for pages whose things have no filter chips (playlists, notes): search box, page buttons, Sort + direction, all on one line like the others. */
export function PlainToolbar<K extends string>({ actions, text, onText, placeholder, sorts, sort, dir, onSort, onFlip, view, onView }: {
  view?: ViewMode; onView?: (v: ViewMode) => void;
  text: string; onText: (t: string) => void; placeholder: string; sorts: SortOption<K>[]; sort: K; dir: SortDir; onSort: (k: K) => void; onFlip: () => void; actions?: ReactNode;
}) {
  return (
    <div className="mb-5 flex flex-wrap items-center gap-2" role="toolbar" aria-label="Search and sort">
      <label className="relative min-w-0 flex-1 max-sm:basis-full sm:min-w-[12rem]"><Search size={15} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted" />
        <input className="input !h-9 !min-h-0 !pl-9" type="search" aria-label={placeholder} placeholder={placeholder} value={text} onChange={(e) => onText(e.target.value)} /></label>
      <div className="flex items-center gap-2 max-sm:-mx-1 max-sm:w-full max-sm:flex-nowrap max-sm:overflow-x-auto max-sm:px-1 max-sm:pb-1 sm:flex-nowrap [&>*]:shrink-0">
        {actions && <div className="flex items-center gap-2 max-sm:order-last sm:contents [&_.btn]:!h-8 [&_.btn]:!min-h-0 [&_.btn]:!py-0">{actions}</div>}
        <SortControl sorts={sorts} sort={sort} dir={dir} onSort={onSort} onFlip={onFlip} />
        {view && onView && <ViewToggle view={view} onView={onView} />}
      </div>
    </div>
  );
}

/** Sort by + direction as ONE small control: the category (no "Sort:" prefix, it would only take the room) joined to the direction arrow. */
function SortControl<K extends string>({ sorts, sort, dir, onSort, onFlip }: { sorts: SortOption<K>[]; sort: K; dir: SortDir; onSort: (k: K) => void; onFlip: () => void }) {
  return (
    <div className="bt-btngroup bt-sortctl flex items-stretch gap-px" role="group" aria-label="Sort">
      <Select className="bt-sortsel !h-8 !min-h-0 !w-auto min-w-[6.5rem] !rounded-r-none !py-0 !text-xs" aria-label="Sort by" value={sort} onChange={(v) => v !== sort && onSort(v as K)} options={sorts.map((o) => ({ value: o.value, label: o.label }))} />
      <button type="button" className="btn !h-8 !min-h-0 !rounded-l-none !px-2" onClick={onFlip} aria-label={dir === 'asc' ? 'Ascending: switch to descending' : 'Descending: switch to ascending'} title={dir === 'asc' ? 'Ascending' : 'Descending'}>
        {dir === 'asc' ? <ArrowUp size={15} /> : <ArrowDown size={15} />}
      </button>
    </div>
  );
}
