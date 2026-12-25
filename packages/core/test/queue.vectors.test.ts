import { advance, crossfadeFor, crossfadeShapeFor, crossfadeShiftFor, goBack, playLast, playList, pushHistory, ruleFor, shuffleWithRules, startTrack, type PlaybackRule, type QueueSource, type QueueState, type SourceType } from '../src';
import { random, vectorFile, type Vector } from './vectors.ts';

const SOURCES: SourceType[] = ['album', 'playlist', 'track', 'shuffle', 'search'];

vectorFile('queue vectors', new URL('./queue.vectors.json', import.meta.url), () => {
  const out: Vector[] = [];
  const r = random(11), pick = (n: number) => Math.floor(r() * n), id = () => `t${pick(9)}`;
  const ids = (max: number) => Array.from({ length: pick(max + 1) }, id);
  const source = (): QueueSource => ({ type: SOURCES[pick(5)], id: r() < 0.2 ? null : `s${pick(3)}` });
  const rule = (): PlaybackRule => ({
    trackAId: id(), trackBId: id(), playFirstOnShuffle: r() < 0.4, applyToAlbumSource: r() < 0.4, ...(r() < 0.4 ? { firstIfSecondShuffled: r() < 0.7 } : {}),
    ...(r() < 0.6 ? { crossfadeSec: [null, 0, 2.5, 40, -3][pick(5)] } : {}), ...(r() < 0.5 ? { crossfadeShiftSec: [null, 1, 99, -1][pick(4)] } : {}),
    ...(r() < 0.4 ? { crossfadeOut: [null, true, false][pick(3)] } : {}), ...(r() < 0.4 ? { crossfadeIn: [null, true, false][pick(3)] } : {}),
  });
  const state = (): QueueState => ({
    user: ids(3), active: ids(5), currentId: r() < 0.15 ? null : id(),
    ...(r() < 0.6 ? { parked: Array.from({ length: pick(4) }, () => ({ source: source(), ids: ids(3), ...(r() < 0.4 ? { queued: true } : {}) })) } : {}),
  });
  for (let n = 0; n < 60; n++) {
    const rules = Array.from({ length: pick(5) }, rule), s = state(), src = source(), t = id(), list = ids(6), h = ids(4);
    const from = rules[0]?.trackAId ?? t, to = r() < 0.7 ? rules[0]?.trackBId ?? id() : id(), deviceSec = [0, 3, 12, 30, -1][pick(5)];
    out.push({ op: 'queue.rule', in: { rules, trackId: from, source: src.type }, out: rules.indexOf(ruleFor(rules, from, src.type)!) }); // which rule, -1 = none
    out.push({ op: 'queue.crossfade', in: { rules, from, to, deviceSec, source: src.type }, out: { seconds: crossfadeFor(rules, from, to, deviceSec, src.type), shift: crossfadeShiftFor(rules, from, to, src.type), ...crossfadeShapeFor(rules, from, to, src.type) } });
    out.push({ op: 'queue.start', in: { state: s, trackId: t, list, rules, source: src.type }, out: startTrack(s, t, list, rules, src.type) });
    const playing = r() < 0.3 ? src : source(), replace = r() < 0.3;
    out.push({ op: 'queue.playList', in: { state: s, playing, trackId: t, list, source: src, rules, replace }, out: playList(s, playing, t, list, src, rules, replace) });
    out.push({ op: 'queue.advance', in: { state: s, rules, source: src.type }, out: advance(s, rules, src.type) });
    out.push({ op: 'queue.back', in: { state: s, history: h, rules, source: src.type }, out: goBack(s, h, rules, src.type) });
    const label = [undefined, 'Artist: X', 'Album: Y'][pick(3)], last = playLast(s, t, label);
    out.push({ op: 'queue.playLast', in: { state: s, trackId: t, label: label ?? null }, out: last });
    out.push({ op: 'queue.playLast', in: { state: last, trackId: 'more', label: label ?? null }, out: playLast(last, 'more', label) });
    out.push({ op: 'queue.history', in: { history: h, id: s.currentId, max: 3 }, out: pushHistory(h, s.currentId, 3) });
    const all = [...new Set(ids(12))], rolls = Array.from({ length: 12 }, () => r()); let k = 0;
    out.push({ op: 'queue.shuffle', in: { ids: all, rules, random: rolls }, out: shuffleWithRules(all, rules, () => rolls[k++]) });
  }
  return out;
});
