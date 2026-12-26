import { writeFileSync } from 'node:fs';
import { it } from 'vitest';
import type { SyncRecord } from '@turbomusic/core';
import { plain, random, vectorFile, type Vector } from '../../../packages/core/test/vectors.ts';
import { buildLibrary, type Library } from '../src/lib/library.ts';
import { albumSubject, artistSubject, dateRange, eraSubject, makeChip, matchesAll, splitTyped, trackSubject, type Chip, type FilterKey } from '../src/lib/filters.ts';
import { ALBUM_SORTS, ARTIST_SORTS, artistRows, ERA_ITEM_SORTS, ERA_SORTS, eraRows, sortAlbums, sortArtists, sortEraItems, sortEras, type EraItem } from '../src/lib/listSort.ts';
import { sortTracks, TRACK_SORTS } from '../src/lib/trackSort.ts';
import { notesFor, noteParts, noteTextPlain, resolveEntity } from '../src/lib/entities.ts';
import { coverPool, droppedCover, planRemoveCover, withCoverKept } from '../src/lib/covers.ts';
import { lineups } from '../src/lib/queueGroups.ts';
import { runSearch } from '../src/lib/search.ts';
import { hiddenTrackIds, isHiddenAlbum, isHiddenArtist } from '../src/lib/unimported.ts';

type Data = Record<string, unknown>;
type Tables = Record<string, { id: string; deleted?: boolean; data: Data }[]>;
const rowsOf = (t: Tables): Record<string, Map<string, SyncRecord>> => Object.fromEntries(Object.entries(t).map(([table, rs]) => [table, new Map(rs.map((r) => [r.id, { table, updatedAt: 1, deviceId: '', deleted: !!r.deleted, id: r.id, data: r.data } as unknown as SyncRecord]))]));

/** The derived library as plain data: maps and repeated things as ids, everything else in full (fields nobody knows included). */
const shown = (l: Library) => ({
  tracks: l.tracks, preReleases: l.preReleases, albums: l.albums, artists: l.artists, eras: l.eras, singles: l.singles.map((t) => t.id), releases: l.releases, singleReleases: l.singleReleases,
  releaseNames: l.releaseNames, playlists: l.playlists, genres: l.genres, roles: l.roles, timeline: l.timeline, groups: l.groups, noteCategories: l.noteCategories, legacyNotes: l.legacyNotes, memoryLogs: l.memoryLogs,
  votes: l.votes.map((v) => v.id), logs: l.logs.map((x) => x.id), hiddenLogs: l.hiddenLogs.map((x) => x.id), albumRank: Object.fromEntries([...l.albumRank].map(([id, r]) => [id, { elo: r.elo, comparisons: r.comparisons }])), profile: l.profile, rules: l.rules,
});

const NAMES = ['Zoë', 'zebra', 'Ábel', 'abel', 'Track 10', 'Track 9', 'track 9', 'Æon', 'AC/DC', 'a-ha', '(What)', '!!!', 'ÉTÉ', 'été', '日本', 'Björk', 'bjork', 'Straße', 'Strasse', '  spaced  ', '', '2 Pac', '10 cc', "Don't", 'Dont', 'İstanbul', '\u{1F600} Smile', 'The End', 'the end', 'Ω'];

/** A made-up library with everything old versions of the app ever wrote into one. */
function messy(seed: number, size: number, settings: Data): Tables {
  const r = random(seed), pick = (n: number) => Math.floor(r() * n), one = <T,>(xs: T[]) => xs[pick(xs.length)], maybe = (p: number) => r() < p;
  const t: Tables = { artists: [], eras: [], albums: [], releases: [], tracks: [], playlists: [], groups: [], genres: [], roleCategories: [], timeline: [], votes: [], playbackLogs: [], profiles: [], notes: [], noteCategories: [], releaseNames: [], memoryLogs: [] };
  const nA = Math.max(3, size >> 2), nL = Math.max(3, size >> 2), nT = size, nR = Math.max(3, size >> 1), nE = 4;
  const artist = () => `a${pick(nA + 1)}`, album = () => `l${pick(nL + 1)}`, track = () => `t${pick(nT + 1)}`; // one past the end: a thing that is gone
  const date = () => one([null, '', '2019', '2019-05', '2020-01-31', '1999-12-31', '2024-02-29', 'soon']);
  const credits = () => Array.from({ length: pick(4) }, () => ({ artistId: maybe(0.1) ? '' : artist(), role: one([['Lead artist'], ['lead ARTIST', 'Producer'], ['Producer'], ['Featured artist'], [' featuring'], ['Lead artist', 'Featured artist'], []]) }));
  const cover = () => one([null, '', `c${pick(9)}`, `c${pick(9)}`]);
  const some = (f: () => string, n: number) => Array.from({ length: pick(n + 1) }, f);
  const later = () => (maybe(0.15) ? { fromTheFuture: { list: [1, 2.5, null, 'x'], on: true } } : {});
  for (let i = 0; i < nA; i++) t.artists.push({ id: `a${i}`, deleted: maybe(0.05), data: { name: one(NAMES), image: cover(), ...(maybe(0.3) ? { aliases: some(() => one(NAMES), 2) } : {}), ...(maybe(0.1) ? { hidden: true } : {}), ...later() } });
  for (let i = 0; i < nL; i++) t.albums.push({ id: `l${i}`, deleted: maybe(0.05), data: {
    title: one(NAMES), credits: credits(), genres: some(() => one(['Rap', 'rap', 'Pop', 'Hip hop']), 2), cover: cover(), ...(maybe(0.2) ? { artistId: artist() } : {}), ...(maybe(0.4) ? { covers: some(() => `c${pick(9)}`, 3) } : {}), ...(maybe(0.4) ? { coverPicked: maybe(0.5) } : {}),
    ...(maybe(0.2) ? { eraId: `e${pick(nE)}` } : {}), ...(maybe(0.4) ? { defaultReleaseId: `r${pick(nR + 1)}` } : {}), ...(maybe(0.2) ? { trackOrder: some(track, 4) } : {}), ...(maybe(0.15) ? { hidden: true } : {}), ...later() } });
  for (let i = 0; i < nR; i++) t.releases.push({ id: `r${i}`, deleted: maybe(0.05), data: { albumId: album(), title: one(['', ' ', 'Deluxe', 'Vinyl']), cover: cover(), releaseDate: date(), trackIds: [...new Set(some(track, 5))], ...(maybe(0.3) ? { single: maybe(0.5) } : {}), ...(maybe(0.3) ? { tags: some(() => one(['vinyl', 'Live', 'promo']), 2) } : {}), ...later() } });
  for (let i = 0; i < nT; i++) t.tracks.push({ id: `t${i}`, deleted: maybe(0.05), data: {
    title: one(NAMES), credits: credits(), genres: some(() => one(['Rap', 'Pop', 'Jazz']), 2), albums: maybe(0.2) ? [] : [...new Set(some(album, 2))].map((albumId) => ({ albumId, order: pick(4), ...(maybe(0.2) ? { title: 'Other name' } : {}) })), file: maybe(0.7) ? `f${i}` : null, memories: pick(4),
    initialRating: maybe(0.2) ? pick(11) : null, spotifyUrl: null, geniusUrl: null, youtubeMusicUrl: null, bitrate: null, bpm: null, key: null, syncWithAlbumCredits: maybe(0.6), queueRules: {}, ...(maybe(0.2) ? { cover: cover() } : {}), ...(maybe(0.2) ? { artistId: artist() } : {}), ...(maybe(0.3) ? { genresFromAlbum: maybe(0.5) } : {}),
    ...(maybe(0.15) ? { eraId: `e${pick(nE)}` } : {}), ...(maybe(0.4) ? { releaseDate: date() } : {}), ...(maybe(0.2) ? { aliases: some(() => one(NAMES), 2) } : {}), ...(maybe(0.12) ? { preReleaseOf: track() } : {}), ...(maybe(0.12) ? { versionOf: track() } : {}), ...(maybe(0.12) ? { primaryAudioFrom: track() } : {}), ...later() } });
  for (let i = 0; i < nE; i++) t.eras.push({ id: `e${i}`, data: { name: one(NAMES), description: null, cover: cover(), ...(maybe(0.8) ? { albumIds: some(album, 4), trackIds: some(track, 4) } : {}), ...(maybe(0.3) ? { playlistIds: ['p0'] } : {}) } });
  for (let i = 0; i < size * 8; i++) {
    const voter = () => `t${pick(seed === 3 ? nT + 1 : Math.ceil(nT * 0.6))}`; // the others stay unrated, so albums hold both
    const a = voter(), b = voter(), k = r(), timestamp = 1000 + pick(size * 4);
    const data: Data = k < 0.12 ? { trackAId: a, trackBId: '', winnerId: null, isEqual: false, boost: maybe(0.7) ? 1 : -1, timestamp } : k < 0.2 ? { trackAId: a, trackBId: b, winnerId: null, isEqual: true, timestamp }
      : k < 0.3 ? { ...(() => { const x = album(), y = album(); return { trackAId: x, trackBId: y, winnerId: maybe(0.5) ? x : y }; })(), isEqual: false, album: true, timestamp }
        : { trackAId: a, trackBId: b, winnerId: maybe(0.6) ? a : b, isEqual: false, timestamp, ...(maybe(0.15) ? { weight: 2.5 } : {}), ...(maybe(0.2) ? { order: true } : {}) };
    t.votes.push({ id: `v${i}`, deleted: maybe(0.03), data });
  }
  t.playlists.push({ id: 'p0', data: { name: 'Mix', description: null, cover: 'c1', createdAt: 1, trackIds: some(track, 6) } }, { id: 'p1', deleted: true, data: { name: 'Gone' } });
  const token = () => one([`{{artist:${artist()}}}`, `{{album:${album()}}}`, `{{track:${track()}}}`, `{{release:r${pick(nR)}}}`, `{{era:e${pick(nE)}}}`, '{{playlist:p0}}', '{{artist:a b}}', '{{nothing:x}}']);
  for (let i = 0; i < 5; i++) t.groups.push({ id: `g${i}`, data: { name: `Note ${i}`, description: `${maybe(0.5) ? 'Start ' : ''}${token()}${maybe(0.5) ? ' and ' : ''}${token()}${maybe(0.5) ? ' end' : ''}`, label: null, members: [{ entityType: one(['artist', 'album', 'track']), entityId: one([artist(), album(), track()]), showOnEntityPage: maybe(0.7) }] } });
  t.genres.push({ id: 'g1', data: { name: 'Hip Hop' } }, { id: 'g2', data: { name: 'Jazz' } }); t.roleCategories.push({ id: 'ro', data: { name: 'Lead artist', isRemovable: false } });
  t.releaseNames.push({ id: 'rn', data: { name: 'Deluxe' } }); t.noteCategories.push({ id: 'nc', data: { name: 'Bio' } }); t.memoryLogs.push({ id: 'm', data: { trackId: 't0', timestamp: 4 } }); t.timeline.push({ id: 'tl', data: { type: 'note', title: 'x', description: '', entityId: null, timestamp: 1 } });
  t.notes.push({ id: 'n', data: { entityType: 'artist', entityId: 'a0', label: 'x', content: 'y', isLinked: false, createdAt: 1 } });
  for (let i = 0; i < 4; i++) t.playbackLogs.push({ id: `pl${i}`, data: { trackId: track(), timestamp: i, duration: 10, sourceType: null, sourceId: null, isSkip: false, ...(maybe(0.4) ? { hidden: true } : {}) } });
  t.profiles.push({ id: '1', data: { name: 'p', theme: 'dark', accentColor: '#fff', playbackMode: 'local', settings, playbackRules: [{ trackAId: 't1', trackBId: 't2', playFirstOnShuffle: true, applyToAlbumSource: false }] } });
  return t;
}

/** A messy library in which some things are from the vault, some have only a link, and some wait for a source. */
function unofficial(seed: number, size: number): Tables {
  const t = messy(seed, size, {}), r = random(seed + 50), maybe = (p: number) => r() < p;
  const mark = (table: string, p: number, more: Data) => { for (const x of t[table]) if (maybe(p)) Object.assign(x.data, more); };
  mark('albums', 0.2, { vault: true }); mark('albums', 0.1, { needsSource: true }); mark('releases', 0.4, { vault: true }); mark('tracks', 0.15, { vault: true });
  mark('tracks', 0.5, { file: null }); mark('tracks', 0.2, { file: '' }); mark('tracks', 0.2, { youtubeMusicUrl: 'https://music.youtube.com/watch?v=x' });
  return t;
}

/** Everything that is asked about one library. */
function questions(tables: Tables, n: number, things: [string, string][]): Vector[] {
  const out: Vector[] = [];
  const lib = buildLibrary(rowsOf(tables));
  const ask = (op: string, more: Data, answer: unknown) => out.push({ op, in: { library: n, ...more }, out: answer });
  out.push({ op: 'library.build', in: { library: n, tables }, out: shown(lib) });
  const r = random(100 + n), pick = (k: number) => Math.floor(r() * k);
  const typed: [FilterKey, string][] = [['has', 'Audio'], ['has', 'cover'], ['has', 'memories'], ['has', 'rating'], ['has', 'nothing'], ['before', '2020-01-31'], ['after', '2020-01-31'], ['before', '2019-05'], ['after', '1999-12-31'], ['artist', 'zoë'], ['artist', 'b'], ['artist', 'BJORK'], ['album', 'track 9'], ['album', 'e'], ['era', 'abel'], ['era', 'a'], ['genre', 'hip hop'], ['genre', 'RAP'], ['tag', 'VINYL'], ['tag', 'zz'], ['before', '2019-06'], ['before', '2020-13'], ['after', '2019'], ['after', '2019-05-31'], ['rating', '>5'], ['rating', '7-9'], ['rating', '6'], ['rating', '<= 4.5'], ['rating', 'x'], ['artist', '  ']];
  const chips = typed.flatMap(([key, text]) => { const c = makeChip(lib, key, text); ask('library.chip', { key, text }, c); return c ? [c] : []; });
  for (const c of chips) ask('library.filter', { chips: [c] }, { tracks: lib.tracks.filter((t) => matchesAll([c], trackSubject(lib, t))).map((t) => t.id), albums: lib.albums.filter((a) => matchesAll([c], albumSubject(lib, a))).map((a) => a.id), artists: lib.artists.filter((a) => matchesAll([c], artistSubject(lib, a.id))).map((a) => a.id), eras: lib.eras.filter((e) => matchesAll([c], eraSubject(lib, e))).map((e) => e.id) });
  const plays = Object.fromEntries(lib.tracks.map((t, i) => [t.id, i % 4]));
  for (const dir of ['asc', 'desc'] as const) {
    for (const { value: key } of TRACK_SORTS) ask('library.sort', { list: 'tracks', key, dir, plays }, sortTracks(lib.tracks, key, dir, new Map(Object.entries(plays))).map((t) => t.id));
    for (const { value: key } of ALBUM_SORTS) ask('library.sort', { list: 'albums', key, dir }, sortAlbums(lib, lib.albums, key, dir).map((a) => a.id));
    for (const { value: key } of ARTIST_SORTS) ask('library.sort', { list: 'artists', key, dir }, sortArtists(artistRows(lib), key, dir).map((a) => a.id));
    for (const { value: key } of ERA_SORTS) ask('library.sort', { list: 'eras', key, dir }, sortEras(eraRows(lib), key, dir).map((e) => e.era.id));
    const e = lib.eras[0];
    if (e) { const items: EraItem[] = [...e.albumIds.flatMap((id) => { const album = lib.albumById.get(id); return album ? [{ kind: 'album' as const, id, album }] : []; }), ...e.trackIds.flatMap((id) => { const track = lib.trackById.get(id); return track ? [{ kind: 'single' as const, id, track }] : []; })]; for (const { value: key } of ERA_ITEM_SORTS) ask('library.sort', { list: 'era', id: e.id, key, dir }, sortEraItems(lib, items, key, dir).map((x) => x.id)); }
  }
  ask('library.rows', { list: 'artists' }, artistRows(lib)); ask('library.rows', { list: 'eras' }, eraRows(lib).map((x) => ({ id: x.era.id, albums: x.albums.map((a) => a.id), singles: x.singles.map((t) => t.id), cover: x.cover, newest: x.newest })));
  for (const q of ['', 'e', ' TRACK 9 ', 'zoë', 'artist: x', 'nothing here', 'end']) { const some: Chip[] = pick(2) && chips.length ? [chips[pick(chips.length)]] : []; const f = runSearch(lib, q, some); ask('library.search', { q, chips: some }, Object.fromEntries(Object.entries(f).map(([k, xs]) => [k, xs && (xs as { id: string }[]).map((x) => x.id)]))); }
  for (const hideVault of [false, true]) { const h = hiddenTrackIds(lib, hideVault); ask('library.leftOut', { hideVault }, { tracks: lib.tracks.filter((t) => h.has(t.id)).map((t) => t.id), albums: lib.albums.filter((a) => isHiddenAlbum(lib, a, hideVault)).map((a) => a.id), artists: lib.artists.filter((a) => isHiddenArtist(lib, a)).map((a) => a.id) }); }
  for (const [type, id] of things) { ask('library.entity', { type, id }, resolveEntity(lib, type, id)); ask('library.notesFor', { type, id }, notesFor(lib, type as 'artist', id).map((g) => g.id)); }
  // the queue as lineups: sources that are gone, songs that are gone, and names that look like a kind but are none
  const song = () => (pick(12) ? lib.tracks[pick(lib.tracks.length)]?.id ?? 'gone' : 'gone'), some = (k: number) => Array.from({ length: pick(k + 1) }, song);
  const from = () => ([{ type: 'album', id: lib.albums[pick(lib.albums.length)]?.id ?? null }, { type: 'album', id: 'gone' }, { type: 'playlist', id: lib.playlists[pick(lib.playlists.length)]?.id ?? 'gone' }, { type: 'track', id: null }, { type: 'shuffle', id: null },
    { type: 'search', id: ['Artist: Zoë', 'Search', null, 'Re:Zero', 'Era:  Two: parts', 'Rock & Roll: x'][pick(6)] }] as const)[pick(6)];
  for (let i = 0; i < 12; i++) {
    const user = some(6), words = ['Artist: Zoë', 'Album: X', 'Search', '']; const queue = { user, active: some(4), currentId: null, ...(pick(3) ? { parked: Array.from({ length: pick(4) }, () => ({ source: from(), ids: some(3) })) } : {}) };
    const labels = Object.fromEntries(user.filter(() => pick(4)).map((id) => [id, words[pick(4)]])), source = from();
    ask('library.lineups', { queue, source, labels }, lineups(lib, queue, source, labels));
  }
  for (const g of lib.groups) ask('library.note', { text: g.description }, { parts: noteParts(lib, g.description ?? ''), plain: noteTextPlain(lib, g.description ?? '') });
  return out;
}
const MADE_UP: [string, string][] = [['artist', 'a0'], ['album', 'l1'], ['track', 't0'], ['track', 't3'], ['era', 'e1'], ['release', 'r0'], ['release', 'r2'], ['playlist', 'p0'], ['playlist', 'p1'], ['track', 'gone'], ['planet', 'x']];

const FILE = new URL('../../../packages/core/test/library.vectors.json', import.meta.url);
vectorFile('library vectors', FILE, () => {
  const out: Vector[] = [];
  const calls = Object.fromEntries(Array.from({ length: 40 }, (_, i) => [`t${i}`, i % 5 !== 0]));
  // two songs at 10, one at 9.5 (no ten rank) and one at the bottom
  const tens: Tables = { tracks: ['a', 'b', 'c', 'd'].map((id) => ({ id, data: { title: id } })), profiles: [{ id: '1', data: { name: 'p', settings: { ratingModel: 'elo' } } }],
    votes: [['a', 20], ['b', 19], ['d', 20]].flatMap(([id, n]) => Array.from({ length: n as number }, (_, i) => ({ id: `${id}${i}`, data: { trackAId: id, trackBId: '', winnerId: null, isEqual: false, boost: 1, timestamp: i } }))) };
  const libraries: Tables[] = [messy(1, 14, {}), messy(2, 30, { ratingModel: 'elo' }), messy(3, 40, { ratingView: 'stretched', tenCalls: calls }), messy(4, 24, { ratingView: 'stretched' }), { tracks: [{ id: 't', data: { title: 'Alone' } }] }, {}, tens, unofficial(5, 36), unofficial(6, 60)];
  libraries.forEach((tables, n) => out.push(...questions(tables, n, MADE_UP)));
  for (const text of ['artist: Kendrick', '  HAS:audio', 'before :2019', 'just words', 'planet: x', 'rating:']) for (const scope of [null, 'eras', 'tracks'] as const) out.push({ op: 'library.typed', in: { text, scope }, out: splitTyped(text, scope ?? undefined) });
  for (const text of ['2019', '2019-2', '2019-02', '2020-02-29', '2019-02-29', '1900-02-29', '2000-2-9', '2019-00', '2019-04-31', '19', ' 2019 ', '2019-1-']) out.push({ op: 'library.dates', in: { text }, out: dateRange(text) });
  const al = { cover: 'x', covers: ['a', 'x', 'a'], coverPicked: false }, rs = [{ id: '1', cover: 'x' }, { id: '2', cover: null }, { id: '3', cover: 'z' }];
  for (const album of [al, { cover: null }, { cover: 'z' }]) for (const hash of ['x', 'z', 'new']) out.push({ op: 'library.covers', in: { album, releases: rs, hash }, out: { pool: coverPool(album, rs), kept: withCoverKept(album, rs, hash), without: planRemoveCover(album, rs, hash), dropped: droppedCover(album.cover, hash) } });
  return out;
});

// scripts/check-core.sh: the same questions about a COPY of a real library. The answers go to the given temporary file, never into the repository.
const copy = process.env.TURBOMUSIC_LIBRARY_COPY, answers = process.env.TURBOMUSIC_LIBRARY_ANSWERS;
it.runIf(copy && answers)('asks about a copy of a real library', () => {
  const { DatabaseSync } = process.getBuiltinModule('node:sqlite');
  const db = new DatabaseSync(copy!, { readOnly: true });
  const tables: Tables = {};
  for (const r of db.prepare('SELECT tbl, id, deleted, data FROM records ORDER BY seq').iterate() as Iterable<{ tbl: string; id: string; deleted: number; data: string }>) (tables[r.tbl] ??= []).push({ id: r.id, deleted: !!r.deleted, data: JSON.parse(r.data) as Data });
  db.close();
  if (!tables.tracks?.length) throw new Error('No tracks in that file. Use a backup made in Settings; a copied turbomusic.db needs its -wal file beside it.');
  const things = Object.entries({ artist: 'artists', album: 'albums', track: 'tracks', era: 'eras', release: 'releases', playlist: 'playlists' }).flatMap(([type, table]) => (tables[table] ?? []).slice(0, 200).map((x): [string, string] => [type, x.id]));
  writeFileSync(answers!, `[\n${questions(tables, 0, things).map((v) => JSON.stringify(plain(v))).join(',\n')}\n]\n`);
  console.log(Object.entries(tables).map(([t, rs]) => `${t} ${rs.length}`).join(', '));
}, 600_000);
