/**
 * Embed mode: `?turbo-embed=1&turbo-look=…&turbo-theme=…&turbo-glass=…&turbo-layout=…&turbo-scale=…` draws this page with that look
 * WITHOUT saving it (a plugin's preview window shows a page the way it looked when a note was made). Nothing else of the app
 * changes; main.tsx skips the start-up jobs a second copy of the app must not run (plugins, Connect, Spotify, presence).
 * App-owned (not part of the engine's `plugins` module): the keys map onto this app's settings.
 */
export interface EmbedLook { ui?: string; theme?: string; glass?: string; layout?: string; uiScale?: number }

const params = () => { try { return new URLSearchParams(location.search); } catch { return new URLSearchParams(); } };

export const isEmbedded = (): boolean => params().get('turbo-embed') === '1';

/** The look the address asks for (only the keys it names). */
export function embedLook(): EmbedLook | null {
  const p = params();
  if (p.get('turbo-embed') !== '1') return null;
  const o: EmbedLook = {};
  const look = p.get('turbo-look'); if (look) o.ui = look;
  const theme = p.get('turbo-theme'); if (theme) o.theme = theme;
  const glass = p.get('turbo-glass'); if (glass) o.glass = glass;
  const layout = p.get('turbo-layout'); if (layout) o.layout = layout;
  const scale = Number(p.get('turbo-scale')); if (scale >= 0.5 && scale <= 2) o.uiScale = scale;
  return o;
}

/** The address of `path` drawn with `look` (pure: the caller decides which keys are still valid). */
export function embedUrl(origin: string, path: string, look: EmbedLook): string {
  const u = new URL(path, origin);
  u.searchParams.set('turbo-embed', '1');
  if (look.ui) u.searchParams.set('turbo-look', look.ui);
  if (look.theme) u.searchParams.set('turbo-theme', look.theme);
  if (look.glass) u.searchParams.set('turbo-glass', look.glass);
  if (look.layout) u.searchParams.set('turbo-layout', look.layout);
  if (look.uiScale) u.searchParams.set('turbo-scale', String(look.uiScale));
  return u.toString();
}
