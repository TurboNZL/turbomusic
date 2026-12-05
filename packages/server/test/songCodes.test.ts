import { describe, expect, it } from 'vitest';
import { cleanIsrc, parseSongLinks, songLinks, spotifyTrackId } from '../src/songCodes.ts';

describe('song codes', () => {
  it('reads the links Odesli returns', () => {
    const l = parseSongLinks({ linksByPlatform: { spotify: { url: 'https://open.spotify.com/track/abc' }, youtubeMusic: { url: 'https://music.youtube.com/watch?v=x' } } });
    expect(l).toEqual({ spotify: 'https://open.spotify.com/track/abc', youtubeMusic: 'https://music.youtube.com/watch?v=x', youtube: null });
    expect(parseSongLinks(null).spotify).toBeNull();
  });
  it('asks Odesli with the link and returns null on a refusal', async () => {
    let asked = '';
    const ok = (async (u: string) => { asked = u; return new Response(JSON.stringify({ linksByPlatform: { youtubeMusic: { url: 'https://music.youtube.com/watch?v=y' } } })); }) as unknown as typeof fetch;
    expect((await songLinks('https://open.spotify.com/track/abc', ok))?.youtubeMusic).toBe('https://music.youtube.com/watch?v=y');
    expect(asked).toContain('url=https%3A%2F%2Fopen.spotify.com%2Ftrack%2Fabc');
    expect(await songLinks('x', (async () => new Response('no', { status: 429 })) as unknown as typeof fetch)).toBeNull();
  });
  it('finds the track id and validates codes', () => {
    expect(spotifyTrackId('https://open.spotify.com/intl-de/track/4cOdK2wGLETKBW3PvgPWqT?si=1')).toBe('4cOdK2wGLETKBW3PvgPWqT');
    expect(spotifyTrackId('https://example.com')).toBeNull();
    expect(cleanIsrc('us-rc1 76 00012')).toBe('USRC17600012');
    expect(cleanIsrc('nope')).toBeNull();
  });
});
