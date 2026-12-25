import type { Library, Track } from './library.ts';
import { albumSubject, artistSubject, eraSubject, matchesAll, splitTyped, trackSubject, type Chip } from './filters.ts';
import { chipsApply } from './searchUrl.ts';

/** Oldest first, undated last. */
const byDate = <T extends { releaseDate?: string | null }>(xs: T[]) => [...xs].sort((a, b) => (a.releaseDate ? (b.releaseDate ? a.releaseDate.localeCompare(b.releaseDate) : -1) : b.releaseDate ? 1 : 0));

export interface SearchResults { artists: Library['artists'] | null; albums: Library['albums'] | null; singles: Track[] | null; tracks: Track[] | null; eras: Library['eras'] | null }

/** What the search words and chips find, per kind; null = one of the chips means nothing for that kind. */
export function runSearch(lib: Library, q: string, chips: Chip[]): SearchResults {
  const needle = (splitTyped(q) ? '' : q).trim().toLowerCase();
  const has = (s: string) => !needle || s.toLowerCase().includes(needle);
  const ok = (k: keyof SearchResults) => chipsApply(chips, k);
  return {
    artists: ok('artists') ? lib.artists.filter((a) => has([a.name, ...(a.aliases ?? [])].join(' ')) && matchesAll(chips, artistSubject(lib, a.id))).sort((a, b) => a.name.localeCompare(b.name)) : null,
    albums: ok('albums') ? (() => {
      const found = lib.albums.filter((a) => has(`${a.title} ${a.artistName}`) && matchesAll(chips, albumSubject(lib, a)));
      // hidden albums only turn up when nothing else matches
      const shown = found.filter((a) => !(a as { hidden?: boolean }).hidden);
      return byDate(shown.length ? shown : found);
    })() : null,
    singles: ok('singles') ? byDate(lib.singles.filter((t) => has(`${t.title} ${t.aliases.join(' ')} ${t.artistName}`) && matchesAll(chips, trackSubject(lib, t)))) : null,
    tracks: ok('tracks') ? lib.tracks.filter((t) => has(`${t.title} ${t.aliases.join(' ')} ${t.artistName} ${t.albumTitle ?? ''}`) && matchesAll(chips, trackSubject(lib, t))).sort((a, b) => b.effectiveRating - a.effectiveRating) : null,
    eras: ok('eras') ? lib.eras.filter((e) => has(e.name) && matchesAll(chips, eraSubject(lib, e))).sort((a, b) => a.name.localeCompare(b.name)) : null,
  };
}
