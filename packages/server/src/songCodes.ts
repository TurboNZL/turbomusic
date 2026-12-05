/**
 * Song codes (ISRC) and the same song on other services. A link on one service gives the code (Spotify reports it) and the
 * code gives the link on the other; Odesli (song.link) matches a link to the song's page elsewhere (YouTube Music).
 */
type Fetch = typeof fetch;

export interface SongLinks { spotify: string | null; youtubeMusic: string | null; youtube: string | null }

/** Reads Odesli's answer: the address of the song on each service it knows. */
export function parseSongLinks(json: unknown): SongLinks {
  const by = ((json as { linksByPlatform?: Record<string, { url?: unknown }> } | null)?.linksByPlatform) ?? {};
  const url = (k: string) => (typeof by[k]?.url === 'string' ? (by[k].url as string) : null);
  return { spotify: url('spotify'), youtubeMusic: url('youtubeMusic'), youtube: url('youtube') };
}

export async function songLinks(url: string, f: Fetch = fetch): Promise<SongLinks | null> {
  try {
    const res = await f(`https://api.song.link/v1-alpha.1/links?${new URLSearchParams({ url, userCountry: 'US', songIfSingle: 'true' })}`, { headers: { Accept: 'application/json' }, signal: AbortSignal.timeout(20_000) });
    if (!res.ok) return null;
    return parseSongLinks(await res.json().catch(() => null));
  } catch { return null; }
}

/** The 22-character id in an open.spotify.com/track link (or a spotify:track: uri). */
export function spotifyTrackId(link: string | null | undefined): string | null {
  const m = /(?:open\.spotify\.com\/(?:intl-[a-z]+\/)?track\/|spotify:track:)([A-Za-z0-9]{22})/.exec(link ?? '');
  return m ? m[1] : null;
}

export const cleanIsrc = (v: unknown): string | null => { const s = typeof v === 'string' ? v.replace(/[\s-]/g, '').toUpperCase() : ''; return /^[A-Z]{2}[A-Z0-9]{3}\d{7}$/.test(s) ? s : null; };
