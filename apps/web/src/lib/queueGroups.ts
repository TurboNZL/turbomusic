import type { Library } from './derive.ts';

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
