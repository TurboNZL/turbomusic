import { balancedRatings, fitPreferences, preferenceRatings, replayVotes, type RankedTrack, type Vote } from '@turbomusic/core';
import url from '../core/turbomusic.wasm?url';

/**
 * The shared Rust core (`native/`, docs/development/NATIVE_PLAN.md), here as WebAssembly. Only the ratings come from it so far.
 * Where it cannot run (an old browser, offline before it was ever fetched) the TypeScript rules in `packages/core` answer: they give the same numbers.
 */
interface Core { memory: WebAssembly.Memory; take(len: number): number; give(at: number, len: number): void; ask(at: number, len: number): bigint }
let core: Core | null = null;
let loading: Promise<boolean> | null = null;
export const coreRuns = () => core !== null;

/** Fetches and starts it, once. Never throws. `bytes`: for tests. */
export function loadCore(bytes?: BufferSource): Promise<boolean> {
  return (loading ??= (async () => {
    try {
      const code: BufferSource = bytes ?? await fetch(url).then((r) => { if (!r.ok) throw new Error(`${r.status}`); return r.arrayBuffer(); });
      core = (await WebAssembly.instantiate(code, {})).instance.exports as unknown as Core;
      return true;
    } catch (e) { console.info('The shared core did not start; using the built-in rules.', e); return false; }
  })());
}

/** One question to the core: `op`, a newline, then JSON. */
export function askCore(op: string, input: unknown): unknown {
  if (!core) throw new Error('not started');
  const q = new TextEncoder().encode(`${op}\n${JSON.stringify(input)}`);
  const at = core.take(q.length);
  new Uint8Array(core.memory.buffer, at, q.length).set(q);
  const a = core.ask(at, q.length);
  core.give(at, q.length);
  const to = Number(a >> 32n), len = Number(a & 0xffffffffn);
  const text = new TextDecoder().decode(new Uint8Array(core.memory.buffer, to, len));
  core.give(to, len);
  const answer = JSON.parse(text) as { error?: string } | null;
  if (answer?.error) throw new Error(answer.error);
  return answer;
}

export type RatingModel = 'elo' | 'preference';
export interface Rated { ranked: Map<string, RankedTrack>; ratings: Map<string, number> }
const NONE: ReadonlyMap<string, number> = new Map();

/** The same from the TypeScript rules. */
export function rateHere(model: RatingModel, votes: Vote[], ids: string[], starts = NONE): Rated {
  if (model === 'elo') { const ranked = replayVotes(votes, ids, starts); return { ranked, ratings: balancedRatings(ranked) }; }
  const ranked = fitPreferences(votes, ids, starts);
  return { ranked, ratings: preferenceRatings(ranked) };
}

/** The same from the shared core, and only from it: throws where it does not run or fails. */
export function rateCore(model: RatingModel, votes: Vote[], ids: string[], starts = NONE): Rated {
  const only = votes.map((v) => ({ id: v.id, trackAId: v.trackAId, trackBId: v.trackBId, winnerId: v.winnerId, isEqual: v.isEqual, boost: v.boost, weight: v.weight, timestamp: v.timestamp }));
  const a = askCore('ratings.rate', { model, ids, votes: only, starts: Object.fromEntries(starts) }) as { elo: number[]; comparisons: number[]; rating: number[] };
  return { ranked: new Map(ids.map((id, i) => [id, { elo: a.elo[i], comparisons: a.comparisons[i] }])), ratings: new Map(ids.map((id, i) => [id, a.rating[i]])) };
}

/** Every track's strength and 0-10 rating, from all the votes. */
export function rate(model: RatingModel, votes: Vote[], ids: string[], starts = NONE): Rated {
  if (!core || !ids.length) return rateHere(model, votes, ids, starts);
  try { return rateCore(model, votes, ids, starts); } catch (e) {
    core = null; // after a crash its memory cannot be trusted
    console.warn('The shared core failed; using the built-in rules.', e);
    return rateHere(model, votes, ids, starts);
  }
}
