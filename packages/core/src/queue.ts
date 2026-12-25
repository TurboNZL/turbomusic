export interface PlaybackRule {
  trackAId: string;
  trackBId: string;
  playFirstOnShuffle: boolean;
  /**
   * When B comes up in a shuffle (not chosen on purpose), A is played right before it, wherever A was or if it was not in the shuffled list
   * at all. Only shuffles are changed: playing B by hand still plays B.
   */
  firstIfSecondShuffled?: boolean;
  /** only apply when the track was started from an album */
  applyToAlbumSource: boolean;
  /**
   * Crossfade for this A -> B change, in seconds. Missing/null = use the device's crossfade setting, 0 = no crossfade (a plain cut or
   * gapless), a number = fade A out and B in over that long.
   */
  crossfadeSec?: number | null;
  /**
   * Where the fade sits: how many seconds EARLIER than the end of A it finishes (0 = it ends exactly where A ends, the default). A song that
   * ends in silence, or one that starts with silence, needs the next one to come in earlier; the fade is dragged there in the rule's editor.
   * The last seconds of A are then not played. Only used when the change fades at all.
   */
  crossfadeShiftSec?: number | null;
  /**
   * Which sides of the change fade (both default to true). `crossfadeOut: false` = the first song keeps its full volume until it is cut;
   * `crossfadeIn: false` = the second song starts at full volume at once (the first one can still fade out underneath it).
   */
  crossfadeOut?: boolean | null;
  crossfadeIn?: boolean | null;
}

export const MAX_CROSSFADE_SEC = 12;
const clampFade = (n: number) => Math.min(MAX_CROSSFADE_SEC, Math.max(0, n));

/** How long the change from `fromId` to `toId` should crossfade: the rule for that pair if it sets one, else the device's setting. */
export function crossfadeFor(rules: PlaybackRule[], fromId: string, toId: string, deviceSec: number, source?: SourceType): number {
  const rule = ruleFor(rules, fromId, source);
  if (rule && rule.trackBId === toId && typeof rule.crossfadeSec === 'number' && Number.isFinite(rule.crossfadeSec)) return clampFade(rule.crossfadeSec);
  return clampFade(Number.isFinite(deviceSec) ? deviceSec : 0);
}

export const MAX_CROSSFADE_SHIFT_SEC = 12;

/** How much earlier than the end of `fromId` the fade into `toId` is placed (0 unless that pair's rule moves it). */
export function crossfadeShiftFor(rules: PlaybackRule[], fromId: string, toId: string, source?: SourceType): number {
  const rule = ruleFor(rules, fromId, source);
  if (rule && rule.trackBId === toId && typeof rule.crossfadeShiftSec === 'number' && Number.isFinite(rule.crossfadeShiftSec)) return Math.min(MAX_CROSSFADE_SHIFT_SEC, Math.max(0, rule.crossfadeShiftSec));
  return 0;
}

/** Whether the first song fades out and the second fades in for this pair (both true unless the rule turns one off). */
export function crossfadeShapeFor(rules: PlaybackRule[], fromId: string, toId: string, source?: SourceType): { fadeOut: boolean; fadeIn: boolean } {
  const rule = ruleFor(rules, fromId, source);
  if (!rule || rule.trackBId !== toId) return { fadeOut: true, fadeIn: true };
  return { fadeOut: rule.crossfadeOut !== false, fadeIn: rule.crossfadeIn !== false };
}

export type SourceType = 'album' | 'playlist' | 'track' | 'shuffle' | 'search';

/** A lineup that was set aside when another list was started on top of it; it carries on once the lineup above it has run out. */
export interface ParkedLineup {
  source: { type: SourceType; id: string | null };
  ids: string[];
  /** put there by hand with Play last: kept when "a new list replaces the lineup" clears the others */
  queued?: boolean;
}

export interface QueueState {
  /** manually queued ("play next") */
  user: string[];
  /** remainder of the album/playlist being played */
  active: string[];
  currentId: string | null;
  /** lineups set aside under `active`, the nearest first (see ParkedLineup) */
  parked?: ParkedLineup[];
}

/** Does a "play B after A" rule fire for this track + source? */
export function ruleFor(rules: PlaybackRule[], trackId: string, source?: SourceType): PlaybackRule | undefined {
  const rule = rules.find((r) => r.trackAId === trackId);
  if (!rule) return undefined;
  return rule.applyToAlbumSource && source !== 'album' ? undefined : rule;
}

/** Start playing `trackId` out of an ordered list; rules may inject B at the front of the user queue. */
export function startTrack(
  state: QueueState,
  trackId: string,
  list: string[],
  rules: PlaybackRule[],
  source?: SourceType,
): QueueState {
  const idx = list.indexOf(trackId);
  const active = idx === -1 ? [] : list.slice(idx + 1);
  const user = [...state.user];
  const rule = ruleFor(rules, trackId, source);
  if (rule && user[0] !== rule.trackBId && active[0] !== rule.trackBId) user.unshift(rule.trackBId);
  return { currentId: trackId, active, user, ...(state.parked?.length ? { parked: state.parked } : {}) };
}

/** Advance: user queue first, then the active list. Rules were already injected by startTrack/advance. */
export function advance(state: QueueState, rules: PlaybackRule[], source?: SourceType): QueueState {
  let { user, active } = state;
  let parked = (state.parked ?? []).filter((g) => g.ids.length);
  let next: string | undefined;
  if (user.length) [next, ...user] = user;
  else if (active.length) [next, ...active] = active;
  else if (parked.length) { const [g, ...rest] = parked; parked = rest; [next, ...active] = g.ids; } // the lineup under this one carries on
  const keep = parked.length ? { parked } : {};
  if (!next) return { currentId: null, user, active, ...keep };
  const rule = ruleFor(rules, next, source);
  if (rule && user[0] !== rule.trackBId && active[0] !== rule.trackBId) user = [rule.trackBId, ...user];
  return { currentId: next, user, active, ...keep };
}

export type QueueSource = { type: SourceType; id: string | null };

/**
 * Start another list by hand. What was left of the list that was playing is not thrown away: it is set aside under the new one (unless `replace`, a setting,
 * or it is the same list again). With `replace` only what was put there with Play last stays.
 */
export function playList(state: QueueState, playing: QueueSource, trackId: string, list: string[], source: QueueSource, rules: PlaybackRule[], replace = false): QueueState {
  const { parked: _old, ...started } = startTrack(state, trackId, list, rules, source.type); void _old;
  const sameList = playing.type === source.type && playing.id === source.id;
  const park = !replace && !sameList && !!state.currentId && state.active.length > 0;
  const parked = replace ? (state.parked ?? []).filter((g) => g.queued) : [...(park ? [{ source: playing, ids: state.active }] : []), ...(state.parked ?? [])];
  return parked.length ? { ...started, parked } : started;
}

/**
 * Previous: back to the last track of the history (null when there is none). The track you leave goes to the front of the rest of the list, NOT into your own
 * play-next queue: you never queued it. A "play B after A" rule on the track you go back to brings B in again.
 */
export function goBack(state: QueueState, history: string[], rules: PlaybackRule[], source?: SourceType): { state: QueueState; history: string[] } | null {
  const id = history[history.length - 1];
  if (id === undefined) return null;
  const back = { ...state, currentId: id, active: state.currentId ? [state.currentId, ...state.active.filter((x) => x !== state.currentId)] : state.active };
  const rule = ruleFor(rules, id, source);
  if (rule && back.user[0] !== rule.trackBId && back.active[0] !== rule.trackBId) back.user = [rule.trackBId, ...back.user];
  return { state: back, history: history.slice(0, -1) };
}

/**
 * Play last: after EVERYTHING that is waiting (your queue, the rest of the album or list, the lineups set aside), not just after what you queued by hand.
 * Songs added one after another from the same place (`label`, "Artist: X") make one lineup.
 */
export function playLast(state: QueueState, trackId: string, label?: string): QueueState {
  const parked = (state.parked ?? []).filter((g) => g.ids.length);
  const id = label || 'Songs you added';
  const end = parked[parked.length - 1];
  if (end?.queued && end.source.id === id) return { ...state, parked: [...parked.slice(0, -1), { ...end, ids: [...end.ids, trackId] }] };
  return { ...state, parked: [...parked, { source: { type: 'search', id }, ids: [trackId], queued: true }] };
}

/** Fisher-Yates (the old `sort(() => Math.random() - 0.5)` is biased). Honors playFirstOnShuffle rules. */
export function shuffleWithRules(ids: string[], rules: PlaybackRule[], rnd: () => number = Math.random): string[] {
  const out = [...ids];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(rnd() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  for (const r of rules.filter((x) => x.playFirstOnShuffle)) {
    const a = out.indexOf(r.trackAId);
    const b = out.indexOf(r.trackBId);
    if (a === -1 || b === -1) continue;
    out.splice(b, 1);
    out.splice(out.indexOf(r.trackAId) + 1, 0, r.trackBId); // recompute A: removing B may shift it
  }
  for (const r of rules.filter((x) => x.firstIfSecondShuffled && x.trackAId !== x.trackBId)) {
    const b = out.indexOf(r.trackBId);
    if (b === -1) continue;
    const a = out.indexOf(r.trackAId);
    if (a !== -1 && a === b - 1) continue; // already right before it
    if (a !== -1) out.splice(a, 1);
    out.splice(out.indexOf(r.trackBId), 0, r.trackAId); // recompute B: removing A may shift it
  }
  return out;
}

/** Previous-track history, so "back" works (the old store had an empty previousTrack). */
export function pushHistory(history: string[], id: string | null, max = 100): string[] {
  return id ? [...history, id].slice(-max) : history;
}
