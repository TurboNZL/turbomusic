import { chmodSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

/**
 * The move to the native desktop app (native/desktop): it takes this app's place through this app's own updates, under the same name. Its feed is
 * `native-deb-linux.yml`, beside `latest-linux.yml`. An install only looks there when nothing can be lost: see `mayMove`. Everything else goes on as before.
 * Never publish a `native-linux.yml`: AppImages of v2026.12.167 look there, and one without an AppImage in it would keep them from every later update.
 */
export const NATIVE_CHANNEL = 'native-deb';
/** Said beside the button, before anybody presses it. */
export const MOVE_NOTE = 'This update is the new TurboMusic for Linux. Your server and look come along. Ranking, stats, playlists, notes, editing, imports, songs kept offline and Discord are not in it yet: use TurboMusic in the browser for those.';
export const HANDOVER_FILE = 'native.json';

export interface Situation { platform: string; arch: string; edition: 'full' | 'app'; /** installed as a .deb; an AppImage stays */ deb: boolean; /** this app runs a library server */ serverModule: boolean; /** the page: connected to a server and every change sent (apps/web/src/lib/handover.ts) */ sent: boolean }
export const mayMove = (s: Situation): boolean => s.platform === 'linux' && s.arch === 'x64' && s.edition === 'full' && s.deb && !s.serverModule && s.sent;

/** What the page wants the native app to find, checked and written so that only this user can read it (it holds the token). Empty: taken away. */
export function writeHandover(userData: string, json: unknown): boolean {
  const file = join(userData, HANDOVER_FILE);
  if (typeof json !== 'string' || json.length > 20_000) return false;
  if (!json) { rmSync(file, { force: true }); return false; }
  let h: { v?: unknown; server?: { url?: unknown; token?: unknown } };
  try { h = JSON.parse(json) as typeof h; } catch { return false; }
  if (h.v !== 1 || typeof h.server?.url !== 'string' || typeof h.server.token !== 'string') return false;
  const tmp = `${file}.new`;
  writeFileSync(tmp, JSON.stringify(h), { mode: 0o600 });
  chmodSync(tmp, 0o600);
  renameSync(tmp, file);
  return true;
}
