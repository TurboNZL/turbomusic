import type { DeviceSettings } from './settings.ts';
import { desktop } from './settings.ts';
import { eqConfig } from './eqConfig.ts';
import { bassAt, EQ_FREQS, EQ_RANGE_DB } from './eqPresets.ts';
import { getMeta } from './idb.ts';
import { useStore } from './store.ts';

/**
 * The desktop app is going to be the native one (native/desktop). It comes as an ordinary update, and this is what it finds on its first start: where the
 * server is and how this device was set, in the native app's own words (`Settings` in native/desktop/src/app.rs reads the same file).
 */
export interface Handover { v: 1; server: { url: string; token: string; access: [string, string] | null }; palette: string; zoom: number; volume: number; crossfade: number; bands: number[]; /** songs kept offline by this app */ kept: number }

/** null: there is no server, so the library lives in this app alone and it must not be replaced. */
export function handover(s: DeviceSettings, volume: number, kept: number): Handover | null {
  if (!/^https?:\/\//.test(s.serverUrl) || !s.token) return null;
  const eq = eqConfig(s);
  // the native equaliser has the ten bands only: the bass shelf goes into them
  const bands = EQ_FREQS.map((hz, i) => (eq.on ? Math.round(Math.max(-EQ_RANGE_DB, Math.min(EQ_RANGE_DB, eq.bands[i] + bassAt(eq.bass, hz))) * 2) / 2 : 0));
  return {
    v: 1, server: { url: s.serverUrl.replace(/\/+$/, ''), token: s.token, access: s.cfAccessId && s.cfAccessSecret ? [s.cfAccessId, s.cfAccessSecret] : null },
    palette: s.theme, zoom: s.uiScale, crossfade: s.crossfade, bands, kept,
    // the native slider's middle sounds half as loud: the same loudness is further up on it
    volume: Math.round(Math.sqrt(Math.min(1, Math.max(0, volume))) * 1000) / 1000,
  };
}

/** Nothing is only here: everything was sent, and the server has answered at least once. */
export const allSent = (sync: { state: string; lastSync: number | null; pending: number }, uploads: number) => sync.state === 'idle' && sync.lastSync !== null && sync.pending === 0 && uploads === 0;

/** Keeps the desktop app's file up to date, and tells it whether it may be replaced. Asked again just before it is. */
export function startHandover(): void {
  const d = desktop();
  if (!d?.handover) return;
  const tell = async () => {
    const { settings, sync, audioCache, ready } = useStore.getState();
    if (!ready) return;
    const uploads = (await getMeta<string[]>('pendingUploads', [])).length;
    const h = handover(settings, Number(localStorage.getItem('turbomusic.volume') ?? 0.8), Object.keys(audioCache).length);
    d.handover!(h ? JSON.stringify(h) : '', !!h && allSent(useStore.getState().sync, uploads) && sync.pending === 0);
  };
  let timer: ReturnType<typeof setTimeout> | undefined;
  const soon = () => { clearTimeout(timer); timer = setTimeout(() => void tell(), 1000); };
  let last: unknown[] = [];
  useStore.subscribe((s) => { const now = [s.settings, s.sync.state, s.sync.pending, s.audioCache, s.ready, s.rev]; if (now.some((x, i) => x !== last[i])) { last = now; soon(); } });
  soon();
}
