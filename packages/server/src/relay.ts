import { existsSync, readFileSync, rmSync, writeFileSync, createReadStream } from 'node:fs';
import { join } from 'node:path';
import { Readable } from 'node:stream';
import type { SyncRecord } from '@turbomusic/core';
import type { Store } from './db.ts';
import { filePath, saveVerified } from './files.ts';

type Fetch = typeof fetch;
const MB = 1024 * 1024;

export interface RelayConfig {
  /** the main server this one relays (address); empty = not a relay */
  upstream: string; token: string;
  /** Cloudflare Access service token, when the main server is behind one */
  accessId: string; accessSecret: string;
  /** how much of the main server's music this relay keeps, in MB (0 = no limit) */
  capMb: number;
  /** keep the songs you play most, whatever the main server holds (they are fetched ahead of time) */
  topTracks: boolean;
  enabled: boolean;
}
interface State extends RelayConfig { pulledCursor: number; pushedSeq: number; pending: string[]; access: Record<string, number>; lastSync: number | null; lastError: string | null }

const EMPTY: State = { upstream: '', token: '', accessId: '', accessSecret: '', capMb: 2048, topTracks: true, enabled: false, pulledCursor: 0, pushedSeq: 0, pending: [], access: {}, lastSync: null, lastError: null };

/** Which files to keep: the wanted ones in order (most played first) while they fit, which is also how much can be fetched ahead. */
export function planKeep(wanted: { hash: string; size: number }[], capBytes: number): string[] {
  if (!capBytes) return wanted.map((w) => w.hash);
  const keep: string[] = []; let used = 0;
  for (const w of wanted) { if (used + w.size > capBytes) continue; keep.push(w.hash); used += w.size; }
  return keep;
}

/** The files to delete (least recently used first, never the protected ones) so that the rest fits in the cap. */
export function planEvict(files: { hash: string; size: number; at: number }[], capBytes: number, protectedHashes: Set<string>): string[] {
  if (!capBytes) return [];
  let total = files.reduce((n, f) => n + f.size, 0);
  const out: string[] = [];
  for (const f of [...files].filter((x) => !protectedHashes.has(x.hash)).sort((a, b) => a.at - b.at)) {
    if (total <= capBytes) break;
    out.push(f.hash); total -= f.size;
  }
  return out;
}

/** Songs with a file, most played first (a skip does not count), from the synced play history. */
export function topFileHashes(store: Store): string[] {
  const plays = new Map<string, number>();
  for (const r of store.list('playbackLogs')) {
    const d = r.data as { trackId?: string; isSkip?: boolean };
    if (d.trackId && !d.isSkip) plays.set(d.trackId, (plays.get(d.trackId) ?? 0) + 1);
  }
  const out: string[] = [];
  for (const [id] of [...plays].sort((a, b) => b[1] - a[1])) {
    const f = (store.get('tracks', id)?.data as { file?: string | null } | undefined)?.file;
    if (f && !out.includes(f)) out.push(f);
  }
  return out;
}

/**
 * A server that follows another one: it copies the library's records both ways, serves the music it holds and fetches the rest from the main server when
 * somebody asks. A size cap keeps it small (it is meant for a phone), and the songs you play most are kept ahead of time.
 */
export class Relay {
  private s: State;
  private readonly file: string;
  private timer: NodeJS.Timeout | null = null;
  private running: Promise<void> | null = null;
  private readonly fromUpstream = new Set<string>();
  private readonly fetching = new Map<string, Promise<boolean>>();
  state: 'off' | 'idle' | 'syncing' | 'offline' = 'off';

  private readonly dataDir: string;
  private readonly store: Store;
  private readonly o: { fetchImpl?: Fetch; now?: () => number; every?: number; env?: NodeJS.ProcessEnv };

  constructor(dataDir: string, store: Store, o: { fetchImpl?: Fetch; now?: () => number; every?: number; env?: NodeJS.ProcessEnv } = {}) {
    this.dataDir = dataDir; this.store = store; this.o = o;
    this.file = join(dataDir, 'relay.json');
    let saved: Partial<State> = {};
    try { saved = JSON.parse(readFileSync(this.file, 'utf8')) as Partial<State>; } catch { /* first run */ }
    this.s = { ...EMPTY, ...saved };
    const env = o.env ?? {};
    if (!this.s.upstream && env.TURBOMUSIC_RELAY_URL) this.s = { ...this.s, upstream: env.TURBOMUSIC_RELAY_URL.replace(/\/+$/, ''), token: env.TURBOMUSIC_RELAY_TOKEN ?? '', enabled: true };
    if (this.s.enabled && this.s.upstream) this.state = 'idle';
  }
  private get f(): Fetch { return this.o.fetchImpl ?? fetch; }
  private now() { return (this.o.now ?? Date.now)(); }
  private save() { try { writeFileSync(this.file, JSON.stringify(this.s)); } catch { /* read-only folder: it just forgets on restart */ } }
  get enabled() { return this.s.enabled && !!this.s.upstream; }

  config(): Omit<RelayConfig, 'token' | 'accessSecret'> & { hasToken: boolean; hasAccessSecret: boolean } {
    const { token, accessSecret, ...rest } = this.s;
    return { upstream: rest.upstream, accessId: rest.accessId, capMb: rest.capMb, topTracks: rest.topTracks, enabled: rest.enabled, hasToken: !!token, hasAccessSecret: !!accessSecret };
  }
  configure(c: Partial<RelayConfig>): void {
    const next = { ...this.s };
    if (typeof c.upstream === 'string') next.upstream = c.upstream.trim().replace(/\/+$/, '');
    if (typeof c.token === 'string' && c.token) next.token = c.token.trim();
    if (typeof c.accessId === 'string') next.accessId = c.accessId.trim();
    if (typeof c.accessSecret === 'string' && c.accessSecret) next.accessSecret = c.accessSecret.trim();
    if (typeof c.capMb === 'number' && Number.isFinite(c.capMb) && c.capMb >= 0) next.capMb = Math.round(c.capMb);
    if (typeof c.topTracks === 'boolean') next.topTracks = c.topTracks;
    if (typeof c.enabled === 'boolean') next.enabled = c.enabled;
    if (next.upstream !== this.s.upstream) { next.pulledCursor = 0; next.pushedSeq = this.store.cursor(); }
    this.s = next; this.save();
    this.state = this.enabled ? 'idle' : 'off';
    if (this.enabled) this.start(); else this.stop();
  }

  status() {
    const files = this.store.listFiles();
    return {
      ...this.config(), state: this.state, lastSync: this.s.lastSync, lastError: this.s.lastError,
      cachedFiles: files.length, cachedBytes: files.reduce((n, x) => n + x.size, 0), queuedUploads: this.s.pending.length,
    };
  }

  start() {
    if (this.timer || !this.enabled) return;
    this.timer = setInterval(() => { void this.syncOnce(); }, this.o.every ?? 60_000);
    this.timer.unref?.();
    void this.syncOnce();
  }
  stop() { if (this.timer) clearInterval(this.timer); this.timer = null; }

  private up(path: string, init: RequestInit = {}): Promise<Response> {
    const h: Record<string, string> = { ...(init.headers as Record<string, string> | undefined), Authorization: `Bearer ${this.s.token}` };
    if (this.s.accessId && this.s.accessSecret) { h['CF-Access-Client-Id'] = this.s.accessId; h['CF-Access-Client-Secret'] = this.s.accessSecret; }
    return this.f(`${this.s.upstream}${path}`, { ...init, headers: h, signal: init.signal ?? AbortSignal.timeout(60_000) });
  }

  /** One round: take the main server's changes, send ours, send uploaded files, fetch the songs worth keeping. Never throws; a failure is the status. */
  syncOnce(): Promise<void> {
    if (!this.enabled) return Promise.resolve();
    if (this.running) return this.running;
    this.state = 'syncing';
    this.running = (async () => {
      try {
        await this.pull(); await this.push(); await this.uploads();
        if (this.s.topTracks) await this.prefetch();
        this.s.lastSync = this.now(); this.s.lastError = null; this.state = 'idle';
      } catch (e) {
        this.s.lastError = e instanceof Error ? e.message : String(e);
        this.state = 'offline';
      } finally { this.save(); this.running = null; }
    })();
    return this.running;
  }

  private key = (r: { table: string; id: string; updatedAt: number; deviceId: string }) => `${r.table}|${r.id}|${r.updatedAt}|${r.deviceId}`;

  private async pull() {
    for (;;) {
      const res = await this.up(`/api/sync/pull?since=${this.s.pulledCursor}&limit=2000`);
      if (!res.ok) throw new Error(`The main server answered ${res.status}`);
      const j = (await res.json()) as { records: (SyncRecord & { seq: number })[]; cursor: number; more: boolean };
      const recs = j.records.map(({ seq: _seq, ...r }) => r as SyncRecord);
      for (const r of recs) this.fromUpstream.add(this.key(r));
      if (this.fromUpstream.size > 200_000) this.fromUpstream.clear();
      if (recs.length) this.store.push(recs);
      this.s.pulledCursor = j.cursor;
      if (!j.more) break;
    }
    // what arrived just now was assigned local numbers: do not send it back
    this.s.pushedSeq = Math.max(this.s.pushedSeq, 0);
  }

  private async push() {
    for (;;) {
      const page = this.store.pull(this.s.pushedSeq, 1000);
      const mine = page.records.filter((r) => !this.fromUpstream.has(this.key(r))).map(({ seq: _seq, ...r }) => r as SyncRecord);
      if (mine.length) {
        const res = await this.up('/api/sync/push', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ records: mine }) });
        if (!res.ok) throw new Error(`The main server refused our changes (${res.status})`);
      }
      this.s.pushedSeq = page.cursor;
      if (!page.more) break;
    }
  }

  /** A file added to this relay (an upload) that the main server has not got yet; never deleted from here until it has been sent. */
  noteUpload(hash: string) { if (this.enabled && !this.s.pending.includes(hash)) { this.s.pending.push(hash); this.save(); void this.syncOnce(); } }
  private async uploads() {
    for (const hash of [...this.s.pending]) {
      const p = filePath(this.dataDir, hash), info = this.store.fileInfo(hash);
      if (!existsSync(p) || !info) { this.s.pending = this.s.pending.filter((h) => h !== hash); continue; }
      const head = await this.up(`/api/files/${hash}`, { method: 'HEAD' });
      if (head.status !== 200) {
        const res = await this.up(`/api/files/${hash}`, { method: 'PUT', headers: { 'Content-Type': info.mime, 'Content-Length': String(info.size) }, body: Readable.toWeb(createReadStream(p)) as unknown as BodyInit, duplex: 'half' } as RequestInit);
        if (!res.ok) throw new Error(`The main server refused a file (${res.status})`);
      }
      this.s.pending = this.s.pending.filter((h) => h !== hash);
    }
  }

  /** What the main server says about a file (for a HEAD here when this relay does not hold it). */
  async has(hash: string): Promise<{ size: number; mime: string } | null> {
    if (!this.enabled) return null;
    try {
      const res = await this.up(`/api/files/${hash}`, { method: 'HEAD' });
      return res.ok ? { size: Number(res.headers.get('Content-Length')) || 0, mime: res.headers.get('Content-Type') ?? 'application/octet-stream' } : null;
    } catch { return null; }
  }

  touch(hash: string) { this.s.access[hash] = this.now(); }

  /** Make a file available here: it is the main server's copy if this relay does not hold it yet. False when the main server has no such file or cannot be reached. */
  ensure(hash: string): Promise<boolean> {
    if (this.store.hasFile(hash) && existsSync(filePath(this.dataDir, hash))) { this.touch(hash); return Promise.resolve(true); }
    if (!this.enabled) return Promise.resolve(false);
    const going = this.fetching.get(hash);
    if (going) return going;
    const p = (async () => {
      try {
        const res = await this.up(`/api/files/${hash}`, { signal: AbortSignal.timeout(10 * 60_000) });
        if (!res.ok || !res.body) return false;
        const size = Number(res.headers.get('Content-Length')) || 0;
        if (size) this.makeRoom(size, hash);
        const got = await saveVerified(this.dataDir, hash, res.body as never, 4 * 1024 * MB);
        this.store.addFile(hash, got, res.headers.get('Content-Type') ?? 'application/octet-stream');
        this.touch(hash);
        this.makeRoom(0, hash);
        return true;
      } catch { return false; } finally { this.fetching.delete(hash); }
    })();
    this.fetching.set(hash, p);
    return p;
  }

  /** Delete the least recently used files so `extra` more bytes fit under the cap. */
  makeRoom(extra: number, keep?: string) {
    const cap = this.s.capMb * MB;
    if (!cap) return;
    const files = this.store.listFiles().map((f) => ({ ...f, at: this.s.access[f.hash] ?? 0 }));
    const protectedSet = new Set([...this.s.pending, ...(keep ? [keep] : [])]);
    for (const hash of planEvict(files, Math.max(0, cap - extra), protectedSet)) { this.drop(hash); }
  }
  private drop(hash: string) {
    try { rmSync(filePath(this.dataDir, hash), { force: true }); } catch { /* gone already */ }
    this.store.removeFile(hash); delete this.s.access[hash];
  }

  private async prefetch() {
    const cap = this.s.capMb * MB;
    const res = await this.up('/api/files');
    if (!res.ok) return;
    const sizes = new Map(((await res.json()) as { hash: string; size: number }[]).map((x) => [x.hash, x.size]));
    const wanted = topFileHashes(this.store).filter((h) => sizes.has(h)).map((hash) => ({ hash, size: sizes.get(hash)! }));
    const keep = planKeep(wanted, cap);
    for (const hash of keep) if (this.store.hasFile(hash)) this.touch(hash); // what is wanted is the newest, so making room never deletes it
    for (const hash of keep) {
      if (this.store.hasFile(hash)) continue;
      if (!(await this.ensure(hash))) break;
    }
  }
}

