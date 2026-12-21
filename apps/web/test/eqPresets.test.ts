import { describe, expect, it } from 'vitest';

import { EQ_PRESETS as PRESETS_ALL, EQ_RANGE_DB as RANGE } from '../src/lib/eqPresets.ts';
describe('bass presets', () => {
  it('keep every band in range and the extras sensible', () => {
    for (const p of PRESETS_ALL) {
      expect(p.bands).toHaveLength(10);
      expect(p.bands.every((g) => Math.abs(g) <= RANGE)).toBe(true);
      if (p.bass !== undefined) expect(p.bass).toBeGreaterThanOrEqual(0);
    }
    const lover = PRESETS_ALL.find((p) => p.id === 'bass-lover')!;
    expect([lover.bass, lover.soft, lover.preamp]).toEqual([6, 2, 2]);
  });
});
