import { Disc3, User } from 'lucide-react';
import { useLibrary } from '../lib/derive.ts';
import { useFileUrl } from '../lib/files.ts';
import { defaultImage } from '../lib/profile.ts';
import { cn } from '../lib/cn.ts';
import { useStaticRender } from '../lib/staticRender.ts';

/** Deterministic gradient so cover-less items still look distinct and stable. */
function gradient(seed: string) {
  let h = 0;
  for (let i = 0; i < seed.length; i++) h = (h * 31 + seed.charCodeAt(i)) >>> 0;
  return `linear-gradient(135deg, hsl(${h % 360} 45% 38%), hsl(${(h * 7) % 360} 50% 22%))`;
}

export function Cover({ hash, seed, kind = 'album', className, radius, framed = false, children }: { /** only a cover that sits right against a rounded container (a list row) gets the bridging frame */ framed?: boolean; hash: string | null | undefined; seed: string; kind?: 'album' | 'artist'; className?: string; /** a corner radius of its own (the phone player bar's cover follows the bar's roundness) */ radius?: string; /** layers that must follow the cover's own shape (a play or preview shade): they are clipped by the cover, so they can never miss a corner */ children?: React.ReactNode }) {
  const Icon = kind === 'artist' ? User : Disc3;
  const fallback = defaultImage(useLibrary(), kind === 'artist' ? 'defaultArtistImage' : 'defaultAlbumCover');
  const url = useFileUrl(hash || fallback);
  const still = useStaticRender(); // the copy that becomes a picture must load every image now, not when scrolled near
  // One element: an almost square picture (a slight rounding that never cuts the artwork), the same in every look. The old frame
  // around the picture is gone (owner, 14 Dec: "the great parent object removal"); rows and tiles that hold a cover follow its
  // rounding instead (index.css, --cover-r). `framed` is kept for callers and ignored. Artists stay one round picture.
  void framed;
  const round = kind === 'artist';
  return (
    <div data-kind={kind} className={cn('bt-cover relative aspect-square overflow-hidden bg-raised', round && 'rounded-full', className)}
      style={{ ...(round ? null : { borderRadius: radius ?? 'var(--cover-r)' }), ...(url ? null : { backgroundImage: gradient(seed) }) }}>
      {url
        ? <img src={url} alt="" loading={still ? 'eager' : 'lazy'} className="h-full w-full object-cover" />
        : <Icon className="absolute inset-0 m-auto h-1/3 w-1/3 text-white/40" strokeWidth={1.25} />}
      {children}
    </div>
  );
}
