import type { SpotifyImportTrack } from './api.ts';

const fold = (s: string) => s.normalize('NFKD').replace(/[̀-ͯ]/g, '').toLowerCase();
/** a title as Spotify and the library may spell it differently: no accents, no "(feat. X)", "- Remastered 2011", "[Explicit]", punctuation or "&" */
export function titleKey(title: string): string {
  return fold(title)
    .replace(/[([][^)\]]*(feat\.?|ft\.?|featuring|with|remaster|explicit|deluxe|version|edit|mono|stereo)[^)\]]*[)\]]/g, ' ')
    .replace(/\s+-\s+(.*(remaster|version|mono|stereo|edit|single).*)$/, ' ')
    .replace(/&/g, ' and ').replace(/[^a-z0-9]+/g, ' ').trim();
}
const words = (s: string) => new Set(fold(s).replace(/&/g, ' and ').split(/[^a-z0-9]+/).filter((w) => w.length > 1));

/**
 * The Spotify track that is this song, from a search's results: the title must be the same (spelling aside) and one of the song's artists must
 * be one of the track's. A track on the song's own album wins over the same song on a compilation, and a result with none of that is not a match.
 */
export function pickSpotifyMatch(song: { title: string; artists: string[]; album?: string | null }, found: SpotifyImportTrack[]): SpotifyImportTrack | null {
  const want = titleKey(song.title);
  if (!want) return null;
  const mine = new Set(song.artists.flatMap((a) => [...words(a)]));
  const album = song.album ? titleKey(song.album) : '';
  let best: { t: SpotifyImportTrack; score: number } | null = null;
  for (const t of found) {
    if (titleKey(t.title) !== want) continue;
    if (!t.artists.some((a) => [...words(a)].some((w) => mine.has(w)))) continue;
    const score = 3 + (album && titleKey(t.album) === album ? 3 : album && titleKey(t.album).includes(album) ? 1 : 0);
    if (!best || score > best.score) best = { t, score };
  }
  return best?.t ?? null;
}

/** The search text for a song: Spotify's field filters make it exact, the plain words are the fallback when the filters find nothing. */
export const spotifyQueries = (song: { title: string; artists: string[]; album?: string | null }) => {
  const clean = song.title.replace(/"/g, ' ');
  const artist = (song.artists[0] ?? '').replace(/"/g, ' ');
  return [`track:"${clean}" artist:"${artist}"${song.album ? ` album:"${song.album.replace(/"/g, ' ')}"` : ''}`, `${clean} ${artist}`.trim()];
};
