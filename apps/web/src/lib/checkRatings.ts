import type { AlbumData, TrackData, VoteData } from '@turbomusic/core';
import { rateCore, rateHere, type RatingModel } from './core.ts';
import { rateLibrary } from './library.ts';

/** What the check needs of a library: no titles, no plays. */
export interface CheckInput {
  tracks: { id: string; albums: TrackData['albums']; versionOf?: TrackData['versionOf'] }[];
  albums: Pick<AlbumData & { id: string }, 'id'>[];
  votes: (VoteData & { id: string })[];
  model: RatingModel;
}
export interface Score { rating: number | null; strength: number; comparisons: number }
export interface Difference { id: string; album: boolean; here: Score; core: Score }
export interface CheckResult { songs: number; votes: number; albums: number; model: RatingModel; differ: Difference[] }

/** The same room as in the shared answer files (`near` in packages/core/test/vectors.ts): only the last digits of a long sum may differ. */
const same = (a: number | null, b: number | null) => a === b || (a !== null && b !== null && Math.abs(a - b) <= 1e-7 * Math.max(1, Math.abs(a), Math.abs(b)));

/**
 * Settings > Data > Check ratings: every rating of this library worked out twice, from the votes on, by the TypeScript rules and by the shared core.
 * Throws when the core does not run: a fallback must never look like a match. To be removed with the TypeScript rules (docs/development/NATIVE_PLAN.md).
 */
export function checkRatings(q: CheckInput, byCore: typeof rateCore = rateCore): CheckResult {
  const [a, b] = [rateHere, byCore].map((by) => rateLibrary(q.tracks, q.albums, q.votes, q.model === 'elo', by));
  const differ: Difference[] = [];
  const compare = (ids: string[], album: boolean) => {
    for (const id of ids) {
      const [here, core] = [a, b].map((x): Score => { const r = (album ? x.albumRank : x.ranked).get(id); return { rating: album ? null : x.ratings.get(id) ?? NaN, strength: r?.elo ?? NaN, comparisons: r?.comparisons ?? NaN }; });
      if (!same(here.rating, core.rating) || !same(here.strength, core.strength) || here.comparisons !== core.comparisons) differ.push({ id, album, here, core });
    }
  };
  compare(q.tracks.map((t) => t.id), false);
  if (q.votes.some((v) => v.album)) compare(q.albums.map((x) => x.id), true);
  return { songs: q.tracks.length, votes: q.votes.length, albums: q.albums.length, model: q.model, differ };
}
