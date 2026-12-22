import { describe, expect, it } from 'vitest';
import { isNewer } from '../src/lib/versions.ts';

describe('release versions', () => {
  it('compare as numbers, part by part', () => {
    expect(isNewer('2026.12.146', '2026.12.145')).toBe(true);
    expect(isNewer('2026.12.146', '2026.12.146')).toBe(false);
    expect(isNewer('2026.12.9', '2026.12.10')).toBe(false);
    expect(isNewer('2027.1.1', '2026.12.200')).toBe(true);
    expect(isNewer('v2026.12.146', '2026.12.146-1')).toBe(false);
  });
});
