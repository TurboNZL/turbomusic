import type { Library } from './derive.ts';

type Album = Library['albums'][number];

const time = (d: string | null | undefined) => { const t = d ? Date.parse(d.length === 4 ? `${d}-07-01` : d) : NaN; return Number.isNaN(t) ? null : t; };

/**
 * Albums a single probably belongs on: ones that share a lead artist with it, nearest in time to its release date first (undated albums last).
 * Albums the song is already on are left out. At most `limit`.
 */
export function suggestAlbums(lib: Library, track: { id: string; leads: { id: string }[]; releaseDate: string | null; albumId?: string | null }, limit = 5): Album[] {
  const leads = new Set(track.leads.map((l) => l.id));
  if (!leads.size) return [];
  const mine = time(track.releaseDate);
  const scored = lib.albums
    .filter((a) => a.leads.some((l) => leads.has(l.id)) && !a.trackIds.includes(track.id))
    .map((a) => {
      const at = time(a.releaseDate);
      return { a, gap: mine != null && at != null ? Math.abs(at - mine) : Number.POSITIVE_INFINITY };
    });
  scored.sort((x, y) => (x.gap === y.gap ? x.a.title.localeCompare(y.a.title) : x.gap - y.gap));
  return scored.slice(0, limit).map((s) => s.a);
}
