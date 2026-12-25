import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Vote } from '@turbomusic/core';
import { near, random } from '../../../packages/core/test/vectors.ts';
import { askCore, coreRuns, loadCore, rate, rateHere, type Rated } from '../src/lib/core.ts';

const plain = (r: Rated) => ({ ranked: Object.fromEntries([...r.ranked].map(([id, x]) => [id, { elo: x.elo, comparisons: x.comparisons }])), ratings: Object.fromEntries(r.ratings) });
beforeAll(async () => { await loadCore(readFileSync(new URL('../src/core/turbomusic.wasm', import.meta.url))); });

describe('the committed core module', () => {
  it('starts', () => expect(coreRuns()).toBe(true));
  it('answers every rating question like the TypeScript', () => {
    type Start = { id: string; value: number }; type Row = { id: string; elo: number; comparisons: number; rating: number };
    const file = JSON.parse(readFileSync(new URL('../../../packages/core/test/ratings.vectors.json', import.meta.url), 'utf8')) as { cases: { ids: string[]; votes: Vote[]; starts: Start[]; floors: Start[]; elo: Row[]; preference: Row[] }[] };
    const map = (xs: Start[]) => Object.fromEntries(xs.map((x) => [x.id, x.value]));
    expect(file.cases.length).toBeGreaterThan(5);
    for (const q of file.cases) for (const model of ['elo', 'preference'] as const) {
      const a = askCore('ratings.rate', { model, ids: q.ids, votes: q.votes, starts: map(q.starts), floors: map(q.floors) }) as { elo: number[]; comparisons: number[]; rating: number[] };
      near(q.ids.map((id, i) => ({ id, elo: a.elo[i], comparisons: a.comparisons[i], rating: a.rating[i] })), q[model].map((x) => ({ id: x.id, elo: x.elo, comparisons: x.comparisons, rating: x.rating })));
    }
  });
  it('gives a big library the same ratings and the same order', () => {
    const r = random(5), pick = (n: number) => Math.floor(r() * n), ids = Array.from({ length: 1500 }, (_, i) => `t${i} "é日`);
    const votes: Vote[] = Array.from({ length: 12000 }, (_, n) => { const a = ids[pick(1200)], b = ids[pick(1200)], k = r(); return { id: `v${n}`, trackAId: a, trackBId: k < 0.1 ? '' : b, timestamp: pick(9000), ...(k < 0.1 ? { boost: 1 as const } : k < 0.2 ? { isEqual: true } : { winnerId: r() < 0.6 ? a : b, weight: k < 0.3 ? 2.5 : undefined }) }; });
    const starts = new Map(ids.slice(0, 300).map((id) => [id, 900 + pick(200)]));
    for (const model of ['elo', 'preference'] as const) {
      const a = rate(model, votes, ids, starts), b = rateHere(model, votes, ids, starts);
      expect(coreRuns()).toBe(true);
      near(plain(a), plain(b));
      const order = (x: Rated) => [...x.ranked].sort((p, q) => q[1].elo - p[1].elo).map(([id]) => id);
      expect(order(a)).toEqual(order(b));
    }
  });
});
