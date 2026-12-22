import type { HTMLAttributes, ReactNode } from 'react';
import { Link } from 'react-router-dom';
import { Play } from 'lucide-react';
import { Cover } from './Cover.tsx';
import { cn } from '../lib/cn.ts';

/**
 * THE row of every list in the app (Albums, Artists, Eras, Tracks, Singles, Search, a playlist, the queue...): one place that sets the row's
 * height, gaps, cover, columns and hover, so the lists cannot drift apart. A list only chooses what goes in the slots:
 * `lead` (a number or a cover that plays), the title block (`children`), `cols` (the quiet columns), `actions` (hover buttons, the menu)
 * and `trailing` (the rating, anything at the very end). Give `to` to make the whole row a link.
 */
export function ListRow({ to, covers = true, current, selected, lead, children, cols, actions, trailing, className, style, ...rest }: Omit<HTMLAttributes<HTMLElement>, 'children'> & {
  to?: string; covers?: boolean; current?: boolean; selected?: boolean; lead?: ReactNode; children: ReactNode; cols?: ReactNode; actions?: ReactNode; trailing?: ReactNode;
}) {
  const props = {
    ...rest,
    'data-selected': selected || undefined,
    className: cn('bt-row group flex items-center gap-2 px-2 sm:gap-3 sm:px-3', covers && 'hover:bg-raised/60', current && 'bt-row-current', className),
    style: { paddingBlock: covers ? '0.5rem' : 'var(--row-y)', ...style },
  };
  const body = <>
    {lead}
    <div className="min-w-0 flex-1">{children}</div>
    {cols}
    {actions}
    {trailing}
  </>;
  return to ? <Link to={to} {...(props as object)}>{body}</Link> : <div {...props}>{body}</div>;
}

/** The cover as the play button: the Play glyph shows over it on hover or focus (a tap on a phone plays). */
export function CoverPlay({ hash, seed, kind, label, onPlay, disabled, framed = true, art }: { art?: ReactNode; hash: string | null | undefined; seed: string; kind?: 'artist'; label: string; onPlay?: () => void; disabled?: boolean; framed?: boolean }) {
  const can = !!onPlay && !disabled;
  return (
    <button type="button" data-keepsel className="relative block w-11 shrink-0 overflow-hidden leading-none disabled:cursor-not-allowed" style={{ borderRadius: kind === 'artist' ? '9999px' : 'var(--cover-r)' }}
      disabled={!onPlay ? undefined : disabled} tabIndex={onPlay ? 0 : -1} aria-label={can ? `Play ${label}` : label} title={can ? 'Play' : disabled ? 'No audio file yet' : undefined}
      onClick={(e) => { if (!onPlay) return; e.preventDefault(); e.stopPropagation(); onPlay(); }}>
      {art ?? <Cover kind={kind} hash={hash} seed={seed} className="w-full" framed={framed} />}
      {can && <span className="absolute inset-0 grid place-items-center bg-black/45 text-white opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100"><Play size={16} fill="currentColor" /></span>}
    </button>
  );
}
