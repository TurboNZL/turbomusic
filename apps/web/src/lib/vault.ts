import type { Library } from './library.ts';

/** What counts as "from the vault" (unreleased, leaked or otherwise unofficial): an album marked so or whose every release is, a single marked so, and songs only vault releases hold. */
export interface Vault { albums: Set<string>; tracks: Set<string> }

const cache = new WeakMap<Library, Vault>();

export function vaultOf(lib: Library): Vault {
  const hit = cache.get(lib);
  if (hit) return hit;
  const flag = (x: unknown) => !!(x as { vault?: boolean }).vault;
  const albums = new Set<string>();
  for (const a of lib.albums) {
    const rs = lib.releases.filter((r) => r.albumId === a.id);
    if (flag(a) || (rs.length > 0 && rs.every(flag))) albums.add(a.id);
  }
  const tracks = new Set<string>();
  const releasesOf = new Map<string, boolean[]>();
  for (const r of [...lib.releases, ...lib.singleReleases]) for (const id of r.trackIds) releasesOf.set(id, [...(releasesOf.get(id) ?? []), flag(r)]);
  for (const t of lib.tracks) {
    const inReleases = releasesOf.get(t.id);
    if (flag(t) || (t.albumId != null && albums.has(t.albumId)) || (!!inReleases?.length && inReleases.every(Boolean))) tracks.add(t.id);
  }
  const out = { albums, tracks };
  cache.set(lib, out);
  return out;
}

/** "2016", "2016-2018" or "2016–2018" -> [from, to]; null when no year can be read. */
export function parseYears(text: string | null | undefined): [number, number] | null {
  const ys = (text ?? '').match(/\d{4}/g)?.map(Number);
  if (!ys?.length) return null;
  return [Math.min(...ys), Math.max(...ys)];
}

/** How a vault item's years read: "2016" or "2016–2018". */
export function yearsLabel(text: string | null | undefined): string {
  const y = parseYears(text);
  return !y ? '' : y[0] === y[1] ? String(y[0]) : `${y[0]}–${y[1]}`;
}

/** Orders vault items by the years they were made in (year to year); ones with no years follow, by their release date, then by title. `newestFirst` flips the dated ones. */
export function sortVault<T extends { vaultYears?: string; releaseDate?: string | null; title: string }>(xs: T[], newestFirst = false): T[] {
  const key = (x: T) => { const y = parseYears(x.vaultYears); return y ? y[0] * 10000 + y[1] : x.releaseDate ? Number(x.releaseDate.slice(0, 4)) * 10000 + Number(x.releaseDate.slice(0, 4)) : null; };
  return [...xs].sort((a, b) => { const ka = key(a), kb = key(b); if (ka == null || kb == null) return ka == null ? (kb == null ? a.title.localeCompare(b.title) : 1) : -1; return (newestFirst ? -1 : 1) * (ka - kb) || a.title.localeCompare(b.title); });
}
