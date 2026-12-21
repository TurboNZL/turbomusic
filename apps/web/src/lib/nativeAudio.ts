import type { PlaybackRule, QueueState } from '@turbomusic/core';
import type { EqConfig } from './eqPresets.ts';

/**
 * The Android app's own player (apps/android NativeAudio): inside the app the page hands the current track and the next few to it
 * instead of playing them in an <audio> element, which gets the notification with controls, lock-screen and Bluetooth/car buttons,
 * and keeps playing when the page is suspended. It reports back with `turbomusic-audio` events. Absent in browsers and in app
 * versions from before this existed (then the page plays the sound itself, as it always did).
 */
interface Bridge {
  audioSync?(json: string): void; audioPlay?(): void; audioPause?(): void; audioSeek?(ms: number): void; audioVolume?(v: number): void; audioStop?(): void;
  audioState?(): string; setEq?(json: string): void;
  setDevice?(id: string, name: string): void; connectSnapshot?(json: string): void; reportsNatively?(): boolean; audioHasItem?(): boolean;
}
const bridge = (): Bridge | undefined => (typeof window === 'undefined' ? undefined : (window as unknown as { TurboMusicAndroid?: Bridge }).TurboMusicAndroid);

export const nativeAudioAvailable = () => typeof bridge()?.audioSync === 'function';

export interface NativeItem { id: string; key: string; url: string; title: string; artist: string; album: string; art?: string }
export interface NativeSync {
  currentId: string; positionMs: number; play: boolean; hard: boolean;
  /** the whole queue and what goes with it: the service keeps it from here on */
  queue?: QueueState; history?: string[]; source?: { type: string; id: string | null }; rules?: PlaybackRule[]; items: NativeItem[]; pageOnly?: string[];
}

export type NativeEvent =
  | { t: 'state'; id: string; playing: boolean; pos: number; dur: number; buffering: boolean }
  | { t: 'index'; id: string; ids: string[]; reason: 'auto' | 'seek' | 'playlist' | 'repeat' }
  | { t: 'ended'; id: string }
  /** the app moved the queue itself: this is it now */
  | { t: 'queue'; reason: string; queue: QueueState; history: string[]; source: { type: string; id: string | null } }
  /** the notification, a headset or the car pressed Next/Previous and the app's player has no neighbour left: the page decides */
  | { t: 'next' } | { t: 'prev' }
  | { t: 'error'; id?: string; code?: string; message: string };

export const nativeAudio = {
  sync: (s: NativeSync) => bridge()?.audioSync?.(JSON.stringify(s)),
  play: () => bridge()?.audioPlay?.(),
  pause: () => bridge()?.audioPause?.(),
  seek: (seconds: number) => bridge()?.audioSeek?.(Math.round(seconds * 1000)),
  volume: (v: number) => bridge()?.audioVolume?.(v),
  stop: () => bridge()?.audioStop?.(),
  state: (): NativeEvent | null => { try { const s = JSON.parse(bridge()?.audioState?.() ?? '{}') as NativeEvent; return s.t === 'state' ? s : null; } catch { return null; } },
  /** Connect: tell the app this device's id and name, and every snapshot the page publishes, so the service can report for the phone while the page sleeps. */
  setDevice: (id: string, name: string) => { try { bridge()?.setDevice?.(id, name); } catch { /* older app */ } },
  connectSnapshot: (json: string) => { try { bridge()?.connectSnapshot?.(json); } catch { /* older app */ } },
  /** The app's service is the one that tells the server what plays (it reports and obeys transport commands itself); the page only hands it its queue. False in browsers and in older apps. */
  reportsNatively: (): boolean => { try { return bridge()?.reportsNatively?.() === true; } catch { return false; } },
  /** the app's player holds a track right now (so transport commands belong to it, not to the page) */
  hasItem: (): boolean => { try { return bridge()?.audioHasItem?.() === true; } catch { return false; } },
  setEq: (c: EqConfig) => { try { bridge()?.setEq?.(JSON.stringify(c)); } catch { /* older app */ } },
  on(cb: (e: NativeEvent) => void): () => void {
    const h = (e: Event) => cb((e as CustomEvent<NativeEvent>).detail);
    window.addEventListener('turbomusic-audio', h);
    return () => window.removeEventListener('turbomusic-audio', h);
  },
};
