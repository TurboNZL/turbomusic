import type { Library } from './derive.ts';
import { sourceLabel } from './sourceLabel.ts';
import type { QueueSource, QueueState } from '@turbomusic/core';

export interface QueueGroup { label: string; from: number; ids: string[] }

/** The label a queued song carries: where it was queued from, else its album ("Album: X"), else "Single". */
export function queuedLabel(lib: Library, labels: Record<string, string>, id: string): string {
  const l = labels[id];
  if (l) return l;
  const t = lib.trackById.get(id);
  return t?.albumTitle ? `Album: ${t.albumTitle}` : 'Singles';
}

/** The queue as lineups: neighbouring songs that came from the same place are one lineup. */
export function queueGroups(lib: Library, labels: Record<string, string>, ids: string[]): QueueGroup[] {
  const out: QueueGroup[] = [];
  ids.forEach((id, i) => {
    const label = queuedLabel(lib, labels, id);
    const last = out[out.length - 1];
    if (last && last.label === label) last.ids.push(id); else out.push({ label, from: i, ids: [id] });
  });
  return out;
}

export interface Lineup { /** `parked:0` is the nearest of those that wait under the one that is playing */ part: string; from: number; ids: string[]; kind: string | null; name: string }

/**
 * The whole queue as lineups with their headings, in the order they play: what the Queue page and the mini queue show, as data. The native apps have the same
 * rule in `native/core/src/library/lineups.rs`, held to this one by the library vectors.
 */
export function lineups(lib: Library, queue: QueueState, source: QueueSource, labels: Record<string, string>): Lineup[] {
  const here = (ids: string[]) => ids.filter((id) => lib.trackById.has(id));
  const one = (part: string, from: number, ids: string[], label: string): Lineup => { const m = /^([A-Za-z ]{2,14}):\s+(.+)$/.exec(label); return { part, from, ids, kind: m ? m[1] : null, name: m ? m[2] : label }; };
  // a source without a name of its own is the album of its first song, as for a song that was queued without one
  const rest = (part: string, all: string[], s: QueueSource) => { const ids = here(all); return ids.length ? [one(part, 0, ids, sourceLabel(lib, s)?.text ?? queuedLabel(lib, {}, ids[0]))] : []; };
  return [
    ...queueGroups(lib, labels, here(queue.user)).map((g) => one('user', g.from, g.ids, g.label)),
    ...rest('list', queue.active, source),
    ...(queue.parked ?? []).flatMap((g, i) => rest(`parked:${i}`, g.ids, g.source)),
  ];
}
