import { describe, expect, it } from 'vitest';
import { LINE_MIN_RANKED, pickLinePair, tierPool } from '../src/lib/pairing.ts';

const track = (i: number, comparisons: number) => ({ id: `t${i}`, elo: 1500 - i * 20, comparisons, effectiveRating: 5 });

describe('against your top 10%', () => {
  it('has no line until enough songs are ranked', () => {
    const few = Array.from({ length: LINE_MIN_RANKED - 1 }, (_, i) => track(i, 3));
    expect(pickLinePair(few, () => 0)).toBeNull();
  });
  it('puts the song on the top-10% line on the left and a lightly compared neighbour on the right', () => {
    const lib = Array.from({ length: 20 }, (_, i) => track(i, i === 3 ? 1 : 9));
    const p = pickLinePair(lib, () => 0)!;
    expect(p[0].id).toBe('t2'); // 20 ranked: index 2 is the 10% line
    expect(p[1].id).toBe('t3'); // the only one with few votes
  });
  it('does not repeat the pair it is told to avoid', () => {
    const lib = Array.from({ length: 20 }, (_, i) => track(i, i === 3 || i === 4 ? 1 : 9));
    for (let k = 0; k < 10; k++) expect(pickLinePair(lib, Math.random, ['t2', 't3'])![1].id).toBe('t4');
  });
  it('keeps every track in the pool', () => {
    const lib = Array.from({ length: 5 }, (_, i) => track(i, 0));
    expect(tierPool(lib, { tier: 'line', min: 0, max: 10 })).toHaveLength(5);
  });
});
