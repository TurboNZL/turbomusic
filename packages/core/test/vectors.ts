import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/**
 * Test vectors: `{ op, in, out }`, plain data any language can run (`native/core` runs every file). The TypeScript here is what wrote them.
 * After a DELIBERATE change to the rules: `UPDATE_VECTORS=1 pnpm --filter @turbomusic/core --filter @turbomusic/server --filter @turbomusic/web test`,
 * then make the Rust agree. Everything in them is made up; nobody's library is in there.
 */
export interface Vector { op: string; in: unknown; out: unknown }
export const plain = (x: unknown) => JSON.parse(JSON.stringify(x ?? null));

/** a small repeatable random number generator (mulberry32) */
export const random = (seed: number) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };

/** equal, except that numbers may differ in the last digits (another language's exp and log round differently) */
export function near(got: unknown, want: unknown, at = ''): void {
  if (typeof want === 'number' && typeof got === 'number') { if (Math.abs(got - want) > 1e-7 * Math.max(1, Math.abs(want))) throw new Error(`${at}: ${got} instead of ${want}`); return; }
  if (Array.isArray(want) && Array.isArray(got)) { if (got.length !== want.length) throw new Error(`${at}: ${got.length} entries instead of ${want.length}`); want.forEach((w, i) => near(got[i], w, `${at}[${i}]`)); return; }
  if (want && got && typeof want === 'object' && typeof got === 'object') {
    const keys = new Set([...Object.keys(want), ...Object.keys(got)]);
    for (const k of keys) near((got as Record<string, unknown>)[k], (want as Record<string, unknown>)[k], `${at}.${k}`);
    return;
  }
  if (got !== want) throw new Error(`${at}: ${JSON.stringify(got)} instead of ${JSON.stringify(want)}`);
}

/** Writes the file when asked to (or when it is not there yet), and checks that today's answers are the ones in it. */
export function vectorFile(name: string, file: URL, make: () => Vector[]): void {
  describe(name, () => {
    const now = plain(make()) as Vector[];
    if (process.env.UPDATE_VECTORS || !existsSync(file)) writeFileSync(file, `[\n${now.map((v) => JSON.stringify(v)).join(',\n')}\n]\n`);
    const saved = JSON.parse(readFileSync(file, 'utf8')) as Vector[];
    it('has the same questions', () => expect(saved.length).toBe(now.length));
    it('has the same answers', () => { now.forEach((v, i) => { near(v.in, saved[i].in, `${v.op} ${i} in`); near(v.out, saved[i].out, `${v.op} ${i}`); }); });
  });
}
