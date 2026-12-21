import { useEffect, useState } from 'react';
import { Loader2, RefreshCw } from 'lucide-react';
import { api, useStore } from '../lib/store.ts';
import { Api } from '../lib/api.ts';
import { serverAppUrl, useServerApp } from '../lib/serverApp.ts';
import type { RelayStatus } from '../lib/api.ts';
import { decodePairCode } from '../lib/pairCode.ts';

const fmt = (mb: number) => (mb === 0 ? 'no limit' : mb >= 1024 ? `${(mb / 1024).toFixed(mb % 1024 ? 1 : 0)} GB` : `${mb} MB`);
const bytes = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.round(n / 1e6)} MB`);
const STOPS = [0, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768, 65536]; // 0 = no limit sits at the far right below

/**
 * Relay mode for the server app on this phone: the app is already connected to your main server, so one switch makes the phone's own
 * server follow it (address and keys come from this device's settings). With no main server, there is nothing to relay.
 */
function RelaySwitch({ onFlip }: { onFlip?: () => void }) {
  const { status, up } = useServerApp();
  const s = useStore((x) => x.settings);
  const [st, setSt] = useState<RelayStatus | null>(null), [busy, setBusy] = useState(false), [error, setError] = useState<string | null>(null);
  const local = status?.installed && up ? new Api({ serverUrl: serverAppUrl(status.port), token: status.token }) : null;
  const isSelf = /^https?:\/\/(127\.0\.0\.1|localhost)(:|\/|$)/.test(s.serverUrl);
  const main = !!s.serverUrl && !!s.token && !isSelf;
  useEffect(() => { if (!local) { setSt(null); return; } let live = true; const go = () => local.relay().then((r) => live && setSt(r)).catch(() => live && setSt(null)); void go(); const t = setInterval(go, 5000); return () => { live = false; clearInterval(t); }; // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [status?.installed, status?.port, up]);
  const [capDraft, setCapDraft] = useState<number | null>(null);
  if (!status?.installed) return null;
  const cap = capDraft ?? st?.capMb ?? 2048;
  const at = cap === 0 ? STOPS.length - 1 : Math.max(1, STOPS.indexOf(cap) < 0 ? STOPS.findIndex((x) => x >= cap) : STOPS.indexOf(cap));
  const saveCap = async () => { if (!local || capDraft === null) return; try { setSt(await local.setRelay({ capMb: capDraft })); } catch (e) { setError((e as Error).message); } finally { setCapDraft(null); } };
  const flip = async (on: boolean) => {
    if (!local) return; onFlip?.(); setBusy(true); setError(null);
    try { setSt(await local.setRelay(on ? { upstream: s.serverUrl, token: s.token, accessId: s.cfAccessId ?? '', accessSecret: s.cfAccessSecret ?? '', capMb: st?.capMb ?? 2048, topTracks: st?.topTracks ?? true, enabled: true } : { enabled: false })); }
    catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  };
  return (
    <div className="card space-y-2 p-3">
      <label className="flex items-start gap-3"><input type="checkbox" className="mt-1 shrink-0" checked={!!st?.enabled} disabled={busy || !local || (!st?.enabled && !main)} onChange={(e) => void flip(e.target.checked)} />
        <span><b className="block">Relay mode for this device's server</b>
          <span className="text-xs text-muted">{!local ? 'Start the server app first (above).' : !main ? 'Nothing to relay: this app is not connected to a main server. Connect to yours first (Settings > Server).' : st?.enabled ? `This device's server is following ${st.upstream}.` : `Makes this device's server follow ${s.serverUrl}: it copies the library and keeps the songs you download and your most played ones.`}</span></span></label>
      {st?.enabled && <div>
        <div className="flex items-center justify-between text-xs"><span className="text-muted">Music kept on this device</span><span className="font-medium">{fmt(cap)}</span></div>
        <input type="range" aria-label="Music kept on this device" className="bt-range bt-hit w-full" style={{ '--p': `${(at / (STOPS.length - 1)) * 100}%` } as React.CSSProperties} min={1} max={STOPS.length - 1} step={1} value={at} onChange={(e) => { const i = Number(e.target.value); setCapDraft(i === STOPS.length - 1 ? 0 : STOPS[i]); }} onPointerUp={() => void saveCap()} onKeyUp={() => void saveCap()} onBlur={() => void saveCap()} />
        <div className="flex justify-between text-[11px] text-muted"><span>256 MB</span><span>no limit</span></div>
      </div>}
      {error && <div className="rounded-theme bg-bad/15 p-2 text-xs text-bad">{error}</div>}
    </div>
  );
}

/** Make the server you are connected to follow another one: it copies the library, holds a limited amount of the music and fetches the rest when you play it. */
export function RelayCard() {
  // on a phone with the server app the switch is the whole story; the by-hand form (it sets up the server this app is connected to) is behind "Advanced"
  const phone = !!useServerApp().status?.installed;
  const [adv, setAdv] = useState(false);
  const configured = useStore((s) => !!s.settings.token);
  const [st, setSt] = useState<RelayStatus | null>(null);
  const [upstream, setUpstream] = useState(''), [token, setToken] = useState(''), [accessId, setAccessId] = useState(''), [accessSecret, setAccessSecret] = useState('');
  const [cap, setCap] = useState(2048), [top, setTop] = useState(true);
  const [busy, setBusy] = useState(false), [error, setError] = useState<string | null>(null);

  const show = (s: RelayStatus) => { setSt(s); setUpstream(s.upstream); setAccessId(s.accessId); setCap(s.capMb); setTop(s.topTracks); };
  useEffect(() => { if (!configured) return; api().relay().then(show).catch(() => setSt(null)); }, [configured]);
  useEffect(() => { if (!st?.enabled) return; const t = setInterval(() => { api().relay().then(setSt).catch(() => undefined); }, 5000); return () => clearInterval(t); }, [st?.enabled]);

  const run = async (fn: () => Promise<RelayStatus>) => { setBusy(true); setError(null); try { show(await fn()); setToken(''); setAccessSecret(''); } catch (e) { setError((e as Error).message); } finally { setBusy(false); } };
  const [code, setCode] = useState(''), [codeNote, setCodeNote] = useState<string | null>(null);
  // a pairing code (Settings > Server > Pair a device, on the main server's own client) carries the address, token and Access token, so nothing is typed
  const fromCode = (v: string) => {
    setCode(v);
    const p = decodePairCode(v.trim());
    if (!p) { setCodeNote(v.trim() ? 'That is not a pairing code.' : null); return; }
    setUpstream(p.url); setToken(p.token); setAccessId(p.access?.id ?? ''); setAccessSecret(p.access?.secret ?? '');
    setCodeNote('Filled in from the code. Press Start following.'); setCode('');
  };
  const slider = cap === 0 ? STOPS.length - 1 : Math.max(1, STOPS.indexOf(cap) < 0 ? STOPS.findIndex((s) => s >= cap) : STOPS.indexOf(cap));
  const dirty = !!st && (upstream.trim() !== st.upstream || cap !== st.capMb || top !== st.topTracks || accessId !== st.accessId || !!token || !!accessSecret);

  if (!configured) return <div className="space-y-3"><RelaySwitch onFlip={() => setAdv(false)} /><p className="text-sm text-muted">Connect to your server first (above).</p></div>;
  if (!st) return <div className="space-y-3"><RelaySwitch onFlip={() => setAdv(false)} /><p className="text-sm text-muted">This server does not offer relay mode (update it first).</p></div>;
  return (
    <div className="space-y-3 text-sm">
      <RelaySwitch onFlip={() => setAdv(false)} />
      {phone && <button className="btn btn-ghost !py-1 text-xs" onClick={() => setAdv(!adv)} aria-expanded={adv}>{adv ? 'Hide' : 'Advanced: set up by hand…'}</button>}
      {(!phone || adv) && <>
      <p className="text-muted">Advanced: set up by hand which server the connected one follows. A relay is a server that follows your main one. It runs on any device (a phone, a PC, a spare Raspberry Pi) and keeps the library in step both ways. It holds as much music as you allow: the songs you play most, plus every song you download or add on it. Anything else is fetched from the main server when you play it.</p>
      <label className="block"><span className="text-xs text-muted">Paste a pairing code from the main server (fills in everything below)</span><input className="input mt-1" placeholder="CUR1-…" value={code} onChange={(e) => fromCode(e.target.value)} />{codeNote && <span className="mt-1 block text-xs text-muted">{codeNote}</span>}</label>
      <label className="block"><span className="text-xs text-muted">Main server address</span><input className="input mt-1" placeholder="https://music.example.com" value={upstream} onChange={(e) => setUpstream(e.target.value)} /></label>
      <div className="grid gap-3 sm:grid-cols-2">
        <label className="block"><span className="text-xs text-muted">Its access token {st.hasToken && '(saved: leave empty to keep)'}</span><input type="password" className="input mt-1" value={token} onChange={(e) => setToken(e.target.value)} /></label>
        <span />
        <label className="block"><span className="text-xs text-muted">Cloudflare Access client ID (only if it is behind one)</span><input className="input mt-1" value={accessId} onChange={(e) => setAccessId(e.target.value)} /></label>
        <label className="block"><span className="text-xs text-muted">Client secret {st.hasAccessSecret && '(saved)'}</span><input type="password" className="input mt-1" value={accessSecret} onChange={(e) => setAccessSecret(e.target.value)} /></label>
      </div>
      <div>
        <div className="flex items-center justify-between"><span className="text-xs text-muted">Music kept on this server</span><span className="font-medium">{fmt(cap)}</span></div>
        <input type="range" aria-label="Music kept on this server" className="bt-range bt-hit w-full" style={{ '--p': `${(slider / (STOPS.length - 1)) * 100}%` } as React.CSSProperties} min={1} max={STOPS.length - 1} step={1} value={slider} onChange={(e) => { const i = Number(e.target.value); setCap(i === STOPS.length - 1 ? 0 : STOPS[i]); }} />
        <div className="flex justify-between text-[11px] text-muted"><span>256 MB</span><span>no limit</span></div>
      </div>
      <label className="flex items-start gap-2"><input type="checkbox" className="mt-0.5 shrink-0" checked={top} onChange={(e) => setTop(e.target.checked)} /><span>Keep my most played songs here ahead of time (from your listening history), as many as fit.</span></label>
      <div className="flex flex-wrap items-center gap-2">
        <button className="btn btn-accent" disabled={busy || !upstream.trim() || (!st.hasToken && !token)} onClick={() => void run(() => api().setRelay({ upstream, token, accessId, accessSecret, capMb: cap, topTracks: top, enabled: true }))}>{busy ? <Loader2 size={15} className="animate-spin" /> : null}{st.enabled ? (dirty ? 'Save changes' : 'Saved') : 'Start relaying'}</button>
        {st.enabled && <button className="btn" disabled={busy} onClick={() => void run(() => api().relaySync())}><RefreshCw size={14} />Sync now</button>}
        {st.enabled && <button className="btn" disabled={busy} onClick={() => void run(() => api().setRelay({ enabled: false }))}>Stop</button>}
      </div>
      {error && <div className="rounded-theme bg-bad/15 p-3 text-bad">{error}</div>}
      {(st.enabled || st.cachedFiles > 0) && <p className="text-xs text-muted" role="status">
        {st.enabled ? (st.state === 'offline' ? `Cannot reach the main server${st.lastError ? `: ${st.lastError}` : ''}.` : st.state === 'syncing' ? 'Syncing…' : st.lastSync ? `Last synced ${new Date(st.lastSync).toLocaleTimeString()}.` : 'Waiting for the first sync.') : 'Relaying is off.'}
        {' '}Holding {st.cachedFiles} file{st.cachedFiles === 1 ? '' : 's'} ({bytes(st.cachedBytes)}){st.queuedUploads ? `, ${st.queuedUploads} waiting to go up` : ''}.</p>}
      </>}
    </div>
  );
}
