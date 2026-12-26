import { describe, expect, it } from 'vitest';
import { allSent, handover } from '../src/lib/handover.ts';
import type { DeviceSettings } from '../src/lib/settings.ts';

const s = (p: Partial<DeviceSettings>) => ({ serverUrl: 'https://home.example/', token: 't', cfAccessId: '', cfAccessSecret: '', theme: 'red', uiScale: 0.8, crossfade: 4, eqOn: true, eqBass: 6, eqSoft: 0, eqBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], eqPreamp: 0, ...p }) as DeviceSettings;

describe('what the native desktop app finds', () => {
  it('carries the server, the look and the sound', () => {
    const h = handover(s({ cfAccessId: 'i', cfAccessSecret: 'x' }), 0.25, 12)!;
    expect(h.server).toEqual({ url: 'https://home.example', token: 't', access: ['i', 'x'] });
    expect([h.palette, h.zoom, h.crossfade, h.volume, h.kept]).toEqual(['red', 0.8, 4, 0.5, 12]);
    expect(h.bands.slice(0, 2)).toEqual([6, 6]);
    expect(h.bands[2]).toBeGreaterThan(0);
    expect(h.bands.slice(3)).toEqual([0, 0, 0, 0, 0, 0, 0]);
  });
  it('is flat when the equaliser is off', () => expect(handover(s({ eqOn: false, eqBands: [9, 9, 9, 9, 9, 9, 9, 9, 9, 9] }), 1, 0)!.bands).toEqual(Array(10).fill(0)));
  it('is nothing without a server: that library is in this app alone', () => { expect(handover(s({ serverUrl: '' }), 1, 0)).toBeNull(); expect(handover(s({ token: '' }), 1, 0)).toBeNull(); });
  it('waits until everything was sent', () => {
    const ok = { state: 'idle', lastSync: 1, pending: 0 };
    expect(allSent(ok, 0)).toBe(true);
    for (const [y, u] of [[{ ...ok, pending: 1 }, 0], [{ ...ok, lastSync: null }, 0], [{ ...ok, state: 'error' }, 0], [ok, 2]] as const) expect(allSent(y, u)).toBe(false);
  });
});
