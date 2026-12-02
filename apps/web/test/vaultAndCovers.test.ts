import { describe, expect, it } from 'vitest';
import type { AlbumData, SyncRecord } from '@turbomusic/core';
import { buildLibrary } from '../src/lib/library.ts';
import { planMoveReleaseToNewAlbum } from '../src/lib/releaseOps.ts';
import { parseYears, sortVault, vaultOf, yearsLabel } from '../src/lib/vault.ts';

const rec = (table: string, id: string, data: object): SyncRecord => ({ table: table as never, id, updatedAt: 1, deviceId: 'd', deleted: false, data: data as never });
const rows = (...rs: SyncRecord[]) => {
  const out: Record<string, Map<string, SyncRecord>> = Object.fromEntries(['artists', 'eras', 'noteCategories', 'albums', 'releases', 'tracks', 'playlists', 'groups', 'genres', 'roleCategories', 'timeline', 'votes', 'playbackLogs', 'profiles', 'notes'].map((t) => [t, new Map()]));
  for (const r of rs) out[r.table].set(r.id, r);
  return out;
};
const lead = [{ artistId: 'a', role: ['Lead artist'] }];
const track = (title: string, extra: object = {}) => ({ title, credits: lead, genres: [], albums: [], file: null, initialRating: null, spotifyUrl: null, geniusUrl: null, youtubeMusicUrl: null, bitrate: null, memories: 0, syncWithAlbumCredits: true, ...extra });
const albumRaw = { title: 'DIRB', credits: lead, genres: [], cover: null, covers: [], defaultReleaseId: 'def', trackOrder: ['t1', 't2', 'promo'] };
const data = () => rows(
  rec('artists', 'a', { name: 'Don', image: null }),
  rec('albums', 'al', albumRaw),
  rec('releases', 'def', { albumId: 'al', title: '', cover: 'default-art', releaseDate: '2024-01-01', trackIds: ['t1', 't2'] }),
  rec('releases', 'dlx', { albumId: 'al', title: 'Deluxe', cover: 'deluxe-art', releaseDate: '2024-06-01', trackIds: ['t1', 't2', 'promo'] }),
  // a release marked as a single that holds two songs is an ordinary release
  rec('releases', 'bad', { albumId: 'al', title: 'Odd', cover: null, releaseDate: null, trackIds: ['t1', 't2'], single: true }),
  rec('releases', 'sr', { albumId: 'al', title: '', cover: 'single-art', releaseDate: '2024-03-01', trackIds: ['t1'], single: true }),
  rec('releases', 'sp', { albumId: 'al', title: '', cover: 'promo-art', releaseDate: '2024-02-01', trackIds: ['promo'], single: true }),
  rec('tracks', 't1', track('Do It Right', { albums: [{ albumId: 'al', order: 0 }] })),
  rec('tracks', 't2', track('Other', { albums: [{ albumId: 'al', order: 1 }] })),
  rec('tracks', 'promo', track('Promo single', { albums: [{ albumId: 'al', order: 2 }] })),
);

describe('single releases and covers', () => {
  const lib = buildLibrary(data());
  it('only a release of exactly one song is a single', () => {
    expect(lib.singleReleases.map((r) => r.id).sort()).toEqual(['sp', 'sr']);
    expect(lib.releases.map((r) => r.id)).toContain('bad');
  });
  it('a song on the default release shows the album cover in the playbar and the single cover on the Singles views', () => {
    const t = lib.trackById.get('t1')!;
    expect(t.cover).toBe('default-art');
    expect(t.singleCover).toBe('single-art');
  });
  it('a promo single left off the default release shows its single cover everywhere', () => {
    const t = lib.trackById.get('promo')!;
    expect(t.cover).toBe('promo-art');
    expect(t.singleCover).toBe('promo-art');
  });
  it('a song without a single keeps the album cover', () => {
    const t = lib.trackById.get('t2')!;
    expect(t.cover).toBe('default-art');
    expect(t.singleCover).toBe('default-art');
  });
});

describe('moving a release into its own album', () => {
  const lib = buildLibrary(data());
  const raw = (id: string) => data().tracks.get(id)?.data as { albums?: { albumId: string; order: number }[] };
  it('songs another release of the old album holds (a single included) stay on both albums', () => {
    const plan = planMoveReleaseToNewAlbum(lib, 'dlx', 'new', 'Deluxe project', raw, albumRaw as unknown as AlbumData)!;
    expect(plan.album.title).toBe('Deluxe project');
    expect(plan.album.cover).toBe('deluxe-art');
    expect(plan.album.defaultReleaseId).toBe('dlx');
    expect(plan.album.trackOrder).toEqual(['t1', 't2', 'promo']);
    const by = Object.fromEntries(plan.trackPatches.map((p) => [p.id, p.albums.map((l) => l.albumId)]));
    expect(by.t1).toEqual(['al', 'new']); // the default release still holds it
    expect(by.promo).toEqual(['al', 'new']); // the album's own single release of it keeps it there too
    expect(plan.leavesEmpty).toBe(false);
    expect(plan.releasePatch.albumId).toBe('new');
    expect(plan.oldAlbumPatch.trackOrder).toBeDefined();
  });
});

describe('vault', () => {
  it('an album marked from the vault, a vault single and songs only vault releases hold are vault', () => {
    const r = data();
    r.albums.set('al', rec('albums', 'al', { ...albumRaw, vault: true }));
    const v = vaultOf(buildLibrary(r));
    expect(v.albums.has('al')).toBe(true);
    expect(v.tracks.has('t1')).toBe(true);
  });
  it('years are read, shown and sorted year to year; undated ones come last', () => {
    expect(parseYears('2016-2018')).toEqual([2016, 2018]);
    expect(parseYears('2019')).toEqual([2019, 2019]);
    expect(parseYears('later')).toBeNull();
    expect(yearsLabel('2016 – 2018')).toBe('2016–2018');
    const xs = [{ title: 'no years' }, { title: 'late', vaultYears: '2021' }, { title: 'span', vaultYears: '2016-2018' }, { title: 'dated', releaseDate: '2017-05-01' }];
    expect(sortVault(xs).map((x) => x.title)).toEqual(['span', 'dated', 'late', 'no years']);
    expect(sortVault(xs, true).map((x) => x.title)).toEqual(['late', 'dated', 'span', 'no years']);
  });
});
