import { useEffect, useState } from 'react';
import { Loader2, RefreshCw } from 'lucide-react';
import { api, useStore } from '../lib/store.ts';
import { Api } from '../lib/api.ts';
import { desktop } from '../lib/settings.ts';
import { serverAppUrl, useServerApp } from '../lib/serverApp.ts';
import type { RelayStatus } from '../lib/api.ts';
import { decodePairCode } from '../lib/pairCode.ts';

const fmt = (mb: number) => (mb === 0 ? 'no limit' : mb >= 1024 ? `${(mb / 1024).toFixed(mb % 1024 ? 1 : 0)} GB` : `${mb} MB`);
const bytes = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.round(n / 1e6)} MB`);
const STOPS = [0, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768, 65536]; // 0 = no limit sits at the far right below

const TOP_LABEL = 'Fill up the extra allocated relay storage with my most played songs';

/**
 * Relay: a server that follows another one (a phone, a PC, a spare Pi). It copies the library both ways, keeps as much music as you allow
 * (the songs you play most first, plus anything downloaded or added on it) and fetches the rest from the main server when you play it.
 *
 * Wherever this device runs a server of its own (the phone's server app, the desktop app's server module) that server is the relay and its main
 * server is the one this app is already connected to: a switch, on by default, reuses that connection, so there is nothing to paste. Turn it off to
 * point the relay at a different server by hand. A plain browser has no server of its own, so the relay is the server it is connected to and its
 * main server is entered by hand. The storage slider and the
 * most-played switch are always shown.
 */
export function RelayCard() {
  const { status, up } = useServerApp();
  const s = useStore((x) => x.settings);
  const configured = !!s.token;
  const phoneServer = !!status?.installed;
  const dk = desktop();
  const ownDesktop = !phoneServer && !!dk?.serverModule && !!dk.token;
  const hasLocal = phoneServer || ownDesktop;
  // the desktop app without its server module has no server of its own to turn into a relay: everything below waits for it
  const waiting = !!dk && !dk.serverModule && !phoneServer;
  const where = phoneServer ? 'this phone' : 'this computer';
  const local = phoneServer ? (up && status ? new Api({ serverUrl: serverAppUrl(status.port), token: status.token }) : null) : ownDesktop ? new Api({ serverUrl: `http://127.0.0.1:${dk!.port}`, token: dk!.token }) : null;
  const target: Api | null = hasLocal ? local : waiting ? null : configured ? api() : null;
  const isSelf = /^https?:\/\/(127\.0\.0\.1|localhost)(:|\/|$)/.test(s.serverUrl);
  const main = !!s.serverUrl && !!s.token && !isSelf;
  const [useConnected, setUseConnected] = useState(() => { try { return localStorage.getItem('turbomusic.relayUseConnected') !== '0'; } catch { return true; } });
  const setUse = (v: boolean) => { setUseConnected(v); try { localStorage.setItem('turbomusic.relayUseConnected', v ? '1' : '0'); } catch { /* ignore */ } };
  const reuse = hasLocal && useConnected;

  const [st, setSt] = useState<RelayStatus | null>(null);
  const [upstream, setUpstream] = useState(''), [token, setToken] = useState(''), [accessId, setAccessId] = useState(''), [accessSecret, setAccessSecret] = useState('');
  const [cap, setCap] = useState(2048), [top, setTop] = useState(true);
  const [busy, setBusy] = useState(false), [error, setError] = useState<string | null>(null);
  const [code, setCode] = useState(''), [codeNote, setCodeNote] = useState<string | null>(null);
  const targetKey = target ? `${hasLocal ? 'local' : 'main'}|${status?.port ?? ''}|${up}` : '';

  const show = (r: RelayStatus) => { setSt(r); setUpstream(r.upstream); setAccessId(r.accessId); setCap(r.capMb); setTop(r.topTracks); };
  useEffect(() => { if (!target) { setSt(null); return; } let live = true; target.relay().then((r) => live && show(r)).catch(() => live && setSt(null)); return () => { live = false; }; // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [targetKey]);
  useEffect(() => { if (!target || !st?.enabled) return; const t = setInterval(() => { target.relay().then(setSt).catch(() => undefined); }, 5000); return () => clearInterval(t); // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [targetKey, st?.enabled]);

  // with a server of its own and a main server the relay is on by default (once; stopping it is remembered)
  useEffect(() => {
    if (!target || !st || !reuse || !main || st.enabled) return;
    let decided = false; try { decided = localStorage.getItem('turbomusic.relayDecided') === '1'; } catch { /* ignore */ }
    if (decided) return;
    try { localStorage.setItem('turbomusic.relayDecided', '1'); } catch { /* ignore */ }
    void run(() => target.setRelay(connectedBody(true)));
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [targetKey, st?.enabled, reuse, main]);

  const connectedBody = (enabled: boolean) => ({ upstream: s.serverUrl, token: s.token, accessId: s.cfAccessId ?? '', accessSecret: s.cfAccessSecret ?? '', capMb: cap, topTracks: top, enabled });
  const run = async (fn: () => Promise<RelayStatus>) => { setBusy(true); setError(null); try { show(await fn()); setToken(''); setAccessSecret(''); } catch (e) { setError((e as Error).message); } finally { setBusy(false); } };
  // a pairing code (Settings > Server > Pair a device, on the main server's own client) carries the address, token and Access token, so nothing is typed
  const fromCode = (v: string) => {
    setCode(v);
    const p = decodePairCode(v.trim());
    if (!p) { setCodeNote(v.trim() ? 'That is not a pairing code.' : null); return; }
    setUpstream(p.url); setToken(p.token); setAccessId(p.access?.id ?? ''); setAccessSecret(p.access?.secret ?? '');
    setCodeNote('Filled in from the code. Press Start relaying.'); setCode('');
  };
  const slider = cap === 0 ? STOPS.length - 1 : Math.max(1, STOPS.indexOf(cap) < 0 ? STOPS.findIndex((x) => x >= cap) : STOPS.indexOf(cap));
  const dirty = !!st && (cap !== st.capMb || top !== st.topTracks || (!reuse && (upstream.trim() !== st.upstream || accessId !== st.accessId || !!token || !!accessSecret)));
  const save = () => {
    if (!target) return;
    if (reuse) return void run(() => target.setRelay(connectedBody(true)));
    return void run(() => target.setRelay({ upstream, token, accessId, accessSecret, capMb: cap, topTracks: top, enabled: true }));
  };

  if (phoneServer && !local) return <p className="text-sm text-muted">Start the server app first (above): the relay is this phone's own server.</p>;
  if (waiting) return (
    <div className="space-y-3 text-sm" aria-disabled="true">
      <p className="text-muted">A relay is a server of its own on this device that follows your main one. This app has no server module yet, so there is nothing to turn into a relay: install it under Settings, This app, Desktop app, and these settings come alive.</p>
      <fieldset disabled className="space-y-3 opacity-50">
        <label className="flex items-start gap-3"><input type="checkbox" className="mt-1 shrink-0" defaultChecked /><span><b className="block">Use the server this app is connected to</b><span className="text-xs text-muted">Nothing to paste once the server module is installed.</span></span></label>
        <label className="block"><span className="text-xs text-muted">Music kept on this server</span><input type="range" className="bt-range bt-hit w-full" min={1} max={9} defaultValue={4} /></label>
        <label className="flex items-start gap-2"><input type="checkbox" className="mt-0.5 shrink-0" defaultChecked /><span>{TOP_LABEL}</span></label>
      </fieldset>
    </div>);
  if (!target) return <p className="text-sm text-muted">Connect to your server first (above).</p>;
  if (!st) return <p className="text-sm text-muted">This server does not offer relay mode (update it first).</p>;
  const canStart = reuse ? main : !!upstream.trim() && (st.hasToken || !!token);
  return (
    <div className="space-y-3 text-sm">
      <p className="text-muted">A relay is a server that follows your main one{hasLocal ? `: here, ${where}\u2019s own server` : ''}. It keeps the library in step both ways, holds as much music as you allow and fetches the rest from the main server when you play it.</p>
      {hasLocal && <label className="flex items-start gap-3"><input type="checkbox" className="mt-1 shrink-0" checked={useConnected} onChange={(e) => setUse(e.target.checked)} />
        <span><b className="block">Use the server this app is connected to</b>
          <span className="text-xs text-muted">{useConnected ? (main ? `Nothing to paste: the relay follows ${s.serverUrl} with the connection already saved here.` : 'Connect this app to your main server first (Settings > Server).') : `Off: enter below which server ${where} follows instead.`}</span></span></label>}
      {!reuse && <>
        <label className="block"><span className="text-xs text-muted">Paste a pairing code from the main server (fills in everything below)</span><input className="input mt-1" placeholder="CUR1-…" value={code} onChange={(e) => fromCode(e.target.value)} />{codeNote && <span className="mt-1 block text-xs text-muted">{codeNote}</span>}</label>
        <label className="block"><span className="text-xs text-muted">Main server address</span><input className="input mt-1" placeholder="https://music.example.com" value={upstream} onChange={(e) => setUpstream(e.target.value)} /></label>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="block"><span className="text-xs text-muted">Its access token {st.hasToken && '(saved: leave empty to keep)'}</span><input type="password" className="input mt-1" value={token} onChange={(e) => setToken(e.target.value)} /></label>
          <span />
          <label className="block"><span className="text-xs text-muted">Cloudflare Access client ID (only if it is behind one)</span><input className="input mt-1" value={accessId} onChange={(e) => setAccessId(e.target.value)} /></label>
          <label className="block"><span className="text-xs text-muted">Client secret {st.hasAccessSecret && '(saved)'}</span><input type="password" className="input mt-1" value={accessSecret} onChange={(e) => setAccessSecret(e.target.value)} /></label>
        </div></>}
      <div>
        <div className="flex items-center justify-between"><span className="text-xs text-muted">Music kept on this server</span><span className="font-medium">{fmt(cap)}</span></div>
        <input type="range" aria-label="Music kept on this server" className="bt-range bt-hit w-full" style={{ '--p': `${(slider / (STOPS.length - 1)) * 100}%` } as React.CSSProperties} min={1} max={STOPS.length - 1} step={1} value={slider} onChange={(e) => { const i = Number(e.target.value); setCap(i === STOPS.length - 1 ? 0 : STOPS[i]); }} onPointerUp={() => { if (st.enabled && dirty) save(); }} onKeyUp={() => { if (st.enabled && dirty) save(); }} />
        <div className="flex justify-between text-[11px] text-muted"><span>256 MB</span><span>no limit</span></div>
      </div>
      <label className="flex items-start gap-2"><input type="checkbox" className="mt-0.5 shrink-0" checked={top} onChange={(e) => { setTop(e.target.checked); if (st.enabled && target) void run(() => target.setRelay({ topTracks: e.target.checked })); }} /><span>{TOP_LABEL}</span></label>
      <div className="flex flex-wrap items-center gap-2">
        <button className="btn btn-accent" disabled={busy || !canStart} onClick={save}>{busy ? <Loader2 size={15} className="animate-spin" /> : null}{st.enabled ? (dirty ? 'Save changes' : 'Saved') : 'Start relaying'}</button>
        {st.enabled && <button className="btn" disabled={busy} onClick={() => void run(() => target.relaySync())}><RefreshCw size={14} />Sync now</button>}
        {st.enabled && <button className="btn" disabled={busy} onClick={() => { try { localStorage.setItem('turbomusic.relayDecided', '1'); } catch { /* ignore */ } void run(() => target.setRelay({ enabled: false })); }}>Stop</button>}
      </div>
      {error && <div className="rounded-theme bg-bad/15 p-3 text-bad">{error}</div>}
      {(st.enabled || st.cachedFiles > 0) && <p className="text-xs text-muted" role="status">
        {st.enabled ? (st.state === 'offline' ? `Cannot reach the main server${st.lastError ? `: ${st.lastError}` : ''}.` : st.state === 'syncing' ? 'Syncing…' : st.lastSync ? `Last synced ${new Date(st.lastSync).toLocaleTimeString()}.` : 'Waiting for the first sync.') : 'Relaying is off.'}
        {' '}Holding {st.cachedFiles} file{st.cachedFiles === 1 ? '' : 's'} ({bytes(st.cachedBytes)}){st.queuedUploads ? `, ${st.queuedUploads} waiting to go up` : ''}.</p>}
    </div>
  );
}
