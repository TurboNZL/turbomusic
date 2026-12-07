import { splitFeaturing } from './autofill.ts';
import { findDuplicates } from './duplicates.ts';
import { hasLead } from './defaults.ts';
import type { Library } from './library.ts';
import { genreKey } from './genreOps.ts';

export type HealthKind = 'album-source' | 'track' | 'album' | 'artist' | 'genre' | 'role' | 'release' | 'noteCategory';
export interface HealthItem { kind: HealthKind; id: string; label: string; /** the album a track is on (for "this album has no YouTube Music link") */ albumId?: string | null; detail?: string; /** items that belong together (duplicates of one song) share a group */ group?: string; /** why a group was listed (duplicates) */ note?: string; /** the check that lists it (set by applyIgnores) */ check?: string }
/** A downloaded file whose length is off by more than 6 seconds and 4% from the song's length at its source (needs a measured length). */
export const lengthMismatch = (t: { sourceSeconds?: number | null; audioCheck?: { seconds?: number; file?: string } | null; file?: string | null }) => {
  const want = t.sourceSeconds, got = t.audioCheck?.seconds;
  if (!want || !got || !t.file || t.audioCheck?.file !== t.file) return false;
  return Math.abs(got - want) > 6 && Math.abs(got - want) / want > 0.04;
};

export interface HealthCheck {
  id: string; title: string; why: string; items: HealthItem[];
  /** only for checks that are safe to fix in one click */
  fix?: { label: string; table: 'artists' | 'genres' | 'roleCategories' | 'noteCategories' };
  /** one-click: write a "Lead artist" credit from the stored artistId onto each item */
  addLead?: { label: string };
  /** one-click: take "(feat. X)" out of the title and add X as a Featured artist credit */
  moveFeatured?: boolean;
  /** paste many links at once, album by album */
  bulk?: 'youtubeMusicUrl' | 'spotifyUrl' | 'geniusUrl';
  /** open the tool that looks for YouTube links of the tracks */
  matchLinks?: boolean;
  /** a paste box per album: the YouTube album link that completes it */
  albumLinks?: boolean;
  /** items come in groups of the same thing, each group can be merged into one */
  mergeGroups?: boolean;
  /** a tool that fills in the missing dates by itself */
  autoDates?: boolean;
  /** groups can be marked "not duplicates" (they stop being listed) */
  notDuplicates?: boolean;
  /** each row can be fixed in place (a date, a genre or a link typed on the row itself) */
  quick?: 'release-date' | 'single-date' | 'album-genre' | 'track-genre' | 'youtubeMusicUrl' | 'spotifyUrl' | 'geniusUrl';
  /** each row (an album) can be taken back out of this list */
  unmarkNoYoutube?: boolean;
  /** items can have their dead-link mark cleared */
  clearDead?: boolean;
  /** how the items are drawn (HealthViews.tsx): picture tiles, removable chips, or a meter per row; unset = the plain list */
  view?: 'tiles' | 'chips' | 'meter';
  /** things the owner chose to ignore on purpose (not counted, can be put back) */
  ignored?: HealthItem[];
  /** a tool that looks the missing pictures / genres up online */
  findImages?: boolean; findGenres?: boolean; songLinks?: boolean;
  /** a tool that merges overlapping genre tags */
  mergeGenres?: boolean;
}

/** Groups of tracks the user said are NOT duplicates are kept in the profile's settings as sorted id lists. */
export const dupeSignature = (ids: string[]) => [...ids].sort().join(',');
export function ignoredDupes(lib: Library): string[] {
  const v = lib.profile?.settings?.notDuplicates;
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
}
/** A group stays hidden while the tracks in it are the ones that were marked (a new look-alike makes it a new group, so it shows up again). */
export const isIgnoredDupe = (ignored: string[], ids: string[]) => ignored.some((sig) => { const s = new Set(sig.split(',')); return ids.every((id) => s.has(id)); });

const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim();
/** a title without its "(feat. X)" / "[with Y]" credit, so "Solar Eclipse" and "Solar Eclipse (feat. Don Toliver)" are the same song */
export const songKey = (title: string) => norm(title.replace(/[([]\s*(?:feat\.?|ft\.?|featuring|with)\b[^)\]]*[)\]]/gi, ' '));

/** The track's YouTube link was reported gone by the server and has not been changed since. */
export const isDead = (x: { youtubeMusicUrl: string | null; youtubeDead?: { url: string } | null }) => !!x.youtubeDead && x.youtubeDead.url === x.youtubeMusicUrl;

/** Data-quality checks across the whole library (replaces the old "cleanup tasks"). Pure, so it is testable. */
export function computeHealth(lib: Library): HealthCheck[] {
  const t = (x: (typeof lib.tracks)[number], detail?: string): HealthItem => ({ kind: 'track', id: x.id, label: `${x.title} · ${x.artistName}`, detail });

  const usedArtists = new Set<string>();
  for (const x of lib.tracks) { usedArtists.add(x.artistId); x.credits.forEach((c) => usedArtists.add(c.artistId)); (x.storedCredits ?? []).forEach((c) => usedArtists.add(c.artistId)); }
  for (const a of lib.albums) { usedArtists.add(a.artistId); a.credits.forEach((c) => usedArtists.add(c.artistId)); }
  for (const g of lib.groups) g.members.forEach((m) => m.entityType === 'artist' && usedArtists.add(m.entityId));

  const usedGenres = new Set<string>();
  for (const x of lib.tracks) x.genres.forEach((g) => usedGenres.add(g.toLowerCase()));
  for (const a of lib.albums) a.genres.forEach((g) => usedGenres.add(g.toLowerCase()));

  const usedRoles = new Set<string>();
  for (const x of lib.tracks) x.credits.forEach((c) => c.role.forEach((r) => usedRoles.add(r.toLowerCase())));
  for (const a of lib.albums) a.credits.forEach((c) => c.role.forEach((r) => usedRoles.add(r.toLowerCase())));

  const ignored = ignoredDupes(lib);
  // recordings already linked as versions of one song are settled: a group whose members are all one main version and its versions is not listed
  const settled = (ids: string[]) => { const roots = new Set(ids.map((id) => lib.trackById.get(id)?.versionOf ?? id)); return roots.size === 1; };
  const dupeGroups = findDuplicates(lib).filter((g) => !isIgnoredDupe(ignored, g.ids) && !settled(g.ids));
  const lowQuality = lib.tracks.filter((x) => x.bitrate && parseInt(x.bitrate) > 0 && parseInt(x.bitrate) < 192);

  const noLinkAlbums = new Set(lib.albums.filter((a) => (a as { noYoutube?: boolean }).noYoutube || (a as { complete?: boolean }).complete).map((a) => a.id));
  const waiting = lib.albums.filter((a) => (a as { needsSource?: boolean }).needsSource);
  return [
    { id: 'needs-source', title: 'Albums to link to YouTube Music', why: 'Open this to see your best-rated albums with no link yet (already searched for you), and below them the albums that came from a Spotify import and only hold the songs you picked. A YouTube Music link fills in the real tracklist, the cover and the audio, and keeps the songs you already have.', albumLinks: true,
      items: waiting.map((a) => ({ kind: 'album-source' as const, id: a.id, label: `${a.title} · ${a.artistName}`, detail: `${a.trackIds.length} track${a.trackIds.length === 1 ? '' : 's'}` })) },
    { id: 'no-lead', title: 'No lead artist credit', why: 'The artist comes from the credits: the first credit with the role “Lead artist”. Old records only have it stored separately.',
      addLead: { label: 'Add lead credit from artist' },
      items: [
        ...lib.albums.filter((a) => !hasLead(a.credits ?? [])).map((a) => ({ kind: 'album' as const, id: a.id, label: `${a.title} · ${a.artistName}` })),
        ...lib.tracks.filter((x) => !hasLead(x.credits ?? [])).map((x) => t(x)),
      ] },
    { id: 'title-features', moveFeatured: true, title: 'Titles that name a featured artist', why: 'Featured artists belong in the credits, not in the title. “Move to credits” cuts “(feat. X)” / “(with X)” from the title and adds X as a Featured artist credit (an artist you already have is reused). Plays in your listening history still match.',
      items: lib.tracks.filter((x) => { const sp = splitFeaturing(x.title); return sp.featured.length || sp.leads.length; }).map((x) => { const sp = splitFeaturing(x.title); return t(x, `→ ${sp.title}${sp.leads.length ? ` + with ${sp.leads.join(', ')}` : ''}${sp.featured.length ? ` + feat. ${sp.featured.join(', ')}` : ''}`); }) },
    { id: 'length-mismatch', title: 'Audio whose length differs from the song', why: 'The file is noticeably longer or shorter than the song should be (according to the album it came from). YouTube Music often serves the music-video audio, which can have an intro, a skit or silence added. Open the track, paste the link of the album’s own audio (the “Topic” upload or the album playlist) and download again. Run “Check audio quality” above first so lengths are known.',
      items: lib.tracks.filter(lengthMismatch).map((x) => t(x, `file is ${Math.round(x.audioCheck!.seconds!)} s, song should be ${Math.round(x.sourceSeconds!)} s (${x.audioCheck!.seconds! > x.sourceSeconds! ? '+' : '−'}${Math.abs(Math.round(x.audioCheck!.seconds! - x.sourceSeconds!))} s)`)) },
    { id: 'dead-links', title: 'Dead YouTube links', why: 'YouTube said these videos are no longer available (removed, private or blocked), so the audio cannot be downloaded from them. Open the track and paste a working link, then download again. The mark goes away by itself once the link changes.', clearDead: true,
      items: lib.tracks.filter(isDead).map((x) => t(x, x.youtubeDead?.reason || 'video unavailable')) },
    { id: 'no-audio', title: 'Tracks without audio', why: 'They cannot be played. Tracks with a YouTube link can be downloaded with “Download missing audio” above.',
      items: lib.tracks.filter((x) => !x.file).map((x) => t(x, isDead(x) ? 'dead YouTube link' : x.youtubeMusicUrl ? 'has a YouTube link' : 'no link either')) },
    { id: 'no-source', title: 'Tracks with no audio and no YouTube link', why: 'Nothing to download from. Add a link in the track editor.',
      items: lib.tracks.filter((x) => !x.file && !x.youtubeMusicUrl).map((x) => t(x)) },
    { id: 'no-youtube', quick: 'youtubeMusicUrl', songLinks: true, title: 'Tracks without a YouTube Music link', why: 'The link is what lets the server download (or re-download) the audio. Let the server find the YouTube Music album, paste links by album, or add one in the track editor.', bulk: 'youtubeMusicUrl', matchLinks: true,
      items: lib.tracks.filter((x) => !x.youtubeMusicUrl && !(x.albumId && noLinkAlbums.has(x.albumId))).map((x) => ({ ...t(x, x.file ? 'has audio' : 'no audio'), albumId: x.albumId })) },
    { id: 'no-youtube-album', unmarkNoYoutube: true, title: 'Albums marked as not on YouTube Music', why: 'You said these have no YouTube Music album, so their tracks are left out of “Tracks without a YouTube Music link”. “Put back” returns an album to that list.',
      items: lib.albums.filter((a) => noLinkAlbums.has(a.id)).map((a) => ({ kind: 'album' as const, id: a.id, label: `${a.title} · ${a.artistName}`, detail: `${a.trackIds.length} track${a.trackIds.length === 1 ? '' : 's'}` })) },
    { id: 'no-spotify', quick: 'spotifyUrl', songLinks: true, title: 'Tracks without a Spotify link', why: 'Optional, but handy for opening the track elsewhere.', bulk: 'spotifyUrl',
      items: lib.tracks.filter((x) => !x.spotifyUrl && !(x as { noSpotify?: boolean }).noSpotify).map((x) => t(x)) },
    { id: 'release-no-date', quick: 'release-date', title: 'Releases without a date', why: 'Find them automatically: from another dated release of the same album, or from Spotify, iTunes and MusicBrainz. Or open a release and set the date yourself.', autoDates: true,
      items: lib.releases.filter((r) => !r.releaseDate).map((r) => ({ kind: 'release' as const, id: r.id, label: `${r.title} · ${lib.albumById.get(r.albumId)?.title ?? 'unknown album'}` })) },
    { id: 'single-no-date', quick: 'single-date', title: 'Singles without a date', why: 'A single carries its own release date (an album track takes it from its album). Open the single and fill in the date.',
      items: lib.singles.filter((x) => !x.releaseDate).map((x) => t(x, 'single')) },
    { id: 'album-no-genre', quick: 'album-genre', findGenres: true, title: 'Albums without a genre', why: 'Tracks that follow the album take their genres from it.',
      items: lib.albums.filter((a) => !a.genres.length).map((a) => ({ kind: 'album' as const, id: a.id, label: `${a.title} · ${a.artistName}` })) },
    { id: 'no-genre', quick: 'track-genre', title: 'Tracks without a genre', why: 'They will not show up in genre filters or the genre stats.',
      items: lib.tracks.filter((x) => !x.allGenres.length).map((x) => t(x)) },
    { id: 'low-quality', view: 'meter', title: 'Low bitrate tracks (under 192 kbps)', why: 'Worth replacing when a better source exists.',
      items: lowQuality.map((x) => t(x, x.bitrate ?? undefined)) },
    { id: 'duplicates', title: 'Possible duplicate tracks', why: 'The same song more than once: a single and the same song on its album, a second artist credit, an accent or "&" spelt differently, a (Remastered) tag, the same Spotify or YouTube song, the same audio file, or a title one typo apart. Each group says why it was listed. “Merge” folds them into one track: it keeps every Spotify link, the votes, plays and memories, and everything that used the others uses the survivor.', mergeGroups: true, notDuplicates: true,
      items: dupeGroups.flatMap((g) => g.ids.flatMap((id) => lib.trackById.get(id) ?? []).map((x) => ({ ...t(x, `${x.albumTitle ?? 'single'} · ${x.comparisons} comparisons${x.file ? ', has audio' : ''}`), group: g.key, note: g.reasons.join(' · ') }))) },
    { id: 'album-no-cover', view: 'tiles', title: 'Albums without a cover', why: 'Open the album and choose an image.',
      items: lib.albums.filter((a) => !a.cover).map((a) => ({ kind: 'album' as const, id: a.id, label: `${a.title} · ${a.artistName}` })) },
    { id: 'album-empty', view: 'tiles', title: 'Albums with no tracks', why: 'Probably left over from deleting tracks.',
      items: lib.albums.filter((a) => !a.trackIds.length).map((a) => ({ kind: 'album' as const, id: a.id, label: `${a.title} · ${a.artistName}` })) },
    { id: 'artist-no-image', view: 'tiles', findImages: true, title: 'Artists without an image', why: 'Artist images were lost with the old uploads folder; add them again.',
      items: lib.artists.filter((a) => !a.image).map((a) => ({ kind: 'artist' as const, id: a.id, label: a.name })) },
    { id: 'artist-unused', view: 'chips', title: 'Artists that are not used anywhere', why: 'Not credited on any track or album, not in a bio or note.',
      fix: { label: 'Delete these artists', table: 'artists' },
      items: lib.artists.filter((a) => !usedArtists.has(a.id)).map((a) => ({ kind: 'artist' as const, id: a.id, label: a.name })) },
    { id: 'genre-similar', view: 'chips', mergeGenres: true, title: 'Overlapping genre tags', why: 'Tags that are spelt differently (“Hip Hop” and “Hip-Hop”) or that contain each other (“Hip-Hop/Rap”). Merge them so filters and stats count them together.',
      items: similarGenres(lib.genres.map((g) => g.name)).map((n) => ({ kind: 'genre' as const, id: n, label: n })) },
    { id: 'genre-unused', view: 'chips', title: 'Genres that no track or album uses', why: 'Safe to remove; they only clutter the suggestions.',
      fix: { label: 'Delete these genres', table: 'genres' },
      items: lib.genres.filter((g) => !usedGenres.has(g.name.toLowerCase())).map((g) => ({ kind: 'genre' as const, id: g.id, label: g.name })) },
    { id: 'role-unused', view: 'chips', title: 'Credit roles that nothing uses', why: 'Checked against every track and album credit, so roles in use are never listed.',
      fix: { label: 'Delete these roles', table: 'roleCategories' },
      items: lib.roles.filter((r) => !usedRoles.has(r.name.toLowerCase())).map((r) => ({ kind: 'role' as const, id: r.id, label: r.name })) },
    { id: 'note-category-unused', view: 'chips', title: 'Note categories with no notes', why: 'Categories you made that no note uses any more. Safe to remove.',
      fix: { label: 'Delete these categories', table: 'noteCategories' },
      items: lib.noteCategories.filter((c) => !lib.groups.some((g) => g.categoryId === c.id)).map((c) => ({ kind: 'noteCategory' as const, id: c.id, label: c.name })) },
  ];
}


/** Genre names that look like another genre of the library: the same words ignoring case and punctuation, or a name that holds another as a whole word / slash part. */
export function similarGenres(names: string[]): string[] {
  const keys = names.map((n) => ({ n, k: genreKey(n), c: genreKey(n).replace(/ /g, '') }));
  const out = new Set<string>();
  for (const a of keys) for (const b of keys) {
    if (a === b || !a.c || !b.c) continue;
    if (a.c === b.c || (a.c.length > b.c.length && ` ${a.k} `.includes(` ${b.k} `)) || (a.n.includes('/') && a.n.split('/').some((p) => genreKey(p).replace(/ /g, '') === b.c))) { out.add(a.n); out.add(b.n); }
  }
  return [...out].sort((x, y) => x.localeCompare(y));
}

/** Things the owner chose to leave as they are ("some files have to be low quality"): "<check>:<kind>:<id>", kept in the profile's settings so every device agrees. */
export const ignoreKey = (checkId: string, i: { kind: string; id: string }) => `${checkId}:${i.kind}:${i.id}`;
export function healthIgnored(lib: Library): string[] {
  const v = lib.profile?.settings?.healthIgnored;
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
}
/** Takes the ignored things out of each check (they no longer count against the score) and keeps them in `ignored`. */
export function applyIgnores(checks: HealthCheck[], ignored: string[]): HealthCheck[] {
  const set = new Set(ignored);
  return checks.map((c) => {
    const items = c.items.map((i) => ({ ...i, check: c.id }));
    return { ...c, items: items.filter((i) => !set.has(ignoreKey(c.id, i))), ignored: items.filter((i) => set.has(ignoreKey(c.id, i))) };
  });
}
