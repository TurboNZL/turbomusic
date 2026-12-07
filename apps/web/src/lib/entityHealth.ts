import type { Library } from './derive.ts';
import { applyIgnores, computeHealth, healthIgnored, type HealthCheck, type HealthItem } from './health.ts';
import { playlistTrackIds } from './playlists.ts';

export type CheckupKind = 'album' | 'artist' | 'track' | 'playlist' | 'era';
export interface Scope { tracks: Set<string>; albums: Set<string>; releases: Set<string>; artists: Set<string> }
export interface CheckRow { id: string; title: string; ok: boolean; items: HealthItem[]; check: HealthCheck }
export interface Checkup { name: string; rows: CheckRow[]; passing: number; total: number; scope: Scope }

/** Everything that belongs to one thing: its songs, albums, releases and the artists credited on them. */
export function scopeOf(lib: Library, kind: CheckupKind, id: string): { name: string; scope: Scope } | null {
  const scope: Scope = { tracks: new Set(), albums: new Set(), releases: new Set(), artists: new Set() };
  const addTrack = (tid: string) => { const t = lib.trackById.get(tid); if (!t) return; scope.tracks.add(tid); t.leads.forEach((l) => scope.artists.add(l.id)); };
  const addAlbum = (aid: string) => { const a = lib.albumById.get(aid); if (!a) return; scope.albums.add(aid); a.leads.forEach((l) => scope.artists.add(l.id)); a.trackIds.forEach(addTrack); lib.releases.filter((r) => r.albumId === aid).forEach((r) => scope.releases.add(r.id)); };
  if (kind === 'album') { const a = lib.albumById.get(id); if (!a) return null; addAlbum(id); return { name: a.title, scope }; }
  if (kind === 'track') { const t = lib.trackById.get(id); if (!t) return null; addTrack(id); return { name: t.title, scope }; }
  if (kind === 'artist') {
    const a = lib.artistById.get(id); if (!a) return null;
    scope.artists.add(id);
    lib.albums.filter((x) => x.leads.some((l) => l.id === id)).forEach((x) => addAlbum(x.id));
    lib.tracks.filter((t) => t.leads.some((l) => l.id === id)).forEach((t) => addTrack(t.id));
    return { name: a.name, scope };
  }
  if (kind === 'era') {
    const e = lib.eraById.get(id); if (!e) return null;
    e.albumIds.forEach(addAlbum); e.trackIds.forEach(addTrack);
    return { name: e.name, scope };
  }
  const p = lib.playlists.find((x) => x.id === id); if (!p) return null;
  playlistTrackIds(lib, p).forEach(addTrack);
  return { name: p.name, scope };
}

const mine = (i: HealthItem, s: Scope) => i.kind === 'track' ? s.tracks.has(i.id) : i.kind === 'album' || i.kind === 'album-source' ? s.albums.has(i.id) : i.kind === 'release' ? s.releases.has(i.id) : i.kind === 'artist' ? s.artists.has(i.id) : false;

/**
 * An at-a-glance health check of one thing: the library's own checks (the Health page's), each narrowed to what belongs to it, so an album
 * shows at once whether it has audio, links, a date, a cover and credits. Checks about the library as a whole (unused genres, ...) are left out,
 * and anything you chose to ignore on the Health page stays ignored here.
 */
export function entityCheckup(lib: Library, kind: CheckupKind, id: string): Checkup | null {
  const found = scopeOf(lib, kind, id);
  if (!found) return null;
  const { name, scope } = found;
  const checks = applyIgnores(computeHealth(lib), healthIgnored(lib));
  // the checks that are about a thing's own songs, albums, releases and artists; what concerns only the library as a whole (unused genres, roles and
  // note categories, the list of albums waiting for a link) is not part of a single thing's check-up
  const NEEDS: Record<string, 'tracks' | 'albums' | 'artists'> = {
    'no-lead': 'tracks', 'title-features': 'tracks', 'length-mismatch': 'tracks', 'dead-links': 'tracks', 'no-audio': 'tracks', 'no-source': 'tracks',
    'no-youtube': 'tracks', 'no-spotify': 'tracks', 'single-no-date': 'tracks', 'no-genre': 'tracks', 'low-quality': 'tracks', duplicates: 'tracks',
    'release-no-date': 'albums', 'album-no-genre': 'albums', 'album-no-cover': 'albums', 'album-empty': 'albums', 'artist-no-image': 'artists',
  };
  const rows: CheckRow[] = checks.filter((c) => NEEDS[c.id] && scope[NEEDS[c.id]].size > 0)
    .map((c) => { const items = c.items.filter((i) => mine(i, scope)); return { id: c.id, title: c.title, items, check: c, ok: items.length === 0 }; });
  return { name, rows, passing: rows.filter((r) => r.ok).length, total: rows.length, scope };
}
