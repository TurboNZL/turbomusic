import { describe, expect, it } from 'vitest';
import type { SyncRecord } from '@turbomusic/core';
import { buildLibrary } from '../src/lib/library.ts';
import { entityCheckup } from '../src/lib/entityHealth.ts';

const rec = (table: string, id: string, data: object): SyncRecord => ({ table: table as never, id, updatedAt: 1, deviceId: 'd', deleted: false, data: data as never });
const rows = (...rs: SyncRecord[]) => {
  const out: Record<string, Map<string, SyncRecord>> = Object.fromEntries(['artists', 'eras', 'noteCategories', 'albums', 'releases', 'tracks', 'playlists', 'groups', 'genres', 'roleCategories', 'timeline', 'votes', 'playbackLogs', 'profiles', 'notes', 'memoryLogs', 'releaseNames'].map((t) => [t, new Map()]));
  for (const r of rs) out[r.table].set(r.id, r);
  return out as never;
};
const lead = [{ artistId: 'a', role: ['Lead artist'] }];
const track = (title: string, albumId: string, extra: object = {}) => ({ title, credits: lead, genres: ['Rap'], albums: [{ albumId, order: 0 }], file: 'f', syncWithAlbumCredits: false, ...extra });

describe('entityCheckup', () => {
  const lib = buildLibrary(rows(
    rec('artists', 'a', { name: 'A', image: 'img' }),
    rec('albums', 'good', { title: 'Good', credits: lead, genres: ['Rap'], cover: 'c' }), rec('albums', 'bad', { title: 'Bad', credits: lead, genres: [], cover: null }),
    rec('releases', 'r1', { albumId: 'good', title: 'Good', cover: 'c', releaseDate: '2020-01-01', trackIds: ['t1'] }),
    rec('releases', 'r2', { albumId: 'bad', title: 'Bad', cover: null, releaseDate: null, trackIds: ['t2'] }),
    rec('tracks', 't1', track('One', 'good', { youtubeMusicUrl: 'https://music.youtube.com/watch?v=1', spotifyUrl: 'https://open.spotify.com/track/aaaaaaaaaaaaaaaaaaaaaa' })),
    rec('tracks', 't2', track('Two', 'bad', { file: null })),
  ));
  it('passes an album that has everything', () => {
    const c = entityCheckup(lib, 'album', 'good')!;
    expect(c.rows.length).toBeGreaterThan(5);
    expect(c.rows.filter((r) => !r.ok).map((r) => r.id)).toEqual([]);
    expect(c.passing).toBe(c.total);
  });
  it('lists what an incomplete album lacks, and only its own songs', () => {
    const c = entityCheckup(lib, 'album', 'bad')!;
    const failing = c.rows.filter((r) => !r.ok).map((r) => r.id);
    expect(failing).toEqual(expect.arrayContaining(['no-audio', 'no-youtube', 'no-spotify', 'album-no-cover', 'album-no-genre', 'release-no-date']));
    expect(c.rows.find((r) => r.id === 'no-audio')!.items.map((i) => i.id)).toEqual(['t2']);
  });
  it('a track checks only itself', () => {
    expect(entityCheckup(lib, 'track', 't1')!.rows.filter((r) => !r.ok)).toEqual([]);
    expect(entityCheckup(lib, 'track', 'nope')).toBeNull();
  });
  it('an artist covers every album and song credited to them', () => {
    const c = entityCheckup(lib, 'artist', 'a')!;
    expect(c.rows.find((r) => r.id === 'no-spotify')!.items.map((i) => i.id)).toEqual(['t2']);
  });
});
