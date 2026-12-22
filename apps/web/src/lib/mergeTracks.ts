import type { PlaybackRule, RecordTable, ReleaseData, TrackData } from '@turbomusic/core';
import { singleReleaseFor } from './albumOps.ts';
import type { Library, Track } from './library.ts';
import { allSpotifyUrls, linkFields } from './spotifyLinks.ts';

/**
 * Merging duplicate tracks (the same song entered twice, such as a single and the album version): one track survives, everything
 * the others had is folded into it and everything that pointed at them (tracklists, playlists, eras, votes, plays, notes, playback
 * rules) is pointed at the survivor instead. Pure: it returns what to write, so it can be shown before it is done and tested.
 */
export interface MergePlan {
  keepId: string; removeIds: string[];
  keep: Partial<TrackData>;
  /** records in other tables to patch */
  patches: { table: RecordTable; id: string; patch: object }[];
  /** records to delete (votes that would compare a track with itself) */
  deletes: { table: RecordTable; id: string }[];
  /** releases marked as a single that keep what a merged single was (see `keepSingle`) */
  newReleases: ReleaseData[];
  /** what happens, in plain words */
  summary: string[];
  /** the numbers behind the "After merging" sentence */
  facts: { lists: number; spotifyLinks: number; keptRating: number; keptComparisons: number; addedComparisons: number; playsMoved: number; playsTotal: number };
}

/** Loose link (what was called pre-release): the others are tied to the primary track, keep their own info and stats and drop out of every list until untied. */
export interface PreReleasePlan { keepId: string; patches: { id: string; patch: Partial<TrackData> }[]; summary: string[]; warning: string | null }
export function planPreRelease(lib: Library, keepId: string, otherIds: string[]): PreReleasePlan | null {
  const keep = lib.trackById.get(keepId);
  const others = uniq(otherIds).filter((id) => id !== keepId).flatMap((id) => lib.trackById.get(id) ?? []);
  if (!keep || !others.length) return null;
  const warning = keep.preReleaseOf ? `“${keep.title}” is itself loosely linked to another track, so this does nothing until you pick the primary one.` : null;
  return {
    keepId, warning,
    patches: others.map((t) => ({ id: t.id, patch: { preReleaseOf: keepId } as Partial<TrackData> })),
    summary: [`${others.map((t) => `“${t.title}”`).join(', ')} ${others.length === 1 ? 'is' : 'are'} loosely linked to “${keep.title}”: ${others.length === 1 ? 'a secondary version' : 'secondary versions'} of it`,
      'they keep their own info, audio and stats and show a [U], but are left out of lists, shuffle and ranking (the primary stands in for them) until you untie them in the primary track\u2019s editor'],
  };
}

/** Several tracks that stay separate (own title, own album) but are the same song: the others share the keeper's audio, votes and rating. */
export interface SharePlan { keepId: string; patches: { id: string; patch: Partial<TrackData> }[]; summary: string[] }

/** `shareAudio: false` is for a different recording of the song (a remix, a remaster, a live version): it keeps its own audio file. */
export function planShareVersions(lib: Library, keepId: string, otherIds: string[], opts: { shareAudio?: boolean } = {}): SharePlan | null {
  const shareAudio = opts.shareAudio !== false;
  const keep = lib.trackById.get(keepId);
  const others = uniq(otherIds).filter((id) => id !== keepId).flatMap((id) => lib.trackById.get(id) ?? []);
  if (!keep || !others.length) return null;
  const source = !shareAudio ? undefined : keep.file ? keep : others.find((t) => t.file);
  const summary: string[] = [];
  const patches = others.map((t) => {
    const patch: Partial<TrackData> = { versionOf: keepId };
    if (source && t.file !== source.file) { patch.file = source.file; patch.bitrate = source.bitrate; patch.audioCheck = source.audioCheck ?? null; }
    return { id: t.id, patch };
  });
  summary.push(`${others.map((t) => `“${t.title}”`).join(', ')} stay${others.length === 1 ? 's' : ''} as ${others.length === 1 ? 'a track' : 'tracks'} of their own, with their own title and album`);
  summary.push(`they count as other recordings of “${keep.title}”: votes, thumbs and rating are shared, and they are not asked about twice in Rank`);
  if (source) summary.push(`they all play the audio file of “${source.title}”`);
  else if (shareAudio) summary.push('none of them has audio yet, so nothing is shared yet (they will share it once one gets a file)');
  else summary.push('each keeps its own audio file');
  return { keepId, patches, summary };
}

const uniq = <T,>(xs: T[]) => [...new Set(xs)];
const first = <T,>(...xs: (T | null | undefined | '')[]): T | null => (xs.find((x) => x != null && x !== '') as T | undefined) ?? null;

/** Which of the tracks to keep by default: the one with the most votes, then audio, then an album, then the oldest-listed. */
export function suggestKeeper(tracks: Track[]): Track {
  return [...tracks].sort((a, b) => b.comparisons - a.comparisons || Number(!!b.file) - Number(!!a.file) || Number(!!b.albumId) - Number(!!a.albumId) || (b.memories ?? 0) - (a.memories ?? 0))[0];
}

/** `raw` returns a track as stored (a derived track's `cover` may be its album's, which must not become the track's own). */
export function planMerge(lib: Library, keepId: string, dropIds: string[], raw: (id: string) => Partial<TrackData> | undefined = () => undefined, opts: { keepSingle?: boolean; /** each copy's title stays on the album entries it came from (and becomes an alias) */ entryTitles?: boolean; /** keep the other titles as aliases, so search and imports still find them (off unless asked) */ alias?: boolean; /** the albums the surviving track stays on (default: every album any of the copies was on) */ albumIds?: string[] } = {}): MergePlan | null {
  const keep = lib.trackById.get(keepId);
  const drops = uniq(dropIds).filter((id) => id !== keepId).flatMap((id) => lib.trackById.get(id) ?? []);
  if (!keep || !drops.length) return null;
  const dropSet = new Set(drops.map((d) => d.id));
  const remap = (id: string) => (dropSet.has(id) ? keepId : id);
  const summary: string[] = [];

  // --- the surviving track itself: only stored fields, never derived ones
  const all = [keep, ...drops];
  const links = linkFields(all.flatMap((t) => allSpotifyUrls(t)));
  const withFile = all.find((t) => t.file);
  const fields: Partial<TrackData> = {
    ...links,
    youtubeMusicUrl: first(...all.map((t) => t.youtubeMusicUrl)),
    geniusUrl: first(...all.map((t) => t.geniusUrl)),
    initialRating: first(keep.initialRating, ...drops.map((t) => t.initialRating)),
    memories: all.reduce((n, t) => n + (t.memories ?? 0), 0),
    cover: first(...all.map((t) => (raw(t.id) ?? { cover: null }).cover)),
    genres: uniq(all.flatMap((t) => (t.syncWithAlbumCredits && t.albumId ? [] : t.genres ?? []))),
  };
  if (!keep.file && withFile) Object.assign(fields, { file: withFile.file, bitrate: withFile.bitrate, audioCheck: withFile.audioCheck ?? null });
  const albums = [...(keep.albums ?? [])];
  const otherTitles = uniq(drops.map((d) => d.title).filter((t) => t && t !== keep.title));
  for (const d of drops) for (const l of d.albums ?? []) if (!albums.some((a) => a.albumId === l.albumId)) albums.push({ ...l, ...(opts.entryTitles && d.title !== keep.title ? { title: d.title } : {}) });
  // aliases the copies already had always come along; the titles of the merged copies only when asked
  const carried = uniq([...(keep.aliases ?? []), ...drops.flatMap((d) => d.aliases ?? [])]);
  if (opts.alias && otherTitles.length) fields.aliases = uniq([...carried, ...otherTitles]); else if (carried.length) fields.aliases = carried;
  if (opts.entryTitles && otherTitles.length) summary.push(`${otherTitles.map((t) => `“${t}”`).join(', ')} stay${otherTitles.length === 1 ? 's' : ''} the title on ${otherTitles.length === 1 ? 'its' : 'their'} own album entr${otherTitles.length === 1 ? 'y' : 'ies'}; every other place shows “${keep.title}”`);
  else if (otherTitles.length && !opts.alias) summary.push(`${otherTitles.map((t) => `“${t}”`).join(', ')} ${otherTitles.length === 1 ? 'is' : 'are'} not kept anywhere: the song is “${keep.title}” and search will not find the other title`);
  if (opts.alias && otherTitles.length) summary.push(`${otherTitles.map((t) => `“${t}”`).join(', ')} ${otherTitles.length === 1 ? 'is' : 'are'} kept as ${otherTitles.length === 1 ? 'an alias' : 'aliases'}: search and imports still find ${otherTitles.length === 1 ? 'it' : 'them'}`);
  // the albums the track is NOT kept on: it leaves their tracklists too, instead of being pointed at
  const leave = new Set<string>();
  if (opts.albumIds) { const keepAlbums = new Set(opts.albumIds); for (const a of albums) if (!keepAlbums.has(a.albumId)) leave.add(a.albumId); }
  fields.albums = albums.filter((a) => !leave.has(a.albumId));
  if (leave.size) summary.push(`leaves ${leave.size} album${leave.size === 1 ? '' : 's'} you did not tick`);
  if (links.spotifyUrls.length) summary.push(`${links.spotifyUrls.length + 1} Spotify links kept (the first one plays)`);
  if (!keep.file && withFile) summary.push('takes the audio of the other track');
  if (albums.length > (keep.albums ?? []).length) summary.push('joins the albums of the other track');
  const votes = lib.votes.filter((v) => dropSet.has(v.trackAId) || dropSet.has(v.trackBId) || (v.winnerId != null && dropSet.has(v.winnerId)));
  const comps = drops.reduce((n, d) => n + d.comparisons, 0);
  if (comps) summary.push(`${comps} comparisons are added to this track's votes`);
  if (fields.memories !== (keep.memories ?? 0)) summary.push(`memories add up to ${fields.memories}`);

  // --- everything that pointed at a removed track
  const patches: MergePlan['patches'] = [];
  const deletes: MergePlan['deletes'] = [];
  const mapList = (ids: string[]) => uniq(ids.map(remap));
  const changed = (a: string[], b: string[]) => a.length !== b.length || a.some((x, i) => x !== b[i]);

  const without = (ids: string[]) => ids.filter((id) => id !== keepId && !dropSet.has(id));
  for (const r of [...lib.releases, ...(lib.singleReleases ?? [])]) { const next = leave.has(r.albumId) ? without(r.trackIds ?? []) : mapList(r.trackIds ?? []); if (changed(r.trackIds ?? [], next)) patches.push({ table: 'releases', id: r.id, patch: { trackIds: next } }); }
  for (const a of lib.albums) {
    const order = (a as { trackOrder?: string[] }).trackOrder;
    if (order) { const next = leave.has(a.id) ? without(order) : mapList(order); if (changed(order, next)) patches.push({ table: 'albums', id: a.id, patch: { trackOrder: next } }); }
  }
  for (const p of lib.playlists) {
    const next = mapList(p.trackIds ?? []);
    const notes = p.trackNotes ?? {};
    const hasNote = Object.keys(notes).some((k) => dropSet.has(k));
    if (changed(p.trackIds ?? [], next) || hasNote) {
      const patch: { trackIds: string[]; trackNotes?: Record<string, string> } = { trackIds: next };
      if (hasNote) {
        const merged: Record<string, string> = {};
        for (const [k, v] of Object.entries(notes).sort(([a], [b]) => Number(dropSet.has(a)) - Number(dropSet.has(b)))) merged[remap(k)] = merged[remap(k)] ? `${merged[remap(k)]}\n${v}` : v;
        patch.trackNotes = merged;
      }
      patches.push({ table: 'playlists', id: p.id, patch });
    }
  }
  for (const e of lib.eras) { const next = mapList(e.trackIds); if (changed(e.trackIds, next)) patches.push({ table: 'eras', id: e.id, patch: { trackIds: next } }); }
  for (const v of votes) {
    const a = remap(v.trackAId), b = v.trackBId ? remap(v.trackBId) : v.trackBId;
    if (v.trackBId && a === b) { deletes.push({ table: 'votes', id: v.id }); continue; } // the two tracks of this vote are now one
    patches.push({ table: 'votes', id: v.id, patch: { trackAId: a, trackBId: b, winnerId: v.winnerId ? remap(v.winnerId) : v.winnerId } });
  }
  const dropped = deletes.length;
  if (dropped) summary.push(`${dropped} vote${dropped === 1 ? '' : 's'} between the two are dropped (a track cannot beat itself)`);
  const logs = lib.logs.filter((l) => dropSet.has(l.trackId));
  for (const l of logs) patches.push({ table: 'playbackLogs', id: l.id, patch: { trackId: keepId } });
  if (logs.length) summary.push(`${logs.length} plays move to this track`);
  for (const m of (lib.memoryLogs ?? []).filter((m) => dropSet.has(m.trackId))) patches.push({ table: 'memoryLogs', id: m.id, patch: { trackId: keepId } });
  for (const g of lib.groups) {
    if (!g.members.some((m) => m.entityType === 'track' && dropSet.has(m.entityId))) continue;
    const seen = new Set<string>();
    const members = g.members.map((m) => (m.entityType === 'track' ? { ...m, entityId: remap(m.entityId) } : m)).filter((m) => { const k = `${m.entityType}:${m.entityId}`; return !seen.has(k) && !!seen.add(k); });
    patches.push({ table: 'groups', id: g.id, patch: { members } });
  }
  if (lib.profile?.playbackRules?.some((r) => dropSet.has(r.trackAId) || dropSet.has(r.trackBId))) {
    const seen = new Set<string>();
    const rules: PlaybackRule[] = lib.profile.playbackRules.map((r) => ({ ...r, trackAId: remap(r.trackAId), trackBId: remap(r.trackBId) }))
      .filter((r) => r.trackAId !== r.trackBId && !seen.has(`${r.trackAId}>${r.trackBId}`) && !!seen.add(`${r.trackAId}>${r.trackBId}`));
    patches.push({ table: 'profiles', id: lib.profile.id, patch: { playbackRules: rules } });
  }
  // a dropped single (a track on no album) that merges into a song on an album stays a single: a release marked single on that album
  const newReleases: ReleaseData[] = [];
  if (opts.keepSingle) {
    const albumId = fields.albums?.[0]?.albumId;
    const singles = drops.filter((d) => !d.albumId);
    const have = new Set((lib.singleReleases ?? []).filter((r) => r.albumId === albumId && r.trackIds.includes(keepId)).map((r) => r.id));
    if (albumId && singles.length && !have.size) {
      const d = singles[0];
      const cover = (raw(d.id) ?? { cover: null }).cover ?? null;
      newReleases.push(singleReleaseFor(albumId, keepId, cover, d.releaseDate ?? null));
      summary.push(`“${d.title}” stays as a single: a release marked single is added to the album (it keeps its cover${d.releaseDate ? ' and date' : ''}, no name needed)`);
    }
  }
  const lists = patches.filter((p) => ['releases', 'albums', 'playlists', 'eras'].includes(p.table)).length;
  if (lists) summary.push(`${lists} tracklist${lists === 1 ? '' : 's'} (albums, releases, playlists, eras) now point here`);
  const keepLogs = lib.logs.filter((l) => l.trackId === keepId).length;
  // every tracklist the merged track will be on: releases (and singles) of the albums it stays on, playlists and eras
  const every = new Set([keepId, ...dropSet]);
  const holds = (ids: string[]) => ids.some((i) => every.has(i));
  const tracklists = [...lib.releases, ...(lib.singleReleases ?? [])].filter((r) => !leave.has(r.albumId) && holds(r.trackIds ?? [])).length
    + lib.playlists.filter((p) => holds(p.trackIds ?? [])).length + lib.eras.filter((e) => holds(e.trackIds)).length;
  const facts = { lists: tracklists, spotifyLinks: links.spotifyUrls.length + (links.spotifyUrl ? 1 : 0), keptRating: keep.effectiveRating, keptComparisons: keep.comparisons, addedComparisons: comps, playsMoved: logs.length, playsTotal: keepLogs + logs.length };
  return { keepId, removeIds: drops.map((d) => d.id), keep: fields, patches, deletes, newReleases, summary, facts };
}

/** What a title is when only its "feat."/"ft."/"with" part is ignored; two titles that still differ (capitals, spelling, another name) call for a decision. */
const stripFeat = (t: string) => t.replace(/[\s]*[\(\[](?:feat\.?|ft\.?|featuring|with)\b[^\)\]]*[\)\]]/gi, '').replace(/\s+(?:feat\.?|ft\.?|featuring)\s.*$/i, '').replace(/\s+/g, ' ').trim();
export const titlesDiffer = (titles: string[]): boolean => new Set(titles.map(stripFeat)).size > 1;

/** The lengths (seconds) their sources report, when they differ by more than 3 s: "3:12 / 3:40". Unknown lengths say nothing. */
export function lengthsDiffer(seconds: (number | null)[]): string | null {
  const known = seconds.filter((x): x is number => typeof x === 'number' && x > 0);
  if (known.length < 2 || Math.max(...known) - Math.min(...known) <= 3) return null;
  const fmt = (n: number) => `${Math.floor(n / 60)}:${String(Math.round(n % 60)).padStart(2, '0')}`;
  return known.map(fmt).join(' / ');
}
