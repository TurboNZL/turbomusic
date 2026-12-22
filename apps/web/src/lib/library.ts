import { leadArtistId, leadArtistIds, hasLead, isFeatured } from './defaults.ts';
import { albumCover, coverPool } from './covers.ts';
import { albumStartElo, balancedRatings, fitPreferences, preferenceRatings, replayVotes, type AlbumData, type Credit, type ArtistData, type PlaylistData, type PlaybackRule, type ReleaseData, type SyncRecord, type TrackData, type VoteData, type GenreData, type GroupData, type NoteData, type ProfileData, type PlaybackLogData, type RoleCategoryData, type TimelineData, type EraData, type NoteCategoryData, type ReleaseNameData, type MemoryLogData } from '@turbomusic/core';

export type Row<T> = T & { id: string };

export interface Lead { id: string; name: string }

export interface Track extends Omit<Row<TrackData>, 'artistId'> {
  /** derived from the credits (first Lead artist); never stored */
  artistId: string;
  /** every Lead artist, for individual links */
  leads: Lead[];
  /** artists credited as "Featured artist" who are not leads: shown after the leads ("A feat. X") */
  featured: Lead[];
  /** the credits as stored on the track (a track that follows its album shows the album's credits in `credits`) */
  storedCredits: Credit[];
  elo: number; comparisons: number;
  /** thumbs up minus thumbs down this track has received */
  thumbs: number;
  /** the title this song carries on a particular album when that is not its own (album id -> title) */
  entryTitles: Record<string, string>;
  /** other names of the song (merged copies' titles) for search and matching */
  aliases: string[];
  /** the OTHER albums this song is listed on (the same recording on several albums), by name */
  alsoOn: { id: string; title: string }[];
  /** set on another recording of a song: the main version whose votes and rating it shares */
  versionOf: string | null;
  /** on a main version: the other recordings that share its votes */
  versions: string[];
  /** 0-10 from the votes (unfloored by comparisons); see effectiveRating */
  rating: number;
  /** what the UI should show as the rating (needs >=3 comparisons, else the manual initial rating) */
  effectiveRating: number;
  /** 1-based rank among 10-star tracks, else null */
  tenStarRank: number | null;
  artistName: string;
  albumId: string | null;
  albumTitle: string | null;
  /** the track's own cover, else its album's (a song a single left off the album's default release shows the single's cover) */
  cover: string | null;
  /** the cover of the single release this song has (what the Singles page and the album's Singles panel show), else the same as `cover` */
  singleCover: string | null;
  /** every era this track is in: its album's, plus its own for a single */
  eraIds: string[];
  /** when its album came out (default release's date), "YYYY", "YYYY-MM" or "YYYY-MM-DD"; null if unknown */
  releaseDate: string | null;
  allGenres: string[];
  /** a pre-release version tied to a released track (`title` ends in " [U]"); null = an ordinary track. Only valid links count. */
  preReleaseOf: string | null;
  /** on a released track: the pre-release versions tied to it (hidden from the lists, see `Library.preReleases`) */
  preReleaseIds: string[];
}

/** An era is a collection; these are what is in it, legacy single-era fields folded in. Albums' tracks are in it through their album. */
export type Era = Row<EraData> & { albumIds: string[]; trackIds: string[]; playlistIds: string[] };

export interface Library {
  /** every track that is its own entry: tied pre-releases are NOT here (they are in `preReleases`, and still in `trackById`) */
  tracks: Track[];
  preReleases: Track[];
  trackById: Map<string, Track>;
  artists: Row<ArtistData>[];
  artistById: Map<string, Row<ArtistData>>;
  eras: Era[];
  eraById: Map<string, Era>;
  /** tracks that are not on any album */
  singles: Track[];
  albums: (Omit<Row<AlbumData>, 'artistId'> & { artistId: string; leads: Lead[]; artistName: string; trackIds: string[]; rating: number | null; /** how much good music the album holds: Σ of each track's rating above 5.5 (see ratingStrength); what Rating sorts by */ strength: number; /** every era the album is in */ eraIds: string[]; /** the default release's date, else the earliest release date */ releaseDate: string | null; /** every image of the album: uploads, its picked cover and its releases' covers */ coverPool: string[] })[];
  albumById: Map<string, Library['albums'][number]>;
  /** `title` is the release's name, or the album's when it has none (`named` false) */
  releases: (Row<ReleaseData> & { named: boolean })[];
  /** releases marked as a single (one song, no name): not in `releases`, so album pages and release logic never see them */
  singleReleases: (Row<ReleaseData> & { named: boolean })[];
  releaseNames: Row<ReleaseNameData>[];
  playlists: Row<PlaylistData>[];
  genres: Row<GenreData>[];
  roles: Row<RoleCategoryData>[];
  timeline: Row<TimelineData>[];
  /** the notes (stored as `groups`): titled write-ups tied to one or more things */
  groups: Row<GroupData>[];
  noteCategories: Row<NoteCategoryData>[];
  /** the old per-entity notes, kept only so they can be migrated */
  legacyNotes: Row<NoteData>[];
  votes: Row<VoteData>[];
  /** how the albums ranked against each other (votes with `album: true`) */
  albumRank: Map<string, { elo: number; comparisons: number }>;
  logs: Row<PlaybackLogData>[];
  /** plays left out with "hide" in the history manager (kept, so they can come back) */
  hiddenLogs: Row<PlaybackLogData>[];
  /** when each memory was added (only memories added since this was recorded) */
  memoryLogs: Row<MemoryLogData>[];
  profile: Row<ProfileData> | null;
  rules: PlaybackRule[];
}

const live = <T,>(m: Map<string, SyncRecord> | undefined): Row<T>[] => {
  const out: Row<T>[] = [];
  for (const r of m?.values() ?? []) if (!r.deleted) out.push({ ...(r.data as T), id: r.id });
  return out;
};

/** Every lead artist (falls back to a legacy stored artist until it is migrated into the credits). */
const leadsOf = (credits: Credit[], legacy: string | undefined, artistById: Map<string, { name: string }>): Lead[] => {
  const ids = leadArtistIds(credits);
  return (ids.length ? ids : legacy ? [legacy] : []).flatMap((id) => { const n = artistById.get(id)?.name; return n ? [{ id, name: n }] : []; });
};
/** Credits with the role "Featured artist" (and no lead role) as links, in credit order. */
const featuredOf = (credits: Credit[], leads: Lead[], artistById: Map<string, { name: string }>): Lead[] => {
  const seen = new Set(leads.map((l) => l.id)), out: Lead[] = [];
  for (const c of credits) {
    if (!c.artistId || seen.has(c.artistId) || !c.role.some((r) => /^featur/i.test(r.trim()))) continue;
    const n = artistById.get(c.artistId)?.name;
    if (n) { seen.add(c.artistId); out.push({ id: c.artistId, name: n }); }
  }
  return out;
};
/**
 * How much highly rated music a set of tracks holds: each track adds how far its rating is above 5.5. An average alone puts a one-hit
 * wonder (one 10 and nothing else) above a consistently good album; this rewards the number of good tracks, and a mediocre track adds nothing.
 */
/** how much a song without a rating weighs in its album's average, next to 1 for a rated one */
export const UNRATED_WEIGHT = 0.5;
export const ratingStrength = (ratings: number[]) => ratings.reduce((n, r) => n + Math.max(0, r - 5.5), 0);

const namesOf = (leads: Lead[]) => (leads.length ? leads.map((l) => l.name).join(', ') : 'Unknown artist');

/** Folds the legacy `eraId` of albums and singles into each era's lists, drops ids of things that no longer exist. */
function withMembers(eras: Row<EraData>[], albums: Row<AlbumData>[], tracks: Row<TrackData>[]): Era[] {
  const albumIds = new Set(albums.map((a) => a.id)), trackIds = new Set(tracks.map((t) => t.id));
  return eras.map((e) => ({
    ...e,
    albumIds: [...new Set([...(e.albumIds ?? []), ...albums.filter((a) => a.eraId === e.id).map((a) => a.id)])].filter((id) => albumIds.has(id)),
    trackIds: [...new Set([...(e.trackIds ?? []), ...tracks.filter((t) => t.eraId === e.id).map((t) => t.id)])].filter((id) => trackIds.has(id)),
    playlistIds: [...(e.playlistIds ?? [])],
  }));
}

const by = <T extends { id: string }>(xs: T[]) => new Map(xs.map((x) => [x.id, x]));

/** The same library with a fresh play history: logs are the one part that changes on every play, so they are swapped in instead of rebuilding everything. */
export function withLogs(lib: Library, rows: Record<string, Map<string, SyncRecord>>): Library {
  const all = live<PlaybackLogData>(rows.playbackLogs);
  return { ...lib, logs: all.filter((l) => !l.hidden), hiddenLogs: all.filter((l) => l.hidden) };
}

export function buildLibrary(rows: Record<string, Map<string, SyncRecord>>): Library {
  const artists = live<ArtistData>(rows.artists);
  const artistById = by(artists);
  const rawAlbums = live<AlbumData>(rows.albums);
  const rawTracks = live<TrackData>(rows.tracks);
  const votes = live<VoteData>(rows.votes);
  const profile = live<ProfileData>(rows.profiles)[0] ?? null;
  const allLogs = live<PlaybackLogData>(rows.playbackLogs);

  // votes between albums rank the albums; a ranked album lifts the starting Elo of its tracks (a little: the tracks' own votes decide the rest)
  const albumVotes = votes.filter((v) => v.album);
  const albumRank = replayVotes(albumVotes.map((v) => ({ ...v })), rawAlbums.map((a) => a.id));
  const starts = new Map<string, number>();
  if (albumVotes.length) for (const t of rawTracks) { const al = (t.albums ?? [])[0]; const r = al ? albumRank.get(al.albumId) : undefined; if (r && r.comparisons > 0) starts.set(t.id, albumStartElo(r.elo)); }
  // the rating model is a library setting (it syncs): "preference" fits every vote at once (core/preference.ts), "elo" replays them one by one
  const useElo = profile?.settings?.ratingModel === 'elo';
  // other recordings of a song share the main version's votes, rating and thumbs: every id in the votes is read as its main version
  const rawIds = new Set(rawTracks.map((t) => t.id));
  const versionRoot = new Map<string, string>();
  for (const t of rawTracks) {
    const to = t.versionOf;
    if (!to || to === t.id || !rawIds.has(to)) continue;
    const target = rawTracks.find((x) => x.id === to);
    if (target?.versionOf) continue; // a chain: only a main version can be pointed at
    versionRoot.set(t.id, to);
  }
  const root = (id: string) => versionRoot.get(id) ?? id;
  const trackVotes = votes.filter((v) => !v.album).map((v) => ({ ...v, trackAId: root(v.trackAId), trackBId: v.trackBId ? root(v.trackBId) : v.trackBId, winnerId: v.winnerId ? root(v.winnerId) : v.winnerId }))
    .filter((v) => v.boost || v.trackAId !== v.trackBId); // two versions of one song compared with each other say nothing
  // a vote from the "order by preference" tool goes stale: the more a song has been compared the ordinary way, the less its first-listen order counts
  const headToHead = new Map<string, number>();
  for (const v of trackVotes) if (!v.boost && !v.order) for (const id of [v.trackAId, v.trackBId]) headToHead.set(id, (headToHead.get(id) ?? 0) + 1);
  for (const v of trackVotes) if (v.order) v.weight = (v.weight ?? 1) / (1 + 0.35 * (((headToHead.get(v.trackAId) ?? 0) + (headToHead.get(v.trackBId) ?? 0)) / 2));
  const ranked = useElo ? replayVotes(trackVotes, rawTracks.map((t) => t.id), starts) : fitPreferences(trackVotes, rawTracks.map((t) => t.id), starts);
  const thumbNet = new Map<string, number>();
  for (const v of trackVotes) if (v.boost) thumbNet.set(v.trackAId, (thumbNet.get(v.trackAId) ?? 0) + v.boost);
  // a typed-in rating is no longer a floor under the vote rating: it only stands in (fading out) while a song has fewer than three comparisons (see `eff` below)
  const noInitials = new Map<string, number>();
  const ratings = useElo ? balancedRatings(ranked, noInitials) : preferenceRatings(ranked as ReturnType<typeof fitPreferences>, noInitials);
  // "Stretched rating" (Settings > Library, off by default): a curve on top of the ordinary rating so more than one song can read 10. The top
  // `stretchTop` percent of your compared songs (default 5) rate 10 and everyone below is scaled up in proportion. Votes and the stored
  // ratings are untouched; switching it off gives the ordinary rating back.
  const stretchOn = profile?.settings?.ratingView === 'stretched';
  const stretchPct = typeof profile?.settings?.stretchTop === 'number' ? Math.min(100, Math.max(1, profile.settings.stretchTop)) : 5;
  let stretchK = 1;
  if (stretchOn) {
    const compared = rawTracks.filter((t) => (ranked.get(root(t.id))?.comparisons ?? 0) > 0).map((t) => ratings.get(root(t.id)) ?? 0).sort((a, b) => b - a);
    const edge = compared[Math.min(compared.length - 1, Math.max(0, Math.ceil(compared.length * stretchPct / 100) - 1))];
    // songs you called a 10/10 in the "Is it a 10?" game set the edge themselves: the lowest-rated one reads exactly 10; with none, the percentile decides
    const calls = (profile?.settings?.tenCalls ?? {}) as Record<string, boolean>;
    const called = rawTracks.filter((t) => calls[t.id] === true && (ranked.get(root(t.id))?.comparisons ?? 0) > 0).map((t) => ratings.get(root(t.id)) ?? 0).filter((r) => r > 1);
    const useEdge = called.length ? Math.min(...called) : edge;
    if (useEdge && useEdge > 1) stretchK = 10 / useEdge;
  }
  const bend = (r: number) => (stretchK > 1 ? Math.min(10, r * stretchK) : r);

  const albumTitles = new Map(rawAlbums.map((a) => [a.id, a.title]));
  const allReleases = live<ReleaseData>(rows.releases).map((r) => ({ ...r, named: !!r.title?.trim(), title: r.title?.trim() || albumTitles.get(r.albumId) || '' }));
  // a release can only be a single while it holds exactly one song; a longer one marked by mistake is an ordinary release
  // a release of one song on an album with other songs IS the song's single there, unless it was explicitly unmarked (`single: false`)
  const songsOfAlbum = new Map<string, Set<string>>();
  for (const r of allReleases) { const s = songsOfAlbum.get(r.albumId) ?? new Set<string>(); for (const id of r.trackIds ?? []) s.add(id); songsOfAlbum.set(r.albumId, s); }
  const isSingle = (r: (typeof allReleases)[number]) => (r.trackIds ?? []).length === 1 && (r.single ?? (songsOfAlbum.get(r.albumId)?.size ?? 0) > 1);
  const releases = allReleases.filter((r) => !isSingle(r)), singleReleases = allReleases.filter(isSingle);
  // the album's cover is its picked one, else its default release's (see covers.ts); everything below sees the derived cover
  const defaultRel = (a: Row<AlbumData>) => { const mine = releases.filter((r) => r.albumId === a.id); return mine.find((r) => r.id === a.defaultReleaseId) ?? [...mine].sort((x, y) => y.trackIds.length - x.trackIds.length)[0]; };
  const coveredAlbums = rawAlbums.map((a) => ({ ...a, cover: albumCover(a, releases.filter((r) => r.albumId === a.id), defaultRel(a)) }));
  const eras = withMembers(live<EraData>(rows.eras), rawAlbums, rawTracks);
  const erasOfAlbum = new Map<string, string[]>(), erasOfTrack = new Map<string, string[]>();
  for (const e of eras) {
    for (const id of e.albumIds) erasOfAlbum.set(id, [...(erasOfAlbum.get(id) ?? []), e.id]);
    for (const id of e.trackIds) erasOfTrack.set(id, [...(erasOfTrack.get(id) ?? []), e.id]);
  }
  const dateOf = (a: Row<AlbumData>) => defaultRel(a)?.releaseDate || releases.filter((r) => r.albumId === a.id && r.releaseDate).map((r) => r.releaseDate!).sort()[0] || null;
  const albumDate = new Map(rawAlbums.map((a) => [a.id, dateOf(a)]));
  // a song's own date is the earliest release it is on (a deluxe edition of 2024 does not make a 2019 song newer); no dated release = its album's date
  const earliestRelease = new Map<string, string>();
  for (const r of allReleases) { // a single's date counts: the song came out then
    if (!r.releaseDate) continue;
    for (const id of r.trackIds ?? []) { const cur = earliestRelease.get(id); if (!cur || r.releaseDate < cur) earliestRelease.set(id, r.releaseDate); }
  }
  const albumOf = new Map<string, Row<AlbumData>>();
  const albumsById = by(coveredAlbums);
  // single releases: the cover each song shows as a single, and whether the song is on its album's default release (then the playbar shows the album's cover)
  const singleCoverOf = new Map<string, string>();
  for (const r of singleReleases) { const id = r.trackIds[0]; const c = r.cover || albumsById.get(r.albumId)?.cover; if (c && !singleCoverOf.has(id)) singleCoverOf.set(id, r.cover || c); }
  const inDefaultRelease = (albumId: string, trackId: string) => { const a = rawAlbums.find((x) => x.id === albumId); const d = a ? defaultRel(a) : undefined; return !d || d.trackIds.includes(trackId); };
  const trackIdsByAlbum = new Map<string, { id: string; order: number }[]>();
  // pre-release versions: tied to a released track that exists and is not itself a pre-release
  const rawTrackById = new Map(rawTracks.map((t) => [t.id, t]));
  const tiedTo = new Map<string, string>(), preOf = new Map<string, string[]>();
  for (const t of rawTracks) {
    const to = t.preReleaseOf;
    if (!to || to === t.id) continue;
    const target = rawTrackById.get(to);
    if (!target || target.preReleaseOf) continue;
    tiedTo.set(t.id, to); preOf.set(to, [...(preOf.get(to) ?? []), t.id]);
  }
  for (const t of rawTracks) {
    for (const link of t.albums ?? []) {
      if (!albumsById.has(link.albumId)) continue;
      if (!albumOf.has(t.id)) albumOf.set(t.id, albumsById.get(link.albumId)!);
      if (tiedTo.has(t.id)) continue; // a tied pre-release is not a track of the album
      const list = trackIdsByAlbum.get(link.albumId) ?? [];
      list.push({ id: t.id, order: link.order });
      trackIdsByAlbum.set(link.albumId, list);
    }
  }

  const versionsOf = new Map<string, string[]>();
  for (const [v, main] of versionRoot) versionsOf.set(main, [...(versionsOf.get(main) ?? []), v]);
  const allTracks: Track[] = rawTracks.map((t) => {
    const r = ranked.get(root(t.id))!;
    const rating = bend(ratings.get(root(t.id)) ?? 0);
    const album = albumOf.get(t.id) ?? null;
    // a song with no comparison is unrated (0); from the first one on it has the ordinary rating from the votes (owner, 16 Dec)
    const eff = r.comparisons > 0 ? rating : 0;
    const genres = (t.genresFromAlbum ?? t.syncWithAlbumCredits) && album ? album.genres : t.genres;
    // a track that follows its album takes the album's credits (when the album has a lead artist)
    // ...plus the featured artists the track adds itself, so a featuring does not mean giving up the album's credits
    const follows = t.syncWithAlbumCredits && album && hasLead(album.credits ?? []);
    const own = (t.credits ?? []).filter((c) => !c.artistId || !(album?.credits ?? []).some((a) => a.artistId === c.artistId));
    const credits = follows ? [...album!.credits, ...own.filter(isFeatured)] : (t.credits ?? []);
    const artistId = leadArtistId(credits, t.artistId ?? '');
    const leads = leadsOf(credits, t.artistId, artistById);
    return {
      ...t, title: tiedTo.has(t.id) ? `${t.title} [U]` : t.title,
      // the released track plays a tied pre-release's audio only when that was chosen by hand
      file: t.primaryAudioFrom && tiedTo.get(t.primaryAudioFrom) === t.id ? rawTrackById.get(t.primaryAudioFrom)?.file ?? t.file : t.file,
      preReleaseOf: tiedTo.get(t.id) ?? null, preReleaseIds: preOf.get(t.id) ?? [],
      credits, storedCredits: t.credits ?? [], artistId, leads, featured: featuredOf(credits, leads, artistById), elo: r.elo, comparisons: r.comparisons, thumbs: thumbNet.get(root(t.id)) ?? 0, entryTitles: Object.fromEntries((t.albums ?? []).flatMap((l) => (l.title ? [[l.albumId, l.title]] : []))), aliases: t.aliases ?? [], alsoOn: (t.albums ?? []).filter((l) => l.albumId !== album?.id && albumsById.has(l.albumId)).map((l) => ({ id: l.albumId, title: albumsById.get(l.albumId)!.title })), versionOf: versionRoot.get(t.id) ?? null, versions: versionsOf.get(t.id) ?? [], rating, effectiveRating: eff, tenStarRank: null,
      artistName: namesOf(leads),
      albumId: album?.id ?? null, albumTitle: album?.title ?? null,
      // a song left off the album's default release (a promo single) shows its single's cover everywhere; one on it shows the album's, and only the Singles views use the single's
      cover: t.cover || (album && !inDefaultRelease(album.id, t.id) ? singleCoverOf.get(t.id) : undefined) || album?.cover || null,
      singleCover: t.cover || singleCoverOf.get(t.id) || album?.cover || null,
      releaseDate: album ? earliestRelease.get(t.id) ?? albumDate.get(album.id) ?? null : t.releaseDate || null, // a single keeps its own
      eraIds: [...new Set([...(album ? erasOfAlbum.get(album.id) ?? [] : []), ...(erasOfTrack.get(t.id) ?? [])])],
      allGenres: genres ?? [],
    };
  });
  const tracks = allTracks.filter((t) => !t.preReleaseOf);
  const preReleases = allTracks.filter((t) => !!t.preReleaseOf);
  tenStarRanks(tracks);
  const trackById = by(allTracks);

  // Legacy data has album_tracks.order = 0 almost everywhere, but every album has an ordered release,
  // so a track's position comes from the album's default release (else its longest one), then `order`.
  const position = (albumId: string, defaultReleaseId?: string | null) => {
    const mine = releases.filter((r) => r.albumId === albumId);
    const rel = mine.find((r) => r.id === defaultReleaseId) ?? mine.sort((x, y) => y.trackIds.length - x.trackIds.length)[0];
    return new Map((rel?.trackIds ?? []).map((id, i) => [id, i]));
  };

  const albums = coveredAlbums.map((a) => {
    // an explicit order (set when the user reorders/adds by hand) wins over the release tracklist
    const pos = a.trackOrder?.length ? new Map(a.trackOrder.map((id, i) => [id, i])) : position(a.id, a.defaultReleaseId);
    const at = (id: string) => pos.get(id) ?? Number.MAX_SAFE_INTEGER;
    const ids = (trackIdsByAlbum.get(a.id) ?? []).sort((x, y) => at(x.id) - at(y.id) || x.order - y.order).map((x) => x.id);
    const rated = ids.map((id) => trackById.get(id)!.effectiveRating).filter((x) => x > 0);
    const artistId = leadArtistId(a.credits ?? [], a.artistId ?? '');
    const leads = leadsOf(a.credits ?? [], a.artistId, artistById);
    const raw = rawAlbums.find((x) => x.id === a.id)!;
    return { ...a, artistId, leads, artistName: namesOf(leads), trackIds: ids, eraIds: erasOfAlbum.get(a.id) ?? [], releaseDate: albumDate.get(a.id) ?? null, coverPool: coverPool(raw, releases.filter((r) => r.albumId === a.id)),
      // the average of the songs that have a rating, weighed down by half a song for every song that has none yet: one great track does not make a
      // whole album look great, yet a song you have not compared does not drag it to zero either; an album with no rated track at all has no rating
      rating: rated.length ? rated.reduce((s, x) => s + x, 0) / (rated.length + UNRATED_WEIGHT * (ids.length - rated.length)) : null, strength: ratingStrength(rated) };
  });

  return {
    tracks, preReleases, trackById, artists, artistById, albums, albumById: by(albums),
    eras: eras, eraById: by(eras), singles: tracks.filter((t) => !t.albumId),
    releases, singleReleases, releaseNames: live<ReleaseNameData>(rows.releaseNames), playlists: live<PlaylistData>(rows.playlists),
    genres: live<GenreData>(rows.genres), roles: live<RoleCategoryData>(rows.roleCategories), timeline: live<TimelineData>(rows.timeline), groups: live<GroupData>(rows.groups), noteCategories: live<NoteCategoryData>(rows.noteCategories), legacyNotes: live<NoteData>(rows.notes),
    votes: votes.filter((v) => !v.album), albumRank, logs: allLogs.filter((l) => !l.hidden), hiddenLogs: allLogs.filter((l) => l.hidden), memoryLogs: live<MemoryLogData>(rows.memoryLogs), profile, rules: profile?.playbackRules ?? [],
  };
}

/** 10-star tracks are shown by rank (#1 = highest Elo), as in the original app. */
function tenStarRanks(tracks: Track[]) {
  // the ranked list is keyed on the vote rating...
  const top = tracks.filter((t) => !t.versionOf && t.rating >= 9.95 && t.comparisons > 0).sort((a, b) => b.elo - a.elo);
  // ...but the badge only shows a rank when the displayed rating is 10 as well
  top.forEach((t, i) => { if (t.effectiveRating >= 9.95) t.tenStarRank = i + 1; });
}

