import type { ReactNode } from 'react';
import type { Track } from '../lib/derive.ts';
import { Cover } from './Cover.tsx';

/**
 * The stage of every one-song ranking mode (Is it a 10?, Gut check): the song on screen is a full card, and the next ones are already lying behind it
 * (their real covers, a little smaller and higher, already loaded), so a swipe reveals the next song at once instead of a grey box. `children` is the live card.
 */
export function SingleDeck({ behind, children, small = false, fill = false }: { small?: boolean; /** as large as the box it is in allows (the Rank board) */ fill?: boolean; behind: Pick<Track, 'id' | 'cover' | 'title' | 'albumTitle'>[]; children: ReactNode }) {
  return (
    <div className={fill ? 'rk-single rk-single-fill relative mx-auto' : 'rk-single relative mx-auto aspect-[4/5] max-w-full'} style={fill ? undefined : { height: small ? '20rem' : 'min(46rem, calc(100dvh - 11rem))', marginTop: '1.75rem' }}>
      {behind.slice(0, 2).map((t, i) => (
        <div key={t.id} aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden rounded-theme border border-line/60 bg-surface"
          style={{ transform: `translateY(${-(i + 1) * 14}px) scale(${1 - (i + 1) * 0.05})`, transformOrigin: '50% 0%', opacity: 1 - i * 0.25, zIndex: -1 - i, filter: `brightness(${0.75 - i * 0.12})` }}>
          {/* the real cover, sharp and the size it will be (a blurred, enlarged copy made every swipe repaint a big blur, which lagged) */}
          <Cover hash={t.cover} seed={t.albumTitle ?? t.title} className="absolute inset-x-0 top-0 !h-auto !w-full" radius="0" />
        </div>))}
      <div className="absolute inset-0 [&>*]:h-full [&>*]:w-full">{children}</div>
    </div>
  );
}
