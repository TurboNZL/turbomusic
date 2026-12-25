import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { random } from '../../../packages/core/test/vectors.ts';
import { checkRatings, type CheckInput } from '../src/lib/checkRatings.ts';
import { loadCore, rateCore } from '../src/lib/core.ts';

const r = random(9), pick = (n: number) => Math.floor(r() * n);
const library = (model: CheckInput['model']): CheckInput => ({
  model, albums: Array.from({ length: 40 }, (_, i) => ({ id: `a${i}` })),
  tracks: Array.from({ length: 400 }, (_, i) => ({ id: `t${i}`, albums: [{ albumId: `a${i % 40}`, order: i }], ...(i % 50 === 7 ? { versionOf: `t${i - 1}` } : {}) })),
  votes: Array.from({ length: 3000 }, (_, i) => {
    const album = i % 20 === 0, id = () => album ? `a${pick(40)}` : `t${pick(400)}`, a = id(), b = id();
    return { id: `v${i}`, trackAId: a, trackBId: b, winnerId: r() < 0.6 ? a : b, isEqual: i % 17 === 0, timestamp: i, ...(album ? { album: true } : i % 11 === 0 ? { boost: 1 as const, trackBId: '' } : i % 13 === 0 ? { order: true, weight: 2 } : {}) };
  }),
});

it('says so instead of matching when the core does not run', () => { expect(() => checkRatings(library('preference'))).toThrow(); });
it('finds the same ratings from both, for both models', async () => {
  await loadCore(readFileSync(new URL('../src/core/turbomusic.wasm', import.meta.url)));
  for (const model of ['elo', 'preference'] as const) expect(checkRatings(library(model))).toMatchObject({ songs: 400, votes: 3000, model, differ: [] });
});
it('names a song that differs, with both values', () => {
  const off: typeof rateCore = (...q) => { const x = rateCore(...q); if (q[2][0] === 't0') x.ratings.set('t3', x.ratings.get('t3')! + 0.001); return x; };
  const { differ } = checkRatings(library('elo'), off);
  expect(differ.map((d) => d.id)).toEqual(['t3']);
  expect(differ[0].core.rating! - differ[0].here.rating!).toBeCloseTo(0.001);
});
