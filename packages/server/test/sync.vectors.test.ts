import { recordSchema, newId, wins, type SyncRecord } from '@turbomusic/core';
import { random, vectorFile, type Vector } from '../../core/test/vectors.ts';
import { Store } from '../src/db.ts';

/** The rules of syncing as this server and the shared schema answer them today. A new node has to give the same answers to the apps people have. */
vectorFile('sync vectors', new URL('../../core/test/sync.vectors.json', import.meta.url), () => {
  const out: Vector[] = [];
  const r = random(23), pick = (n: number) => Math.floor(r() * n);
  const devices = ['', 'a', 'b', 'B', 'é', '\u{1F600}', '\uFF5E'];
  for (let n = 0; n < 60; n++) {
    const side = () => ({ updatedAt: 1000 + pick(3), deviceId: devices[pick(devices.length)] });
    const incoming = side(), existing = r() < 0.1 ? null : side();
    out.push({ op: 'sync.wins', in: { incoming, existing }, out: wins(incoming, existing ?? undefined) });
  }
  const good = { table: 'tracks', id: 't1', updatedAt: 5, deviceId: 'd', deleted: false, data: { title: 'One', laterField: { deep: [1, 2.5, null] } } };
  const records: unknown[] = [good, { table: 'votes', id: 'v', updatedAt: 0 }, { ...good, deleted: true }, { ...good, id: '' }, { ...good, id: 'x'.repeat(64) }, { ...good, id: 'x'.repeat(65) }, { ...good, updatedAt: -1 }, { ...good, updatedAt: 1.5 }, { ...good, updatedAt: '5' },
    { ...good, deviceId: 'd'.repeat(65) }, { ...good, deviceId: 4 }, { ...good, deleted: 'no' }, { ...good, data: null }, { ...good, data: [] }, { ...good, data: 'text' }, { table: 'tracks', id: 't' }, 'nonsense', null];
  for (const x of records) { const p = recordSchema.safeParse(x); out.push({ op: 'sync.check', in: { record: x }, out: p.success ? { ok: true, record: p.data } : { ok: false } }); }
  for (const [now, fill] of [[0, 0], [1766649600000, 255], [1766649600123, 0x5a], [281474976710655, 7]] as const) {
    const bytes = Array.from({ length: 10 }, (_, i) => (fill + i * 37) & 255);
    out.push({ op: 'sync.newId', in: { now, random: bytes }, out: newId(now, new Uint8Array(bytes)) });
  }
  // whole conversations with a node: every step's answer
  for (let c = 0; c < 8; c++) {
    const s = new Store(':memory:'); const steps: { do: Record<string, unknown>; answer: unknown }[] = []; let cursor = 0;
    const rec = (): SyncRecord => ({ table: (['tracks', 'albums', 'votes'] as const)[pick(3)], id: `r${pick(6)}`, updatedAt: 100 + pick(12), deviceId: devices[pick(4)], deleted: r() < 0.2, data: { n: pick(100), future: { kept: true } } });
    for (let k = 0; k < 14; k++) {
      const what = r();
      if (what < 0.5) { const records = Array.from({ length: 1 + pick(5) }, rec); steps.push({ do: { push: records }, answer: s.push(records) }); }
      else if (what < 0.88) { const since = r() < 0.6 ? cursor : pick(10), limit = 1 + pick(5); const a = s.pull(since, limit); cursor = a.cursor; steps.push({ do: { pull: { since, limit } }, answer: a }); }
      else { const records = Array.from({ length: pick(4) }, rec).filter((x, i, xs) => xs.findIndex((y) => y.table === x.table && y.id === x.id) === i); steps.push({ do: { replace: records, now: 500 + k }, answer: s.replaceWith(records, 500 + k) }); }
    }
    s.close();
    out.push({ op: 'sync.node', in: { steps: steps.map((x) => x.do) }, out: steps.map((x) => x.answer) });
  }
  return out;
});
