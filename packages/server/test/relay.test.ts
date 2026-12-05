import { describe, it, expect, afterEach } from 'vitest';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
import { createApp } from '../src/app.ts';
import { Store } from '../src/db.ts';
import { loadConfig } from '../src/config.ts';
import { Relay, planEvict, planKeep } from '../src/relay.ts';

const TOKEN = 'main-token', RTOKEN = 'relay-token';
const dirs: string[] = [], stores: Store[] = [];
afterEach(() => { for (const s of stores.splice(0)) s.close(); for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true }); });

function server(token: string, opts: { relayEnv?: Record<string, string>; fetchImpl?: typeof fetch } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'turbomusic-relay-')); dirs.push(dir);
  const config = loadConfig({ TURBOMUSIC_DATA_DIR: dir, TURBOMUSIC_TOKEN: token } as never);
  const store = new Store(config.dataDir); stores.push(store);
  const relay = new Relay(config.dataDir, store, { fetchImpl: opts.fetchImpl, env: opts.relayEnv ?? {} });
  const app = createApp(config, store, undefined, undefined, undefined, undefined, undefined, undefined, undefined, undefined, undefined, undefined, undefined, relay);
  return { app, store, relay, config };
}
const headers = (t: string) => ({ Authorization: `Bearer ${t}`, 'Content-Type': 'application/json' });
const rec = (table: string, id: string, updatedAt: number, data: object) => ({ table, id, updatedAt, deviceId: 'd1', deleted: false, data });
const bytes = (n: number, fill: number) => new Uint8Array(n).fill(fill);
const sha = (b: Uint8Array) => createHash('sha256').update(b).digest('hex');
const put = (s: ReturnType<typeof server>, token: string, b: Uint8Array) => s.app.request(`/api/files/${sha(b)}`, { method: 'PUT', headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'audio/mpeg' }, body: b });

describe('relay plans', () => {
  it('keeps the most played songs that fit and evicts the least recently used first', () => {
    expect(planKeep([{ hash: 'a', size: 60 }, { hash: 'b', size: 60 }, { hash: 'c', size: 30 }], 100)).toEqual(['a', 'c']);
    expect(planKeep([{ hash: 'a', size: 5e9 }], 0)).toEqual(['a']);
    const files = [{ hash: 'old', size: 50, at: 1 }, { hash: 'mid', size: 50, at: 2 }, { hash: 'new', size: 50, at: 3 }, { hash: 'pin', size: 50, at: 0 }];
    expect(planEvict(files, 100, new Set(['pin']))).toEqual(['old', 'mid']);
    expect(planEvict(files, 0, new Set())).toEqual([]);
  });
});

describe('relay', () => {
  function pair(relayCfg: object = {}) {
    const main = server(TOKEN);
    const fetchImpl = (async (url: string, init?: RequestInit) => main.app.request(String(url).replace('http://main', ''), init as never)) as unknown as typeof fetch;
    const rel = server(RTOKEN, { fetchImpl });
    rel.relay.configure({ upstream: 'http://main', token: TOKEN, enabled: true, topTracks: false, ...relayCfg });
    return { main, rel };
  }

  it('copies records both ways without echoing them back', async () => {
    const { main, rel } = pair();
    await main.app.request('/api/sync/push', { method: 'POST', headers: headers(TOKEN), body: JSON.stringify({ records: [rec('artists', 'a1', 100, { name: 'Main' })] }) });
    await rel.app.request('/api/sync/push', { method: 'POST', headers: headers(RTOKEN), body: JSON.stringify({ records: [rec('artists', 'a2', 200, { name: 'Phone' })] }) });
    await rel.relay.syncOnce();
    expect(rel.store.get('artists', 'a1')?.data).toEqual({ name: 'Main' });
    expect(main.store.get('artists', 'a2')?.data).toEqual({ name: 'Phone' });
    const before = main.store.cursor();
    await rel.relay.syncOnce();
    expect(main.store.cursor()).toBe(before); // nothing sent twice
    expect(rel.relay.status().state).toBe('idle');
  });

  it('fetches a file from the main server the first time it is asked for, and then holds it', async () => {
    const { main, rel } = pair();
    const song = bytes(2000, 7);
    expect((await put(main, TOKEN, song)).status).toBe(200);
    const hash = sha(song);
    expect((await rel.app.request(`/api/files/${hash}`, { method: 'HEAD', headers: { Authorization: `Bearer ${RTOKEN}` } })).status).toBe(200);
    const got = await rel.app.request(`/api/files/${hash}`, { headers: { Authorization: `Bearer ${RTOKEN}`, Range: 'bytes=0-9' } });
    expect(got.status).toBe(206);
    expect(rel.store.hasFile(hash)).toBe(true);
    expect((await rel.app.request(`/api/files/${'0'.repeat(64)}`, { headers: { Authorization: `Bearer ${RTOKEN}` } })).status).toBe(404);
  });

  it('sends an uploaded file up to the main server', async () => {
    const { main, rel } = pair();
    const song = bytes(1500, 9);
    await put(rel, RTOKEN, song);
    await rel.relay.syncOnce();
    expect(main.store.hasFile(sha(song))).toBe(true);
    expect(rel.relay.status().queuedUploads).toBe(0);
  });

  it('keeps the most played songs ahead of time and stays under the cap', async () => {
    const { main, rel } = pair({ topTracks: true, capMb: 1 });
    const a = bytes(600_000, 1), b = bytes(600_000, 2), c = bytes(300_000, 3);
    for (const f of [a, b, c]) await put(main, TOKEN, f);
    const tracks = [rec('tracks', 'ta', 1, { file: sha(a) }), rec('tracks', 'tb', 1, { file: sha(b) }), rec('tracks', 'tc', 1, { file: sha(c) })];
    // b is played the most, then a, then c
    const logs = [...Array(5).fill('tb'), ...Array(3).fill('ta'), 'tc'].map((t, i) => rec('playbackLogs', `l${i}`, 10 + i, { trackId: t, isSkip: false, timestamp: i }));
    await main.app.request('/api/sync/push', { method: 'POST', headers: headers(TOKEN), body: JSON.stringify({ records: [...tracks, ...logs] }) });
    await rel.relay.syncOnce();
    expect(rel.store.hasFile(sha(b))).toBe(true);   // 600 KB
    expect(rel.store.hasFile(sha(a))).toBe(false);  // would not fit with b under 1 MB
    expect(rel.store.hasFile(sha(c))).toBe(true);   // fits in what is left
    expect(rel.relay.status().cachedBytes).toBeLessThanOrEqual(1024 * 1024);
  });

  it('reports an unreachable main server as the status, not as a crash', async () => {
    const rel = server(RTOKEN, { fetchImpl: (async () => { throw new Error('offline'); }) as unknown as typeof fetch });
    rel.relay.configure({ upstream: 'http://nowhere', token: 'x', enabled: true });
    await rel.relay.syncOnce();
    expect(rel.relay.status().state).toBe('offline');
    expect(rel.relay.status().lastError).toContain('offline');
  });
});
