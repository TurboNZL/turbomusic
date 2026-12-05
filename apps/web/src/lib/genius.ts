import { splitFeaturing } from './autofill.ts';

const part = (s: string) => s
  .normalize('NFD').replace(/[̀-ͯ]/g, '')
  .replace(/&/g, ' and ').replace(/['’`"“”.]/g, '')
  .replace(/[^A-Za-z0-9]+/g, '-').replace(/^-+|-+$/g, '');

/** Genius's address for a song, built on the spot: "Don toliver" + "Surreal" -> https://genius.com/Don-toliver-surreal-lyrics (first letter capital, the rest lower case). */
export function geniusUrl(artist: string, title: string): string {
  const slug = `${part(artist)}-${part(splitFeaturing(title).title || title)}-lyrics`.replace(/-+/g, '-').toLowerCase();
  return `https://genius.com/${slug.charAt(0).toUpperCase()}${slug.slice(1)}`;
}

export const geniusSearchUrl = (artist: string, title: string) => `https://genius.com/search?q=${encodeURIComponent(`${artist} ${splitFeaturing(title).title || title}`)}`;

export interface GeniusOption { label: string; url: string }

/** What the menu offers: the page for the lead artist, the same page under each of their other names (Kanye West / Ye), and a search as the fallback. */
export function geniusOptions(title: string, leadNames: string[][]): GeniusOption[] {
  const names = leadNames[0] ?? [];
  const out: GeniusOption[] = [];
  const seen = new Set<string>();
  for (const [i, n] of names.entries()) {
    const url = geniusUrl(n, title);
    if (seen.has(url)) continue;
    seen.add(url);
    out.push({ label: i === 0 ? 'Open the song page' : `Open the song page (as ${n})`, url });
  }
  if (names[0]) out.push({ label: 'Search Genius for it', url: geniusSearchUrl(names[0], title) });
  return out;
}
