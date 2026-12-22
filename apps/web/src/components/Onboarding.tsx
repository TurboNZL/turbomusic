import { useEffect, useState } from 'react';
import { ArrowLeft, Home, Loader2, Monitor, Server, Smartphone, Sparkles, Wifi } from 'lucide-react';
import { useStore } from '../lib/store.ts';
import { isAndroidApp } from '../lib/native.ts';
import { desktop } from '../lib/settings.ts';
import { decodePairCode } from '../lib/pairCode.ts';
import { serverAppSupported } from '../lib/serverApp.ts';
import { ServerAppCard } from './ServerAppCard.tsx';

const KEY = 'turbomusic.onboarded';
export const REPLAY_EVENT = 'turbomusic-replay-onboarding';
/** Settings > This app: show the welcome tour again (on any device, to try it). */
export const replayOnboarding = () => window.dispatchEvent(new Event(REPLAY_EVENT));
const seen = () => { try { return localStorage.getItem(KEY) === '1'; } catch { return true; } };
const markSeen = () => { try { localStorage.setItem(KEY, '1'); } catch { /* private mode */ } };

/**
 * First run in the Android app: where does the music live? Connect to a server you already have (paste its pairing code, or its address and
 * token), run one on this phone, or look around first. Shown once, and only while the app has no server yet; Settings has all of it later.
 */
export function Onboarding() {
  const { settings, updateSettings, syncNow } = useStore();
  const [done, setDone] = useState(seen);
  const [replay, setReplay] = useState(false);
  const [step, setStep] = useState<'start' | 'home' | 'connect' | 'phone'>('start');
  const [code, setCode] = useState('');
  const [address, setAddress] = useState('');
  const [token, setToken] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { const h = () => { setReplay(true); setDone(false); setStep('start'); setError(null); }; window.addEventListener(REPLAY_EVENT, h); return () => window.removeEventListener(REPLAY_EVENT, h); }, []);
  const desk = desktop();
  // the server is its own app on a computer (Settings > This app installs it); the in-app module is only kept for installs that already have it
  const deskOffer = !!desk?.serverApp && !desk.serverModule;
  if (!replay && (done || !(isAndroidApp() || deskOffer) || settings.serverUrl)) return null;
  if (replay && done) return null;
  const finish = () => { markSeen(); setDone(true); setReplay(false); };

  const connect = async () => {
    setError(null);
    const pair = code.trim() ? decodePairCode(code.trim()) : null;
    if (code.trim() && !pair) { setError('That pairing code is not valid. Copy it again from Settings > Server > Pair a device on the other device.'); return; }
    const url = (pair?.url ?? address).trim().replace(/\/+$/, '');
    const tok = pair?.token ?? token.trim();
    if (!/^https?:\/\//.test(url)) { setError('The address starts with http:// or https://, for example http://192.168.1.20:47813.'); return; }
    setBusy(true);
    try {
      const headers: Record<string, string> = pair?.access ? { 'CF-Access-Client-Id': pair.access.id, 'CF-Access-Client-Secret': pair.access.secret } : {};
      const res = await fetch(`${url}/api/health`, { headers });
      if (!res.ok) throw new Error(`The server answered ${res.status}.`);
      updateSettings({ serverUrl: url, token: tok, ...(pair?.access ? { cfAccessId: pair.access.id, cfAccessSecret: pair.access.secret } : {}) });
      void syncNow();
      finish();
    } catch (e) { setError(`Could not reach ${url}. ${(e as Error).message} Check the address, that the phone is on the same network (or has Tailscale), and that the server is running.`); }
    finally { setBusy(false); }
  };

  const phoneServer = serverAppSupported();
  return (
    <div className="ob-root fixed inset-0 z-[80] overflow-y-auto bg-bg p-5 pt-[max(1.25rem,env(safe-area-inset-top))]" role="dialog" aria-modal="true" aria-label="Welcome to TurboMusic">
      <div className="ob-orb ob-orb-a" aria-hidden /><div className="ob-orb ob-orb-b" aria-hidden /><div className="ob-orb ob-orb-c" aria-hidden />
      <div key={step} className="relative mx-auto max-w-md space-y-5 py-6">
        {step === 'start' && <>
          <div className="space-y-2 ob-rise" style={{ '--i': 0 } as React.CSSProperties}>
            <span className="ob-logo"><Sparkles className="text-accent" size={30} /></span>
            <h1 className="text-3xl font-bold">Welcome to TurboMusic</h1>
            <p className="text-sm text-muted">Your library, your ratings and your listening history live on a server you own. Let&apos;s get one running: it takes about two minutes.</p>
          </div>
          <button className="card ob-rise ob-pick flex w-full items-start gap-3 p-4 text-left" style={{ '--i': 1 } as React.CSSProperties} onClick={() => setStep('home')}>
            <Home className="mt-0.5 shrink-0 text-accent" size={22} /><span><b className="block">Set up my home network <span className="ml-1 rounded-full bg-accent/20 px-2 py-0.5 text-[11px] font-semibold text-accent">Simplest</span></b><span className="text-sm text-muted">Your music plays over your Wi-Fi from this phone or a computer at home. Nothing goes on the internet.</span></span></button>
          <button className="card ob-rise ob-pick flex w-full items-start gap-3 p-4 text-left" style={{ '--i': 2 } as React.CSSProperties} onClick={() => setStep('connect')}>
            <Server className="mt-0.5 shrink-0 text-accent" size={22} /><span><b className="block">I already have a server</b><span className="text-sm text-muted">A Raspberry Pi, a PC or a cloud server you set up before: paste its pairing code.</span></span></button>
          <button className="btn btn-ghost ob-rise w-full" style={{ '--i': 3 } as React.CSSProperties} onClick={finish}>Look around first</button>
          <p className="ob-rise text-center text-xs text-muted" style={{ '--i': 4 } as React.CSSProperties}>You can change all of this later in Settings, and replay this tour from Settings &gt; This app.</p>
        </>}
        {step === 'home' && <>
          <button className="btn btn-ghost !px-2" onClick={() => setStep('start')}><ArrowLeft size={15} />Back</button>
          <div className="space-y-2 ob-rise" style={{ '--i': 0 } as React.CSSProperties}>
            <span className="ob-logo"><Wifi className="text-accent" size={30} /></span>
            <h1 className="text-2xl font-bold">Where should the server run?</h1>
            <p className="text-sm text-muted">Pick the device that stays on at home. Every phone and computer on the same Wi-Fi then finds it by its address, and the address is shown to you when it starts.</p>
          </div>
          {phoneServer && <button className="card ob-rise ob-pick flex w-full items-start gap-3 p-4 text-left" style={{ '--i': 1 } as React.CSSProperties} onClick={() => setStep('phone')}>
            <Smartphone className="mt-0.5 shrink-0 text-accent" size={22} /><span><b className="block">On this phone</b><span className="text-sm text-muted">Installs the small TurboMusic server app. Good for trying it; the music stops being reachable when the phone is off Wi-Fi.</span></span></button>}
          {deskOffer && <button className="card ob-rise ob-pick flex w-full items-start gap-3 p-4 text-left" style={{ '--i': 1 } as React.CSSProperties} onClick={() => { markSeen(); window.history.pushState(null, '', '/settings?tab=app'); window.dispatchEvent(new PopStateEvent('popstate')); setDone(true); }}>
            <Monitor className="mt-0.5 shrink-0 text-accent" size={22} /><span><b className="block">On this computer</b><span className="text-sm text-muted">Installs the TurboMusic Server app next to this one (it asks for your password once), so it also serves your phones and other computers on the same Wi-Fi. This window stays a plain client and connects by itself.</span></span></button>}
          <div className="card ob-rise space-y-2 p-4 text-sm" style={{ '--i': 2 } as React.CSSProperties}>
            <div className="flex items-center gap-2 font-semibold"><Monitor className="text-accent" size={20} />On a computer at home (best)</div>
            <ol className="ml-4 list-decimal space-y-1 text-muted">
              <li>On that computer, install <b>TurboMusic Server</b> from the releases page and start it.</li>
              <li>Open Settings &gt; Server &gt; Pair a device there and copy the code (it holds the address and the key).</li>
              <li>Come back here, press the button below and paste the code.</li>
            </ol>
            <button className="btn btn-accent w-full" onClick={() => setStep('connect')}>I have the code</button>
          </div>
          <p className="ob-rise text-xs text-muted" style={{ '--i': 3 } as React.CSSProperties}>The address looks like http://192.168.1.20:47813. When your server announces itself, it also answers to a plain name like turbomusic.local on the same Wi-Fi (shown under Settings &gt; Server &gt; Pair a device). The pairing code carries whatever address works, so you never type it.</p>
        </>}
        {step === 'connect' && <>
          <button className="btn btn-ghost !px-2" onClick={() => { setStep('start'); setError(null); }}><ArrowLeft size={15} />Back</button>
          <h1 className="text-xl font-bold ob-rise">Connect to your server</h1>
          <p className="text-sm text-muted ob-rise" style={{ '--i': 1 } as React.CSSProperties}>On a device that already works, open Settings &gt; Server &gt; Pair a device, copy the code and paste it here.</p>
          <label className="block space-y-1 text-sm"><span className="font-medium">Pairing code</span><textarea className="input min-h-20 font-mono text-xs" placeholder="CUR1-…" value={code} onChange={(e) => setCode(e.target.value)} /></label>
          <details className="text-sm"><summary className="cursor-pointer text-muted">No code? Type the address and token instead</summary>
            <div className="mt-2 space-y-2">
              <input className="input" placeholder="http://192.168.1.20:47813" inputMode="url" autoCapitalize="none" value={address} onChange={(e) => setAddress(e.target.value)} />
              <input className="input" placeholder="Access token" autoCapitalize="none" value={token} onChange={(e) => setToken(e.target.value)} /></div></details>
          {error && <div role="alert" className="rounded-theme bg-bad/15 p-3 text-sm text-bad">{error}</div>}
          <button className="btn btn-accent w-full" disabled={busy || (!code.trim() && !address.trim())} onClick={() => void connect()}>{busy && <Loader2 size={15} className="animate-spin" />}Connect</button>
        </>}
        {step === 'phone' && <>
          <button className="btn btn-ghost !px-2" onClick={() => setStep('start')}><ArrowLeft size={15} />Back</button>
          <h1 className="text-xl font-bold">Server on this phone</h1>
          <ServerAppCard />
          <button className="btn w-full" onClick={finish}>Done for now</button>
        </>}
      </div>
    </div>
  );
}
