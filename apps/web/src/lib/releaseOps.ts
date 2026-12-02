import type { AlbumData, ReleaseData } from '@turbomusic/core';
import type { Library } from './library.ts';
import { insertNewTracks } from './albumMerge.ts';

type Rel = Library['releases'][number];
const uniq = <T,>(xs: T[]) => [...new Set(xs)];

/** The date a new release of an album should start with: the default release's, else the earliest date any release has. Null when none has one. */
export function siblingDate(releases: Pick<Rel, 'id' | 'releaseDate'>[], defaultReleaseId?: string | null, exceptId?: string): string | null {
  const others = releases.filter((r) => r.id !== exceptId && r.releaseDate);
  return others.find((r) => r.id === defaultReleaseId)?.releaseDate ?? [...others].map((r) => r.releaseDate!).sort()[0] ?? null;
}

/**
 * What to ask the date services about a release. A release of ONE song is looked up like a single (the song's title by its lead
 * artist); a longer one by its album title and lead artist. `tracks` is the release's tracklist (ids that no longer exist are ignored).
 */
export function releaseDateQuery(lib: Library, r: Pick<Rel, 'albumId' | 'trackIds'>): { album: string; artist: string; single: boolean } {
  const album = lib.albumById.get(r.albumId);
  const live = r.trackIds.map((id) => lib.trackById.get(id)).filter((t): t is NonNullable<typeof t> => !!t);
  if (live.length === 1) return { album: live[0].title, artist: live[0].leads[0]?.name ?? live[0].artistName, single: true };
  return { album: album?.title ?? '', artist: album?.leads[0]?.name ?? album?.artistName ?? '', single: false };
}

export interface ReleaseMergePlan {
  /** what the surviving release becomes */
  keepPatch: { trackIds: string[]; releaseDate: string | null; cover: string | null; tags: string[] };
  /** pool and default-release changes of the album */
  albumPatch: Partial<Pick<AlbumData, 'covers' | 'defaultReleaseId'>>;
  removeId: string;
  summary: string[];
}

/**
 * Folds release `dropId` into release `keepId` of the same album: the survivor keeps its title, and takes the other's date, cover and
 * tags where it has none; its tracklist gains the tracks only the other had (each placed after the closest earlier track they share).
 * The dropped release's cover stays in the album's pool; if it was the default, the survivor is now. Pure; tested.
 */
export function planMergeReleases(lib: Library, keepId: string, dropId: string): ReleaseMergePlan | null {
  const keep = lib.releases.find((r) => r.id === keepId), drop = lib.releases.find((r) => r.id === dropId);
  if (!keep || !drop || keep.id === drop.id || keep.albumId !== drop.albumId) return null;
  const album = lib.albumById.get(keep.albumId);
  if (!album) return null;
  const have = new Set(keep.trackIds);
  const trackIds = insertNewTracks(keep.trackIds, drop.trackIds.map((id) => (have.has(id) ? { trackId: id, include: true } : { trackId: null, newId: id, include: true })));
  const added = trackIds.length - keep.trackIds.length;
  const pool = (album as { covers?: string[] }).covers ?? [];
  const droppedCover = drop.cover && drop.cover !== keep.cover && !pool.includes(drop.cover) ? drop.cover : null;
  const wasDefault = album.defaultReleaseId === drop.id;
  const summary: string[] = [];
  if (added) summary.push(`${added} track${added === 1 ? '' : 's'} only “${drop.title}” had are added`);
  if (!keep.releaseDate && drop.releaseDate) summary.push(`takes its date, ${drop.releaseDate}`);
  if (!keep.cover && drop.cover) summary.push('takes its cover');
  else if (droppedCover) summary.push('its cover stays available in the album’s pictures');
  if (wasDefault) summary.push('becomes the album’s default release');
  return {
    keepPatch: { trackIds, releaseDate: keep.releaseDate ?? drop.releaseDate ?? null, cover: keep.cover ?? drop.cover ?? null, tags: uniq([...(keep.tags ?? []), ...(drop.tags ?? [])]) },
    albumPatch: { ...(droppedCover ? { covers: [...pool, droppedCover] } : {}), ...(wasDefault ? { defaultReleaseId: keep.id } : {}) },
    removeId: drop.id, summary,
  };
}

/** The tracklist of an existing release after an imported edition is folded into it: the imported order decides where new tracks land. */
export function foldIntoRelease(existing: string[], imported: { trackId: string | null; newId?: string }[]): string[] {
  const have = new Set(existing);
  return insertNewTracks(existing, imported.map((r) => (r.trackId && have.has(r.trackId) ? { trackId: r.trackId, include: true } : { trackId: null, newId: r.trackId ?? r.newId, include: true })));
}

/** All the tags in use on any release, most used first (suggestions for the tag box). */
export function allReleaseTags(releases: { tags?: string[] }[]): string[] {
  const n = new Map<string, number>();
  for (const r of releases) for (const t of r.tags ?? []) n.set(t, (n.get(t) ?? 0) + 1);
  return [...n.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([t]) => t);
}

export type { ReleaseData };

export interface MoveReleasePlan {
  /** the new album (its credits and genres are the old album's, its cover the release's) */
  album: AlbumData;
  /** what the release becomes: it belongs to the new album and is its default */
  releasePatch: Partial<ReleaseData>;
  /** each song of the release: its album links after the move */
  trackPatches: { id: string; albums: { albumId: string; order: number }[] }[];
  /** changes to the album the release left (its track order loses songs that left, its default moves on) */
  oldAlbumPatch: Partial<AlbumData>;
  /** the old album has no release left */
  leavesEmpty: boolean;
  moved: number;
  /** songs that stay on the old album too, because another of its releases holds them */
  shared: number;
}

/**
 * Takes one release out of its album and gives it an album of its own (a deluxe edition that was really a separate project, a vault
 * release that deserves its own page). A song only this release holds leaves the old album; one that another release of the old
 * album holds stays there too and is listed on both. Pure; tested.
 */
export function planMoveReleaseToNewAlbum(
  lib: Library, releaseId: string, newAlbumId: string, title: string,
  rawTrack: (id: string) => { albums?: { albumId: string; order: number }[] } | undefined, rawAlbum: AlbumData,
): MoveReleasePlan | null {
  const rel = lib.releases.find((r) => r.id === releaseId) ?? lib.singleReleases.find((r) => r.id === releaseId);
  const old = lib.albumById.get(rel?.albumId ?? '');
  if (!rel || !old) return null;
  const others = [...lib.releases, ...lib.singleReleases].filter((r) => r.albumId === old.id && r.id !== rel.id);
  const keptElsewhere = new Set(others.flatMap((r) => r.trackIds));
  const ids = rel.trackIds.filter((id) => lib.trackById.has(id));
  const trackPatches: MoveReleasePlan['trackPatches'] = [];
  let shared = 0;
  ids.forEach((id, i) => {
    const links = rawTrack(id)?.albums ?? [];
    const stays = keptElsewhere.has(id);
    if (stays) shared++;
    const rest = stays ? links : links.filter((l) => l.albumId !== old.id);
    // the new album's link goes first when the song leaves the old one (it is the song's album), else after the links it keeps
    const next = stays ? [...links.filter((l) => l.albumId !== newAlbumId), { albumId: newAlbumId, order: i }] : [{ albumId: newAlbumId, order: i }, ...rest.filter((l) => l.albumId !== newAlbumId)];
    trackPatches.push({ id, albums: next });
  });
  const leaving = new Set(ids.filter((id) => !keptElsewhere.has(id)));
  const order = (rawAlbum.trackOrder ?? []).filter((id) => !leaving.has(id));
  const wasDefault = old.defaultReleaseId === rel.id;
  const nextDefault = others.filter((r) => !(r as { single?: boolean }).single).sort((a, b) => b.trackIds.length - a.trackIds.length)[0];
  const oldAlbumPatch: Partial<AlbumData> = {
    ...(rawAlbum.trackOrder?.length ? { trackOrder: order } : {}),
    ...(wasDefault ? { defaultReleaseId: nextDefault?.id ?? null } : {}),
  };
  const album: AlbumData = {
    ...rawAlbum, title, cover: rel.cover ?? null, covers: rel.cover ? [rel.cover] : [], coverPicked: undefined, defaultReleaseId: releaseId,
    trackOrder: ids, eraId: null, ...((rel as { vault?: boolean }).vault ? { vault: true } : {}),
  } as AlbumData;
  delete (album as { hidden?: boolean }).hidden; delete (album as { complete?: boolean }).complete; delete (album as { noYoutube?: boolean }).noYoutube;
  return {
    album, releasePatch: { albumId: newAlbumId, single: undefined, title: '' },
    trackPatches, oldAlbumPatch, leavesEmpty: others.length === 0, moved: ids.length - shared, shared,
  };
}
