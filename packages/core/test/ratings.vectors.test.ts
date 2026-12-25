import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { albumStartElo, balancedRatings, fitPreferences, preferenceRatings, replayVotes, type Vote } from '../src';

/**
 * The rating rules as plain data: votes in, ratings out, for any language to be checked against (`blood/ratings` is the first).
 * After a deliberate change to the rules: `UPDATE_VECTORS=1 pnpm --filter @turbomusic/core test`.
 * Everything here is made up; nobody's library is in it.
 */
const FILE = new URL('./ratings.vectors.json', import.meta.url);

interface Input { name: string; ids: string[]; starts: { id: string; value: number }[]; floors: { id: string; value: number }[]; votes: Vote[] }

/** a small repeatable random number generator (mulberry32) */
const random = (seed: number) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const vote = (n: number, a: string, b: string, more: Partial<Vote> = {}): Vote => ({ id: `v${String(n).padStart(4, '0')}`, trackAId: a, trackBId: b, timestamp: 1000 + n, ...more });

function library(name: string, seed: number, tracks: number, votes: number): Input {
  const r = random(seed), pick = (n: number) => Math.floor(r() * n);
  const ids = Array.from({ length: tracks }, (_, i) => `t${i}`);
  const all = [...ids, 'gone1', 'gone2']; // votes against deleted tracks still count
  const list: Vote[] = [];
  for (let n = 0; n < votes; n++) {
    const a = all[pick(all.length)], b = all[pick(all.length)], kind = r();
    const at = { timestamp: 1000 + pick(votes / 2) }; // out of order, with ties
    if (kind < 0.12) list.push(vote(n, a, '', { boost: r() < 0.7 ? 1 : -1, ...at }));
    else if (kind < 0.22) list.push(vote(n, a, b, { isEqual: true, ...at }));
    else list.push(vote(n, a, b, { winnerId: r() < 0.6 ? a : b, ...(r() < 0.2 ? { weight: 2.5 } : {}), ...at }));
  }
  return {
    name, ids, votes: list,
    starts: ids.filter((_, i) => i % 3 === 0).map((id) => ({ id, value: albumStartElo(800 + pick(500)) })),
    floors: ids.filter((_, i) => i % 7 === 0).map((id) => ({ id, value: pick(11) })),
  };
}

const inputs: Input[] = [
  { name: 'no votes', ids: ['a', 'b'], starts: [], floors: [], votes: [] },
  { name: 'one win', ids: ['a', 'b'], starts: [], floors: [], votes: [vote(1, 'a', 'b', { winnerId: 'a' })] },
  { name: 'a tie and a floor', ids: ['a', 'b'], starts: [], floors: [{ id: 'b', value: 8 }], votes: [vote(1, 'a', 'b', { isEqual: true })] },
  { name: 'a circle', ids: ['a', 'b', 'c'], starts: [], floors: [], votes: [vote(1, 'a', 'b', { winnerId: 'a' }), vote(2, 'b', 'c', { winnerId: 'b' }), vote(3, 'c', 'a', { winnerId: 'c' })] },
  { name: 'thumbs only', ids: ['a', 'b', 'c'], starts: [], floors: [], votes: [vote(1, 'a', '', { boost: 1 }), vote(2, 'a', '', { boost: 1 }), vote(3, 'b', '', { boost: -1 })] },
  { name: 'odd weights', ids: ['a', 'b', 'c'], starts: [], floors: [], votes: [vote(1, 'a', 'b', { winnerId: 'a', weight: 99 }), vote(2, 'b', 'c', { winnerId: 'c', weight: 0 }), vote(3, 'a', 'c', { winnerId: 'a', weight: -2 }), vote(4, 'a', 'a', { winnerId: 'a' })] },
  { name: 'starts from the album', ids: ['a', 'b', 'c'], starts: [{ id: 'a', value: 1150 }, { id: 'c', value: 850 }, { id: 'unknown', value: 1100 }], floors: [], votes: [vote(1, 'c', 'a', { winnerId: 'c' })] },
  library('small library', 7, 12, 60),
  library('bigger library', 42, 60, 900),
];

function answer(c: Input) {
  const starts = new Map(c.starts.map((s) => [s.id, s.value])), floors = new Map(c.floors.map((s) => [s.id, s.value]));
  const elo = replayVotes(c.votes, c.ids, starts), eloRating = balancedRatings(elo, floors);
  const fit = fitPreferences(c.votes, c.ids, starts), fitRating = preferenceRatings(fit, floors);
  return {
    elo: c.ids.map((id) => ({ id, ...elo.get(id)!, rating: eloRating.get(id)! })),
    preference: c.ids.map((id) => ({ id, ...fit.get(id)!, rating: fitRating.get(id)! })),
  };
}

const albumStarts = [0, 700, 999, 1000, 1001, 1250, 1300, 1301, 5000].map((from) => ({ from, to: albumStartElo(from) }));

describe('rating vectors', () => {
  if (process.env.UPDATE_VECTORS || !existsSync(FILE)) {
    // every vote has every field, so a language without optional fields can read it too
    const cases = inputs.map((c) => ({ ...c, votes: c.votes.map((v) => ({ id: v.id, trackAId: v.trackAId, trackBId: v.trackBId, winnerId: v.winnerId ?? '', isEqual: !!v.isEqual, boost: v.boost ?? 0, weight: v.weight ?? 1, timestamp: v.timestamp })), ...answer(c) }));
    writeFileSync(FILE, `{"albumStarts":${JSON.stringify(albumStarts)},"cases":[\n${cases.map((c) => JSON.stringify(c)).join(',\n')}\n]}\n`);
  }
  const saved = JSON.parse(readFileSync(FILE, 'utf8'));
  const near = (got: Record<string, unknown>[], want: Record<string, unknown>[]) => {
    expect(got.length).toBe(want.length);
    got.forEach((row, i) => { for (const [k, v] of Object.entries(row)) typeof v === 'number' ? expect(v, `${row.id} ${k}`).toBeCloseTo(want[i][k] as number, 7) : expect(v).toBe(want[i][k]); });
  };
  it('album starts', () => near(albumStarts, saved.albumStarts));
  for (const c of saved.cases) it(c.name, () => { const got = answer(c); near(got.elo, c.elo); near(got.preference, c.preference); });
  it('covers every made-up library', () => expect(saved.cases.map((c: Input) => c.name)).toEqual(inputs.map((c) => c.name)));
});
