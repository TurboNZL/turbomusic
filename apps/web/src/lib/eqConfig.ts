import type { DeviceSettings } from './settings.ts';
import { cleanBands, softBands, type EqConfig } from './eqPresets.ts';

/** The equaliser settings of this device as one value (the "Softer highs" amount is already folded into the bands, so the web player and the Android equaliser both get it). */
export const eqConfig = (s: Pick<DeviceSettings, 'eqOn' | 'eqBass' | 'eqBands' | 'eqPreamp'> & { eqSoft?: number }): EqConfig => ({
  on: s.eqOn, bass: Math.min(12, Math.max(0, s.eqBass)), bands: softBands(cleanBands(s.eqBands), s.eqSoft ?? 0), preamp: s.eqPreamp,
});
