import { newId } from '@turbomusic/core';
import { cleanBands } from './eqPresets.ts';

/** Per-device settings (never synced): where the server is, who we are, how it looks. */
export interface DeviceSettings {
  deviceId: string;
  /** how this device is listed in Connect; '' = guessed from the browser */
  deviceName: string;
  /** '' = same origin (dev proxy, or the server serving this app) */
  serverUrl: string;
  token: string;
  /** serverUrl/token were filled in by the desktop app because a server edition is installed on this computer; they go away again if that server does */
  serverAuto?: boolean;
  /** a Cloudflare Access service token (CF-Access-Client-Id / -Secret) for a server behind Cloudflare Access; blank when none */
  cfAccessId: string;
  cfAccessSecret: string;
  /** colour theme: a palette id, or "system" (the turbothemes package lists them) */
  theme: string;
  /** UI style: shape, type and motion (a style id) */
  ui: string;
  /** where the pages are listed; independent of the look */
  layout: string;
  /** look for newer themes online (the turbothemes repository) and use them without an app update */
  themeUpdates: boolean;
  /** a GitHub token with read access to the themes repository, if that is private; '' = none */
  themesToken: string;
  /** a GitHub token for theme packs kept in a private repository (Settings > Appearance > Extra looks) */
  packsToken: string;
  /** Liquid Glass variant: Regular adapts to what is behind it, Clear is see-through with a dimming layer */
  glass: 'clear' | 'real';
  /** Liquid Glass: a strand of glass joins a button to the menu it opens (approximation; switch off if it lags) */
  neck: boolean;
  /** picture behind the page; the picture itself is kept apart (turbothemes keeps it in localStorage) */
  wallpaper: boolean;
  wallpaperDarkness: number;
  /** Appearance: every choice applies at once instead of waiting for a click on the preview */
  appearanceAuto: boolean;
  wallpaperCustom: boolean;
  /** the Storage limiter: off by default. When on, locally cached audio stops at `storageLimitMb` */
  storageLimitOn: boolean;
  /** the size of that cap, in MB */
  storageLimitMb: number;
  /** when the limit is reached, drop the least recently played offline tracks instead of stopping */
  evictOldest: boolean;
  /** leave vault songs, singles and albums out of the Albums, Singles and Tracks lists (the Hidden switch there shows them) */
  hideVault: boolean;
  /** equaliser in the player (lib/eq.ts): on/off, bass shelf in dB, ten band gains in dB (lib/eqPresets.ts), overall level in dB */
  eqOn: boolean;
  eqBass: number;
  /** "Softer highs": dB taken off the top end (hi-hats, sibilance) on top of whatever preset or curve is chosen, 0..9 */
  eqSoft: number;
  eqBands: number[];
  eqPreamp: number;
  /** crossfade between tracks, in seconds (0 = off); a playback rule can set its own for one pair of tracks */
  crossfade: number;
  /** Spotify Connect device this app sends tracks to (id from the account's device list; '' = none) and its name for display */
  spotifyDeviceId: string;
  spotifyDeviceName: string;
  /** play tracks that have a Spotify link but no audio file through Spotify */
  spotifyAuto: boolean;
  /** be a Spotify device in this app (Spotify's Web Playback SDK plays the audio in the page); needs Widevine and a secure page */
  spotifySdk: boolean;
  /** when the Spotify device is the server's Soloist and it beams its sound (server/src/beam.ts), play that stream on this device */
  spotifyBeam: boolean;
  /** silently play the song on the server's Soloist while it plays from a file here, so Spotify counts the stream (lib/spotifyMirror.ts) */
  spotifyMirror: boolean;
  /** bit rate (kbps) of audio saved for offline use; 0 = keep the original file. The server makes the smaller copy once (ffmpeg) */
  offlineKbps: number;
  /** play the copy kept on this device when there is one (true), or always stream from the server (false) */
  preferLocalCopy: boolean;
  /** playing a track from search results queues every other result after it; off = only that track is played and the queue stays as it was */
  searchPlaysAll: boolean;
  /** playing a song from another list replaces the waiting lineup instead of setting it aside under the new one */
  playReplacesLineup: boolean;
  /** the order of the pages in the navigation (their addresses), and which of them are tabs on a phone (lib/navOrder.ts); unset = the defaults */
  navOrder?: string[];
  phoneTabs?: string[];
  /** Rank: only compare songs that have audio, so every card can be previewed */
  rankWithAudio: boolean;
  /** phones: Rank keeps the cards, the answer buttons and the swipes in the lower half where one thumb reaches ('right' hand, 'left' hand, or 'off') */
  rankThumb: 'right' | 'left' | 'off';
  /** which side the minimise / maximise / close buttons of the theme-drawn window frame sit on; auto = what the look does */
  windowButtons: 'auto' | 'left' | 'right';
  /** test bench: draw the Add menu with the liquid-glass kit's own React component (turboengine-extras/liquid-kit-react) */
  kitMenus: boolean;
  /** test bench: Liquid Glass popups drawn by the engine's TypeScript port of the kit's popup (menus opened from a button) instead of the CSS unfold */
  kitPopups: boolean;
  /** clear the top-bar search when you leave the search page */
  searchAutoClear: boolean;
  /** playlists can be kept in step with a Spotify playlist (the choice sits in each playlist's Edit dialog) */
  playlistSync: boolean;
  /** the size of the interface: a multiplier of the text size everything is drawn from (1 = normal) */
  uiScale: number;
  /** the full-screen player: what it opens with (lyrics on or off; the controls: none, the play bar, or all of them), and whether it instead reopens as it was left */
  nowLyrics: boolean;
  nowControls: 'none' | 'bar' | 'full';
  nowRemember: boolean;
  /** vibration feedback on presses (the Android app and phones that support it) */
  haptics: boolean;
}

const KEY = 'turbomusic.settings';

/** What the Electron desktop app (apps/electron) puts on `window`. Absent in a browser. */
export interface TurboMusicDesktop {
  token: string; version: string; dataDir: string; platform: string; desktopEnv?: string; port: number;
  /** "app" = the window-only edition: no library folder here, the library is on a server (Settings > Server) */
  edition?: 'full' | 'app';
  /** this app runs its own library server (the server module is installed) */
  serverModule?: boolean;
  setServerModule?(on: boolean): Promise<boolean>;
  /** a server edition installed on this computer (the app edition connects to it by itself); token '' = it is there but its token is private */
  localServer?: { url: string; token: string } | null;
  findLocalServer?(askAdmin?: boolean): Promise<{ url: string; token: string } | null>;
  /** TurboMusic Server as its own app: get it from the release, install it (the system asks for the password), start, stop, update */
  serverApp?: {
    info(): Promise<{ supported: boolean; kind: 'deb' | 'exe' | 'appimage' | null; installed: string; running: boolean; latest: string; canControl: boolean; service: string }>;
    state(): Promise<{ phase: 'idle' | 'checking' | 'downloading' | 'ready' | 'installing' | 'done' | 'error'; version?: string; percent?: number; message?: string; command?: string; file?: string }>;
    check(): Promise<{ supported: boolean; kind: 'deb' | 'exe' | 'appimage' | null; installed: string; running: boolean; latest: string; canControl: boolean; service: string }>;
    fetch(): Promise<void>;
    install(): Promise<void>;
    control(action: 'start' | 'stop' | 'restart'): Promise<{ ok: boolean; message: string }>;
    onState(cb: (s: { phase: 'idle' | 'checking' | 'downloading' | 'ready' | 'installing' | 'done' | 'error'; version?: string; percent?: number; message?: string; command?: string; file?: string }) => void): () => void;
  };
  /** the window's title bar is drawn by the page (a setting of the app, applied at start) */
  customFrame?: boolean;
  windowControl?(action: 'minimize' | 'maximize' | 'close'): void;
  setCustomFrame?(on: boolean): Promise<void>;
  onWindowState?(cb: (maximized: boolean) => void): () => void;
  /** the Cloudflare Access service token for the library server: the main process adds it to every request to that address */
  setAccess?(serverUrl: string, id: string, secret: string): void;
  /** what the native app that will take this one's place should find ('' = nothing), and whether it may (lib/handover.ts) */
  handover?(json: string, sent: boolean): void;
  chooseLibraryFolder(): Promise<string | null>;
  showLibraryFolder(): Promise<void>;
  /** Discord Rich Presence (the app's main process talks to the local Discord client) */
  setPresence(p: { title: string; artist: string; album: string; duration: number; position: number; playing: boolean } | null): void;
  /** what Chromium got for painting: hardware (GPU) or software */
  getGpu?(): Promise<unknown>;
  setGpu?(mode: string): Promise<void>;
  gpuReport?(): Promise<string>;
  openGpuPage?(): void;
  getGraphics?(): Promise<{ hardware: boolean; summary: string; detail: string }>;
  /** moving an installed app from the settings folder of its first name to the current one (the next start does the renaming) */
  migration?: {
    info(): Promise<MigrationInfo>;
    run(): Promise<boolean>;
    dismiss(): Promise<void>;
  };
  getDiscord(): Promise<DiscordInfo>;
  setDiscord(patch: { discordEnabled?: boolean; discordClientId?: string }): Promise<DiscordInfo>;
  updates: import('./native.ts').NativeUpdates;
}
export interface MigrationInfo {
  supported: boolean;
  plan: { needed: boolean; from: string; to: string; blocked?: string; repoint: { file: string; key: string; from: string; to: string }[]; untouched: { file: string; key: string; value: string }[] } | null;
  last: { ok: boolean; at: number; from: string; to: string; done: string[]; error?: string; rolledBack?: boolean } | null;
}
export type DiscordInfo = { discordEnabled: boolean; discordClientId: string; builtIn?: boolean; status: 'off' | 'no-id' | 'connecting' | 'connected'; detail?: string; sockets?: string[] };
export const desktop = (): TurboMusicDesktop | undefined => (typeof window === 'undefined' ? undefined : (window as unknown as { turbomusicDesktop?: TurboMusicDesktop }).turbomusicDesktop);

export function loadSettings(): DeviceSettings {
  let saved: Partial<DeviceSettings> = {};
  try { saved = JSON.parse(localStorage.getItem(KEY) ?? '{}'); } catch { /* storage blocked */ }
  const s: DeviceSettings = {
    deviceId: newId(), deviceName: '', serverUrl: '', token: '', cfAccessId: '', cfAccessSecret: '', theme: 'purple', ui: 'liquid', layout: 'dock', themeUpdates: true, themesToken: '', packsToken: '', glass: 'clear', neck: false, wallpaper: false, wallpaperDarkness: 0.45, appearanceAuto: false, wallpaperCustom: false, storageLimitOn: false, storageLimitMb: 2048, evictOldest: false, hideVault: true, eqOn: false, eqBass: 4, eqSoft: 0, eqBands: cleanBands([]), eqPreamp: 0, crossfade: 0, haptics: true, spotifyDeviceId: '', spotifyDeviceName: '', spotifyAuto: true, spotifySdk: false, spotifyBeam: true, spotifyMirror: false, offlineKbps: 0, preferLocalCopy: true, searchPlaysAll: false, playReplacesLineup: false, rankWithAudio: true, rankThumb: 'right', windowButtons: 'auto', kitMenus: false, kitPopups: false, searchAutoClear: false, playlistSync: false, uiScale: 1, nowLyrics: true, nowControls: 'bar', nowRemember: false, ...saved,
  };
  moveFeedbackSettings(s as DeviceSettings & Record<string, unknown>);
  s.eqBands = cleanBands(s.eqBands);
  s.eqPreamp = Math.min(12, Math.max(-12, Number(s.eqPreamp) || 0));
  s.crossfade = Math.min(12, Math.max(0, Number(s.crossfade) || 0));
  // the first version's look was called "dyad" for a few builds
  if (s.ui === 'dyad') s.ui = 'toolbar';
  // before layouts existed, the first-version look also meant its toolbar arrangement
  if (!saved.layout && s.ui === 'toolbar') s.layout = 'toolbar';
  if (typeof s.layout !== 'string' || !s.layout) s.layout = 'dock'; // an id the themes no longer have falls back to the default layout when applied
  if (s.theme === 'dyad') s.theme = 'zinc';
  // "Match this device" is gone: old installs that had it get the dark default
  if (s.theme === 'auto') s.theme = 'purple';
  if (s.ui === 'auto') s.ui = 'liquid';
  if (s.glass !== 'real') s.glass = 'clear'; // regular and water no longer exist
  s.kitPopups = false; // that test is retired: only the kit's own menu is left as a test (owner, 14 Dec)
  // a fresh desktop app is already connected to its own server: no address or token to type
  if (!s.token && desktop()?.token) s.token = desktop()!.token;
  // the app edition and a server edition on the same computer act as one program; removing either half undoes this on the next start
  const local = desktop()?.edition === 'app' ? desktop()?.localServer : null;
  if (local && !s.serverUrl && local.token) { s.serverUrl = local.url; s.token = local.token; s.serverAuto = true; }
  else if (s.serverAuto && !local?.token) { s.serverUrl = ''; s.token = ''; s.serverAuto = false; }
  saveSettings(s);
  return s;
}

/**
 * The feedback toolbar used to be built in and kept its switch, repository and token in these settings. It is a downloadable
 * plugin now (turboengine-extras Plugins/feedback-toolbar) that keeps them in its own plugin storage, so they move there once.
 */
function moveFeedbackSettings(s: Record<string, unknown>) {
  const moves: [string, string][] = [['feedbackOn', 'on'], ['feedbackRepo', 'repo'], ['feedbackToken', 'token']];
  for (const [from, to] of moves) {
    if (!(from in s)) continue;
    const key = `turbo.plugin.feedback.${to}`;
    try { if (localStorage.getItem(key) === null && s[from] !== '' && s[from] !== undefined) localStorage.setItem(key, JSON.stringify(s[from])); } catch { /* storage blocked */ }
    delete s[from];
  }
}

export function saveSettings(s: DeviceSettings) {
  try { localStorage.setItem(KEY, JSON.stringify(s)); } catch { /* storage blocked */ }
}
