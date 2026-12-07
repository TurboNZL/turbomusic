import { describe, expect, it } from 'vitest';
import { pickSpotifyMatch, titleKey } from '../src/lib/spotifyMatch.ts';
import type { SpotifyImportTrack } from '../src/lib/api.ts';

const sp = (title: string, artists: string[], album: string, id = title): SpotifyImportTrack => ({ uri: `spotify:track:${id}`, id, title, artists, album, albumUri: null, albumArtist: null, durationMs: null, cover: null, releaseDate: null, trackNumber: null, isrc: null });

describe('titleKey', () => {
  it('ignores accents, feature tags, remaster tags and punctuation', () => {
    expect(titleKey('Café (feat. Someone)')).toBe(titleKey('cafe'));
    expect(titleKey('Song - Remastered 2011')).toBe('song');
    expect(titleKey('Rock & Roll [Explicit]')).toBe(titleKey('Rock and Roll'));
  });
  it('keeps a live or acoustic version a different song', () => {
    expect(titleKey('Song (Live)')).not.toBe(titleKey('Song'));
  });
});

describe('pickSpotifyMatch', () => {
  const song = { title: 'Surreal', artists: ['Don Toliver'], album: 'Life of a Don' };
  it('prefers the copy on the song\'s own album', () => {
    const got = pickSpotifyMatch(song, [sp('Surreal', ['Don Toliver'], 'Hits 2021', 'a'), sp('Surreal', ['Don Toliver'], 'Life of a Don', 'b')]);
    expect(got?.id).toBe('b');
  });
  it('needs the same title and a shared artist', () => {
    expect(pickSpotifyMatch(song, [sp('Surreal Dreams', ['Don Toliver'], 'Life of a Don')])).toBeNull();
    expect(pickSpotifyMatch(song, [sp('Surreal', ['Someone Else'], 'Life of a Don')])).toBeNull();
    expect(pickSpotifyMatch(song, [])).toBeNull();
  });
  it('still matches a song on a different album when nothing better exists', () => {
    expect(pickSpotifyMatch(song, [sp('Surreal', ['Don Toliver', 'Guest'], 'Other', 'x')])?.id).toBe('x');
  });
});
