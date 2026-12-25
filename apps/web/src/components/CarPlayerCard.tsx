import { useState } from 'react';
import { isAndroidApp } from '../lib/native.ts';
import { Section } from './Section.tsx';

interface Bridge { carHandoffAvailable(): boolean; carHideFromCar(): boolean; setCarHideFromCar(on: boolean): void }
const bridge = (): Bridge | null => {
  const b = typeof window === 'undefined' ? undefined : (window as unknown as { TurboMusicAndroid?: Partial<Bridge> }).TurboMusicAndroid;
  return b && typeof b.carHandoffAvailable === 'function' ? (b as Bridge) : null; // an older app has no such methods
};

/** Settings > This app, Android only, shown while TurboDroid Auto is installed: it shows this app's player in the car (and adds a talk button). */
export function CarPlayerCard() {
  const b = isAndroidApp() ? bridge() : null;
  const [hide, setHide] = useState(() => { try { return b?.carHideFromCar() ?? false; } catch { return false; } });
  if (!b || !b.carHandoffAvailable()) return null;
  return (
    <Section title="In the car">
      <p className="text-sm text-muted">TurboDroid Auto is installed. It can show what TurboMusic plays in the car with a talk button, and TurboMusic keeps making the sound. This is experimental: with it on, TurboMusic’s own entry in Android Auto stays empty. Off by default.</p>
      <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5" checked={hide} onChange={(e) => { b.setCarHideFromCar(e.target.checked); setHide(e.target.checked); }} /><span>Hide TurboMusic’s own player from Android Auto <span className="text-muted">(turn off to go back to TurboMusic’s player in the car; reconnect the phone to the car afterwards)</span></span></label>
    </Section>
  );
}
